// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! One type grammar for every position that declares a value (docs/adr/0086,
//! section 1): an event schema's field, a `sce-static` variable, an algorithm's
//! parameter, return and local.
//!
//! ```text
//! T ::= uint8 | uint16 | uint32 | uint64 | int8 | int16 | int32 | int64 | float32 | float64 | bool
//!     | decimal(P, S)
//!     | enum:<alias>
//!     | string[B] | bytes[B]
//!     | optional<T>
//!     | record:<alias>
//!     | union:<alias>
//!     | record:<alias>[N] | union:<alias>[N]           -- a member of an inductive document
//!     | record:<alias>[N, depth N] | union:<alias>[N, depth N]
//!     | list<T>[B]
//!     | map<K, T>[B] | set<K>[B]
//!     | map<K, T, order:<alias>>[B] | set<K, order:<alias>>[B]
//!     | map<K, T, lookup:sorted>[B] | set<K, lookup:sorted>[B]   -- each with an order or without
//!     | json_object[N, depth N, members N]              -- a JSON object of no schema
//!     | $<name>                    -- a type parameter of the document (docs/adr/0166, D1)
//! K ::= uint8 | uint16 | uint32 | uint64 | int8 | int16 | int32 | int64 | bool
//!     | decimal(P, S)
//!     | enum:<alias> | string[B] | bytes[B]
//!     | record:<alias>            -- every field of the record is itself a K
//! B ::= <positive integer> | <limit name>=<positive integer>
//!     | $<name>                    -- a bound parameter of the document (docs/adr/0166, D1)
//!     | <bound-expr>               -- an expression of them (docs/adr/0192, D1)
//! P ::= an integer from 1 to 38
//! S ::= an integer from 0 to P
//! ```
//!
//! A decimal, `decimal(P, S)`, holds the numbers of at most `P` significant
//! digits of which `S` follow the point, each held as an integer coefficient at
//! that scale (docs/adr/0162, D1). Its parameters are what a value means, not
//! bounds: no name carries them and no build moves them. It is a key, its
//! equality being exact and its every value bounded (D2). Which lanes serve it
//! is one table, [`crate::forge::codegen_matrix::DECIMAL_BACKENDS`], and every
//! other lane refuses it by name ([`decimal_unserved`]).
//!
//! A JSON object of a shape no document declares, `json_object[B, depth D,
//! members K]`, is held as its canonical text, of at most `B` bytes, `D` levels
//! and `K` members ([`JsonObjectType`], docs/adr/0163, "Amendment (2026-12-25)").
//! It is no key and no text. Which lanes serve it is one table too,
//! [`crate::forge::codegen_matrix::JSON_OBJECT_BACKENDS`].
//!
//! A record is a product, holding every one of its fields; a union is a sum,
//! holding exactly one of the cases its document declares, told apart by a tag
//! of a closed enum (docs/adr/0092, section 1). Each names its document by an
//! alias, and its shape is read from that document through [`TypeEnv`].
//!
//! A record or a union that is a member of an inductive document
//! (docs/adr/0164, D1) is a recursive type, the least fixed point of the
//! equations its document's members state, so a value of it is a finite tree.
//! A use of a member outside its document writes one bracket, its node bound,
//! the most nodes a value holds, and after a comma, where it states one, its
//! depth bound ([`TypeOf::Inductive`], D3); inside its document a member is
//! named with no bracket, a part of the value it stands in.
//!
//! A map holds at most its bound of entries, each a key and a value, no two
//! keys equal; a set is a map whose value carries nothing (docs/adr/0108, D1).
//! Its entries are walked in the order each key was first put, or, where its
//! type names `order:<alias>`, in the order of the comparison the alias names
//! (docs/adr/0207, D1, [`MapOrder`]): part of the type, as a bound is.
//! A key is a type whose equality is exact and whose every value is bounded:
//! a float, an optional, a union, a list, a map and a set are not keys
//! ([`TypeRefusal::NotAKey`]), and neither is a record one of whose fields is
//! not a key ([`map_key_refusal`], which reads the record's fields). A map
//! and a set state no lower count, and no wire form holds one yet
//! (docs/adr/0108, D7): the sizes and the grammars of a value refuse one by
//! name ([`SizeError::NoWireForm`], [`GrammarError::NoWireForm`]). An event
//! schema's field may be one, outermost (D13 item 2), and the record that
//! holds it then has no wire form either ([`record_held_map`]).
//!
//! Every constructor takes every type, and a bound is written in the type it
//! bounds, at every depth: `list<list<string[8]>[4]>[3]` is at most 3 lists of
//! at most 4 texts of at most 8 bytes. Two shapes stand on what stays refused:
//! `optional<optional<T>>`, whose two absences no wire tells apart, and a type
//! that contains itself, which has no largest value ([`contains_itself`]).
//!
//! The type is read in two steps. [`WrittenType::read`] reads the text as the
//! author wrote it, where a bound may be left out; [`WrittenType::bounded`]
//! then requires every bound, which yields a [`ValueType`]. Between them a
//! position folds in the bound a legacy attribute states for the outermost type
//! ([`WrittenType::with_outer_bound`]): `sce:max-size`, `sce:max-count`,
//! `sce:capacity`, an algorithm's `capacity=` and `returns-max-size=` are
//! synonyms of the bracket on the outermost type they bound, read with
//! `validation/bound-attribute-superseded` ([`crate::forge::bound_spelling`]).
//!
//! A [`ValueType`] has a largest encoding the build computes by structural
//! recursion ([`json_max_len`], [`cbor_max_len`]), docs/adr/0086 section 2.
//! By the same recursion it has a grammar, in two forms: a JSON Schema
//! ([`json_schema_of`]) and a GBNF grammar ([`gbnf_of`]), docs/adr/0087
//! section 1. A value of a member of an inductive document is a term of at most
//! its node bound of nodes, whose largest encoding and depth are computed by
//! dynamic programming over the node count instead (`node_bound`,
//! docs/adr/0164, D4); its JSON Schema refers to each member by `$ref`, and it
//! has no GBNF grammar ([`GrammarError::NoExactGrammar`]).

use std::fmt;

use serde::Serialize;

use crate::forge::bound_expr::{BoundExpr, ExprRefusal};
use crate::forge::model::{EntryType, SceType};
use crate::forge::term::{Atom, Term};
use crate::nesting::{Depth, TooDeep};

pub mod json_object;
mod node_bound;

pub use json_object::{
    fields_held_json_object, json_object_places, misplaced_json_object, record_held_json_object,
    HeldJsonObject, JsonObjectPlace, JsonObjectStands, JsonObjectType, JsonStep, JSON_OBJECT,
    JSON_OBJECT_IN_A_VIEW, JSON_OBJECT_LANDING,
};

/// A bound written in a type: the most elements of a list, or the most bytes of
/// a text or a byte string. `limit` is the name a build may give another number
/// (`[name=N]`, docs/adr/0050); `max` is the number the build holds, the one
/// written until a build resolves the name ([`WrittenType::resolve_limits`]).
///
/// `min` is the fewest elements of a list, its lower count (`[M..N]`,
/// docs/adr/0086 section 15): 0 where none is written, and on every text and
/// byte string, whose bracket takes none. A name moves `max` alone.
///
/// `expr` is the bound where it is written as the bound parameters of a
/// generic document: one alone (`[$N]`, `[J..$N]`, docs/adr/0166, D2) or an
/// expression of them (`[(4 * $N + 2) / 3]`, docs/adr/0192, D1), held in its
/// normal form ([`BoundExpr`]). Its number is its instance's, so `max` holds
/// the greatest a bound ranges over, 2^32 - 1: what a value of the type may
/// hold at most in every instance. A place of such a type is admitted a value
/// only where the two bounds' normal forms decide it ([`bound_order`]).
///
/// `open` is the open value the bound names (`[@room]`, docs/adr/0206, D2): a
/// value a statechart's machine reads when it is opened and holds for its life.
/// `max` is then the value's build maximum, the most any open gives it, once
/// the statechart's open values are bound
/// ([`WrittenType::bind_open_values`]), and 2^32 - 1 before; the most a value
/// of the type holds on the open that made it is the open value itself.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Bound {
    pub max: u32,
    pub limit: Option<String>,
    pub min: u32,
    pub expr: Option<BoundExpr>,
    pub open: Option<OpenBound>,
}

/// The open value a bound names (docs/adr/0206, D2): `name` is the id of the
/// statechart's `<data sce:from="open">`, and `least` the least value its range
/// admits, at which the build proves what a place of the bound holds (D5).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpenBound {
    pub name: String,
    pub least: u32,
}

impl Bound {
    /// The bound as a term of the limit it names (docs/adr/0118, D2): the
    /// limit, whose number at this build is [`Self::max`], or that number where
    /// it names none. A bound of a generic's bound parameters or of an open
    /// value is its number here: neither is a limit a build gives.
    pub fn term(&self) -> Term {
        let named = self
            .limit
            .as_deref()
            .filter(|_| self.expr.is_none() && self.open.is_none());
        Term::bound(named, u64::from(self.max))
    }

    /// A bound no name carries.
    pub fn of(max: u32) -> Self {
        Self {
            max,
            limit: None,
            min: 0,
            expr: None,
            open: None,
        }
    }

    /// The bound the open value `name` sets (`[@name]`, docs/adr/0206, D2),
    /// before the statechart's open values are bound: the greatest a bound
    /// ranges over, at least 0.
    pub fn open_value(name: &str) -> Self {
        Self {
            max: u32::MAX,
            limit: None,
            min: 0,
            expr: None,
            open: Some(OpenBound {
                name: name.to_string(),
                least: 0,
            }),
        }
    }

    /// The bound parameter `name` of a generic document (`[$N]`,
    /// docs/adr/0166, D2).
    pub fn parameter(name: &str) -> Self {
        Self::expression(BoundExpr::parameter(name))
    }

    /// The bound `expr`, an expression of a generic document's bound
    /// parameters (docs/adr/0192, D1).
    pub fn expression(expr: BoundExpr) -> Self {
        Self {
            max: u32::MAX,
            limit: None,
            min: 0,
            expr: Some(expr),
            open: None,
        }
    }

    /// A bound a build may move by `limit`.
    pub fn named(limit: &str, max: u32) -> Self {
        Self {
            max,
            limit: Some(limit.to_string()),
            min: 0,
            expr: None,
            open: None,
        }
    }

    /// The bound parameters the bound names, each once, in the order of their
    /// names: none for a number.
    pub fn parameters(&self) -> Vec<&str> {
        self.expr
            .as_ref()
            .map_or_else(Vec::new, BoundExpr::parameters)
    }

    /// The bound parameter the bound is, where it is one alone (`[$N]`).
    pub fn lone_parameter(&self) -> Option<&str> {
        self.expr.as_ref()?.lone_parameter()
    }

    /// A bound written alone, as an `<sce:bound-arg bound>` writes one
    /// (docs/adr/0166, D3): a number, `name=N`, a bound parameter `$N` or an
    /// expression of them (docs/adr/0192, D1), read as the bracket of a text
    /// reads it.
    pub fn read(text: &str) -> Result<Self, TypeRefusal> {
        let bracket = format!("[{text}]");
        let mut cursor = Cursor {
            text: &bracket,
            pos: 0,
            open: false,
            depth: Depth::default(),
        };
        match read_bracket(&mut cursor, 0, Counted::Bytes)? {
            Some(bound) if cursor.pos == bracket.len() => Ok(bound),
            _ => Err(TypeRefusal::BadBound {
                place: text.to_string(),
                written: text.to_string(),
            }),
        }
    }

    /// A bound as a bound attribute names it (docs/adr/0077, section 8):
    /// `name=N`, read by the bracket's own reader as `bytes[frame_max=64]`
    /// is, so the name's grammar and the number's are the type's. `None`
    /// where `text` writes no `=`: a bare number, which its attribute's
    /// reader reads as it always has. `Err` for a text with `=` that is no
    /// `name=N`, a lower count, a bound parameter and an expression among
    /// them, which no bound attribute writes.
    pub fn named_in_attribute(text: &str) -> Option<Result<Self, TypeRefusal>> {
        if !text.contains('=') {
            return None;
        }
        Some(match Self::read(text.trim()) {
            Ok(bound) if bound.limit.is_some() && bound.expr.is_none() && bound.min == 0 => {
                Ok(bound)
            }
            _ => Err(TypeRefusal::BadBound {
                place: text.to_string(),
                written: text.to_string(),
            }),
        })
    }

    /// The upper part of the bracket as the grammar spells it, the lower count
    /// left out: `8`, `name=8`, `$N`, an expression's normal form or `@room`.
    pub fn upper(&self) -> String {
        if let Some(open) = &self.open {
            return format!("@{}", open.name);
        }
        match (&self.expr, &self.limit) {
            (Some(expr), _) => expr.to_string(),
            (None, Some(name)) => format!("{name}={}", self.max),
            (None, None) => self.max.to_string(),
        }
    }

    /// This bound with the lower count `min`: a list of at least `min`
    /// elements.
    pub fn at_least(self, min: u32) -> Self {
        Self { min, ..self }
    }

    /// This bound with each bound parameter `given` gives a bound written as
    /// it (docs/adr/0192, D2 and D4), its lower count kept: a parameter alone
    /// as its argument, an expression as its normal form at the arguments,
    /// which is a number where each parameter in it is given one; every other
    /// bound as it is. `Err` is the value of an expression that is no bound
    /// there: 0 or past 2^32 - 1 (`Some`), or past 2^64 - 1 (`None`).
    pub fn at(&self, given: &dyn Fn(&str) -> Option<Bound>) -> Result<Bound, Option<u64>> {
        let Some(expr) = &self.expr else {
            return Ok(self.clone());
        };
        if let Some(name) = expr.lone_parameter() {
            return Ok(given(name).map_or_else(
                || self.clone(),
                |argument| Bound {
                    min: self.min,
                    ..argument
                },
            ));
        }
        let as_expr = |name: &str| {
            given(name).map(|argument| match argument.expr {
                Some(expr) => expr,
                None => BoundExpr::natural(u64::from(argument.max)),
            })
        };
        let written = expr.substituted(&as_expr).ok_or(None)?;
        let Some(value) = written.constant_value() else {
            return Ok(Bound {
                min: self.min,
                ..Bound::expression(written)
            });
        };
        match u32::try_from(value).ok().filter(|number| *number > 0) {
            Some(number) => Ok(Bound {
                max: number,
                limit: None,
                min: self.min,
                expr: None,
                open: None,
            }),
            None => Err(Some(value)),
        }
    }
}

impl fmt::Display for Bound {
    /// The bracket as the grammar spells it: `[8]` or `[name=8]`, the lower
    /// count before `..` where one is stated (`[3..8]`, `[3..name=8]`). A
    /// lower count of zero is not printed: `[0..8]` and `[8]` are one bound.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "[")?;
        if self.min > 0 {
            write!(f, "{}..", self.min)?;
        }
        write!(f, "{}]", self.upper())
    }
}

/// A bound crosses the forge-AST as the number the build holds: the name a
/// build may move it by is the document's, not the IR's, as a field's
/// `sce:limit` is (docs/adr/0050), so a bound is one shape whichever spelling
/// the document wrote it in (docs/adr/0086, section 13). A bound of bound
/// parameters has no number before its instance, and crosses as the spelling
/// of its normal form, `"$N"` (docs/adr/0166, D6) or `"(4 * $N + 2) / 3"`
/// (docs/adr/0192, D1). An open bound crosses as its build maximum, the most
/// any open gives it (docs/adr/0206, D2): the open value is the document's, as
/// a limit's name is.
impl Serialize for Bound {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match &self.expr {
            Some(expr) => serializer.serialize_str(&expr.to_string()),
            None => serializer.serialize_u32(self.max),
        }
    }
}

/// The spelling of a bound of bound parameters as the forge-AST carries it
/// ([`Bound`]'s `Serialize`): the grammar's characters, a `$` among them, since
/// an expression that names no parameter is refused (docs/adr/0192, D1).
#[cfg(test)]
const BOUND_EXPR_PATTERN: &str = "^[0-9A-Za-z_+*/() ]*\\$[0-9A-Za-z_$+*/() ]*$";

#[cfg(test)]
impl schemars::JsonSchema for Bound {
    fn schema_name() -> String {
        "Bound".to_string()
    }

    fn is_referenceable() -> bool {
        false
    }

    fn json_schema(_: &mut schemars::gen::SchemaGenerator) -> schemars::schema::Schema {
        // The shape `Serialize` writes: the number the build holds, or the
        // spelling of an expression of bound parameters (docs/adr/0166, D6;
        // docs/adr/0192, D1).
        serde_json::from_value(serde_json::json!({"anyOf": [
            {"type": "integer", "format": "uint32", "minimum": 0},
            {"type": "string", "pattern": BOUND_EXPR_PATTERN}
        ]}))
        .expect("the schema of a bound is a JSON schema")
    }
}

/// The parameters of `decimal(P, S)` (docs/adr/0162, D1): the numbers
/// `c · 10^-scale` for every integer `c` with `|c| <= 10^precision - 1`,
/// `precision` digits in all and `scale` of them after the point, as SQL's
/// `NUMERIC(p, s)`. A value of the type is its coefficient `c`, so the scale
/// fixes one representation of each number the type holds (D2).
///
/// Built only by [`Self::new`], which holds the parameters to the grammar: a
/// precision from 1 to [`Self::MAX_PRECISION`] and a scale from 0 to the
/// precision. Serialized as `{"precision": P, "scale": S}`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
pub struct DecimalType {
    precision: u8,
    scale: u8,
}

impl DecimalType {
    /// The most digits a decimal holds: the most a 128-bit two's-complement
    /// integer holds whole, `10^38 - 1 < 2^127` (docs/adr/0162, D1).
    pub const MAX_PRECISION: u8 = 38;

    /// The type whose canonical text is the longest of any: a `0`, a point and
    /// every digit after it.
    pub const WIDEST: Self = Self {
        precision: Self::MAX_PRECISION,
        scale: Self::MAX_PRECISION,
    };

    /// `decimal(precision, scale)`, or `None` where the parameters are outside
    /// the grammar.
    pub fn new(precision: u8, scale: u8) -> Option<Self> {
        ((1..=Self::MAX_PRECISION).contains(&precision) && scale <= precision)
            .then_some(Self { precision, scale })
    }

    /// `P`: the most significant digits a value has.
    pub fn precision(self) -> u8 {
        self.precision
    }

    /// `S`: the digits after the point.
    pub fn scale(self) -> u8 {
        self.scale
    }

    /// The largest coefficient a value has, `10^precision - 1`, its magnitude at
    /// the type's scale.
    pub fn largest_coefficient(self) -> u128 {
        10u128.pow(u32::from(self.precision)) - 1
    }

    /// Whether a place of this type holds every value of `from`, each as the
    /// same number (docs/adr/0162, D5): no fewer fraction digits, and no fewer
    /// integer digits.
    pub fn holds_every(self, from: Self) -> bool {
        self.scale >= from.scale && self.precision - self.scale >= from.precision - from.scale
    }

    /// The least type of scale `scale` that holds a coefficient of magnitude
    /// `largest` (docs/adr/0162, D3): of as many digits as `largest` has, and
    /// of no fewer than the scale, which the grammar asks; `None` where that is
    /// past [`Self::MAX_PRECISION`] digits.
    pub fn least_holding(largest: u128, scale: u8) -> Option<Self> {
        let digits = largest.checked_ilog10().map_or(1, |power| power + 1);
        let precision = u8::try_from(digits).ok()?.max(scale).max(1);
        Self::new(precision, scale)
    }

    /// `J(decimal(p, s))` (docs/adr/0162, D9): the canonical text as a string,
    /// its quotes, a minus sign, the integer digits (a lone `0` where the
    /// type has none) and, where `s > 0`, a point and `s` digits. Tight: the
    /// value of least coefficient is that long.
    pub fn json_max_len(self) -> u64 {
        let integer = u64::from((self.precision - self.scale).max(1));
        let fraction = match self.scale {
            0 => 0,
            s => u64::from(s) + 1,
        };
        3 + integer + fraction
    }

    /// `C(decimal(p, s))` (docs/adr/0162, D8): RFC 8949's decimal fraction
    /// `4([-s, c])`, its tag and its array head, the exponent `-s`, and the
    /// mantissa in preferred serialization, an integer of major type 0 or 1 where
    /// one holds it and a bignum of no leading zero byte where none does. Tight:
    /// a value of largest magnitude is that long.
    pub fn cbor_max_len(self) -> u64 {
        // The exponent `-s`: zero, or the negative integer whose argument is
        // `s - 1`.
        let exponent = cbor_head_len(u64::from(self.scale.saturating_sub(1)));
        // The mantissa of largest magnitude, each sign: `c` of major type 0 or
        // tag 2, and `-c` of major type 1 or tag 3, whose argument is `c - 1`.
        let largest = self.largest_coefficient();
        let mantissa = cbor_mantissa_len(largest).max(cbor_mantissa_len(largest - 1));
        2 + exponent + mantissa
    }

    /// Hold `text`, a value of the type an attribute writes, to the canonical
    /// text of one (docs/adr/0162, D6 and D9), by the reader a delivered value is
    /// read with; the rule it breaks where it is none.
    pub fn hold_text(self, text: &str) -> Result<(), String> {
        self.coefficient_of(text).map(|_| ())
    }

    /// The coefficient of the value of the type whose canonical text is `text`,
    /// or the rule the text breaks ([`Self::hold_text`]).
    pub fn coefficient_of(self, text: &str) -> Result<i128, String> {
        sce_decimal::coefficient_of(text, self.precision, self.scale).map_err(|_| {
            let (least, largest) = crate::forge::expr::decimal::extremes(self);
            let fraction = match self.scale {
                0 => "no point".to_string(),
                1 => "1 digit after the point".to_string(),
                s => format!("{s} digits after the point"),
            };
            format!(
                "the canonical text of a value of `{self}`, from `{least}` to `{largest}`: \
                 no leading zero, {fraction} and no sign on a zero (docs/adr/0162, D9)"
            )
        })
    }

    /// The canonical text of the value of the type whose coefficient is
    /// `coefficient` (docs/adr/0162, D9).
    pub fn text(self, coefficient: i128) -> String {
        crate::forge::expr::decimal::number_text(coefficient, u32::from(self.scale))
    }

    /// The canonical text of zero at this scale (docs/adr/0162, D9): `0`, or `0.`
    /// and `scale` zeros; zero has no sign.
    pub fn zero_text(self) -> String {
        match self.scale {
            0 => "0".to_string(),
            s => format!("0.{}", "0".repeat(usize::from(s))),
        }
    }

    /// `J` or `C`, as [`size`] asks.
    fn size(self, measure: Measure) -> u64 {
        match measure {
            Measure::Json => self.json_max_len(),
            Measure::Cbor(_) => self.cbor_max_len(),
        }
    }
}

#[cfg(test)]
impl schemars::JsonSchema for DecimalType {
    fn schema_name() -> String {
        "DecimalType".to_string()
    }

    fn is_referenceable() -> bool {
        false
    }

    fn json_schema(_: &mut schemars::gen::SchemaGenerator) -> schemars::schema::Schema {
        serde_json::from_value(serde_json::json!({
            "type": "object",
            "required": ["precision", "scale"],
            "properties": {
                "precision": {
                    "type": "integer",
                    "minimum": 1,
                    "maximum": Self::MAX_PRECISION
                },
                "scale": {
                    "type": "integer",
                    "minimum": 0,
                    "maximum": Self::MAX_PRECISION
                }
            }
        }))
        .expect("the schema of a decimal's parameters is a JSON schema")
    }
}

/// The length of a decimal fraction's mantissa whose argument is `n` (RFC 8949
/// sections 3.4.3 and 4.1): one head where `n` fits 64 bits, else a bignum's
/// tag, the head of its byte string and its bytes, with no leading zero.
fn cbor_mantissa_len(n: u128) -> u64 {
    match u64::try_from(n) {
        Ok(n) => cbor_head_len(n),
        Err(_) => {
            let bytes = u64::from(u128::BITS - n.leading_zeros()).div_ceil(8);
            1 + cbor_head_len(bytes) + bytes
        }
    }
}

impl fmt::Display for DecimalType {
    /// The type as the grammar spells it: `decimal(9, 2)`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "decimal({}, {})", self.precision, self.scale)
    }
}

/// A type of the grammar, generic over what stands where a bound is written:
/// [`Bound`] in a [`ValueType`], whose every bound is stated, and
/// `Option<Bound>` in a [`WrittenType`], a type as written before a legacy
/// attribute has supplied its outermost bound.
///
/// One constructor per line of the grammar. `Scalar` holds a fixed-width
/// number, `bool` or a value of an enum, never `string` or `bytes`: a text and a
/// byte string are `Text` and `Bytes`, whose bound is part of them.
///
/// Serialized as the model's other types are: a scalar is the bare string it
/// always was (`"int64"`), and each other constructor an object keyed by its
/// own name, its bound beside it: `{"string": 8}`, `{"bytes": 4}`,
/// `{"optional": "int64"}`, `{"record": "Item"}`, `{"union": "Shape"}`,
/// `{"list": "uint8", "max": 2}`, `{"map": "uint32", "value": "int64", "max":
/// 4}`, `{"set": "uint32", "max": 4}`, `{"decimal": {"precision": 9, "scale":
/// 2}}`. A text, byte string or list whose bound
/// is not written (an algorithm's parameter, whose outermost bound is its
/// argument's) is the shape it had before a type held bounds: `"string"`,
/// `"bytes"`, `{"list": "uint8"}`; a map or a set leaves out its `max`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TypeOf<B> {
    /// A fixed-width number, `bool`, or `enum:<alias>`.
    Scalar(SceType),
    /// `string[B]`: a UTF-8 text of at most `max` bytes.
    Text { max: B },
    /// `bytes[B]`: a byte string of at most `max` bytes.
    Bytes { max: B },
    /// `regexp[B]`: a regular expression supplied at run time, a text of at
    /// most `max` bytes that is an I-Regexp (RFC 9485) whose Thompson
    /// automaton has at most the build's `regexp_nfa_states` states
    /// (docs/adr/0149, D3). It is held, sent and saved as a `string[B]` is,
    /// and made only by `regexp(t)` or a decode, each of which checks it, so
    /// no value of it is ever invalid.
    Regexp { max: B },
    /// `optional<T>`: absent, or a value of `elem`. `elem` is never itself
    /// optional.
    Optional { elem: Box<TypeOf<B>> },
    /// `record:<alias>`: a value of the struct the aliased event schema declares.
    Record { alias: String },
    /// `union:<alias>`: a value of exactly one case of the union the aliased
    /// document declares, its tag naming which (docs/adr/0092, section 1).
    /// Like a record it states no bound of its own: its largest value is its
    /// largest case.
    Union { alias: String },
    /// `list<T>[B]`: an ordered sequence of at most `max` values of `elem`.
    List { elem: Box<TypeOf<B>>, max: B },
    /// `map<K, T>[B]`: at most `max` entries, each a key of `key` and a value
    /// of `value`, no two keys equal, walked in `order`: the order each key
    /// was first put (docs/adr/0108, D1 and D2), or the comparison
    /// `map<K, T, order:<alias>>[B]` names (docs/adr/0207, D1). `key` is a key
    /// type ([`TypeRefusal::NotAKey`]); its bound states no lower count.
    Map {
        key: Box<TypeOf<B>>,
        value: Box<TypeOf<B>>,
        max: B,
        order: MapOrder,
        lookup: MapLookup,
    },
    /// `set<K>[B]`: at most `max` keys of `key`, no two equal, walked in
    /// `order`: a map whose value carries nothing (docs/adr/0108, D1;
    /// docs/adr/0207, D1).
    Set {
        key: Box<TypeOf<B>>,
        max: B,
        order: MapOrder,
        lookup: MapLookup,
    },
    /// `decimal(P, S)`: a number of at most `P` significant digits, `S` of them
    /// after the point, held exactly as its coefficient at that scale
    /// (docs/adr/0162, D1). Like a number it states no bound: its sizes are terms
    /// of its parameters.
    Decimal(DecimalType),
    /// `$<name>`: a type parameter of a generic document (docs/adr/0166, D1),
    /// a type the document does not fix. It is equal only to itself, and each
    /// instance writes its argument in its place (D5); like a record it states
    /// no bound of its own.
    Param { name: String },
    /// `record:<alias>[N]` or `union:<alias>[N, depth D]`: a value of the
    /// member `alias` names of an inductive document, a finite tree of at most
    /// `nodes` nodes and, where `depth` is stated, of at most that many levels
    /// (docs/adr/0164, D3). `sort` is the constructor the use writes, which
    /// is the member's own. The bracket is written on every use of a member
    /// outside its document and on no other record or union, so it is part of
    /// the type as written, whatever stands in the other bound slots; whether
    /// `alias` names a member of that sort, and whether the bounds leave the
    /// type a value, is judged where the document's imports are read
    /// ([`crate::forge::inductive`]).
    ///
    /// The two bounds are boxed: a use of a member is rare beside the other
    /// constructors, and held inline its two bounds would make every type of
    /// the grammar nearly twice its size.
    Inductive {
        sort: MemberSort,
        alias: String,
        nodes: Box<Bound>,
        depth: Option<Box<Bound>>,
    },
    /// `json_object[B, depth D, members K]`: a JSON object of a shape no
    /// document declares, held as its canonical text and made only by the one
    /// reader of it (docs/adr/0163, "Amendment (2026-12-25)", A1). Its three
    /// bounds are part of the type as written, whatever stands in the other
    /// bound slots, and boxed as a member's are.
    JsonObject(Box<JsonObjectType>),
}

/// The constructor a member of an inductive document is (docs/adr/0164, D1):
/// a record member, a product of its fields, or a union member, a sum of its
/// cases. A use of the member writes it as its prefix.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "lowercase")]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub enum MemberSort {
    Record,
    Union,
}

impl MemberSort {
    /// The constructor's name as the grammar spells it: `record` or `union`.
    pub fn word(self) -> &'static str {
        match self {
            Self::Record => "record",
            Self::Union => "union",
        }
    }
}

/// The order a map or a set is walked in (docs/adr/0207, D1): the order each
/// key was first put (docs/adr/0108, D2), where its type names none, or the
/// order of the comparison `order:<alias>` names, an algorithm the document
/// imports that answers whether one key is walked before another (D2). It is
/// part of the type, as a bound is: two maps of two orders are two types, and
/// a map is taken whole only into a place of its own order.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum MapOrder {
    /// No order is written: the order each key was first put.
    #[default]
    Put,
    /// `order:<alias>`: the comparison the alias names.
    By(String),
}

impl MapOrder {
    /// The word a type writes its order after, before `:` and the alias.
    pub const WORD: &'static str = "order";

    /// The alias of the comparison the order names, or `None` for the order
    /// each key was first put.
    pub fn comparison(&self) -> Option<&str> {
        match self {
            Self::Put => None,
            Self::By(alias) => Some(alias),
        }
    }

    /// The order as the type writes it after its key, or after its value for
    /// a map: `, order:<alias>`, or nothing for the put order.
    fn written_after(&self) -> String {
        match self {
            Self::Put => String::new(),
            Self::By(alias) => format!(", {}:{alias}", Self::WORD),
        }
    }
}

/// How a map or a set finds a key (docs/adr/0263, D1): by the hash index a lane
/// keeps (docs/adr/0108, D8), where its type names none, or by a binary search
/// of its keys in order, `lookup:sorted`, whose worst case is the binary digits
/// of the entries held. It is part of the type, as a bound is: two maps of two
/// lookups are two types, and a map is taken whole only into a place of its own
/// lookup. It changes nothing a document or a host sees.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum MapLookup {
    /// No lookup is written: the lane's hash index.
    #[default]
    Hashed,
    /// `lookup:sorted`: a binary search of the keys in order.
    Sorted,
}

impl MapLookup {
    /// The word a type writes its lookup after, before `:` and its name.
    pub const WORD: &'static str = "lookup";
    /// The name of the one lookup a type writes.
    pub const SORTED: &'static str = "sorted";

    /// The name the type writes, or `None` for the hashed lookup, which is
    /// written by nothing.
    pub fn word(self) -> Option<&'static str> {
        match self {
            Self::Hashed => None,
            Self::Sorted => Some(Self::SORTED),
        }
    }

    /// The lookup as the type writes it after its order.
    fn written_after(self) -> &'static str {
        match self {
            Self::Hashed => "",
            Self::Sorted => ", lookup:sorted",
        }
    }
}

/// A map or a set a type holds whose type names a comparison it is walked in
/// ([`TypeOf::ordered_maps`], docs/adr/0207, D1): the map, its key, and the
/// alias of the comparison.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OrderedMap<'a, B> {
    pub map: &'a TypeOf<B>,
    pub key: &'a TypeOf<B>,
    pub comparison: &'a str,
}

/// One use of a member of an inductive document a type holds
/// ([`TypeOf::member_uses`]): the constructor it writes, the alias of the
/// import it names, and its bounds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MemberUse<'a> {
    pub sort: MemberSort,
    pub alias: &'a str,
    pub nodes: &'a Bound,
    pub depth: Option<&'a Bound>,
}

/// A node bound or a depth bound as the bracket of a member's use writes it,
/// without the brackets: `512` or `config_nodes=512`.
fn bound_inside(bound: &Bound) -> String {
    match &bound.limit {
        Some(name) => format!("{name}={}", bound.max),
        None => bound.max.to_string(),
    }
}

/// The bracket of a member's use (docs/adr/0164, D3): its node bound, and its
/// depth bound after a comma where it states one.
fn member_bracket(nodes: &Bound, depth: Option<&Bound>) -> String {
    match depth {
        Some(depth) => format!("[{}, depth {}]", bound_inside(nodes), bound_inside(depth)),
        None => format!("[{}]", bound_inside(nodes)),
    }
}

impl<B: BoundSlot> Serialize for TypeOf<B> {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeMap;
        fn keyed<S: serde::Serializer>(
            serializer: S,
            key: &str,
            bound: &Bound,
        ) -> Result<S::Ok, S::Error> {
            let mut map = serializer.serialize_map(Some(1))?;
            map.serialize_entry(key, bound)?;
            map.end()
        }
        match self {
            Self::Scalar(t) => t.serialize(serializer),
            Self::Text { max } => match max.stated() {
                Some(bound) => keyed(serializer, "string", bound),
                None => SceType::String.serialize(serializer),
            },
            Self::Regexp { max } => match max.stated() {
                Some(bound) => keyed(serializer, "regexp", bound),
                None => serializer.serialize_str("regexp"),
            },
            Self::Bytes { max } => match max.stated() {
                Some(bound) => keyed(serializer, "bytes", bound),
                None => SceType::Bytes.serialize(serializer),
            },
            Self::Optional { elem } => {
                let mut map = serializer.serialize_map(Some(1))?;
                map.serialize_entry("optional", &**elem)?;
                map.end()
            }
            Self::Record { alias } => {
                let mut map = serializer.serialize_map(Some(1))?;
                map.serialize_entry("record", alias)?;
                map.end()
            }
            // docs/adr/0092, section 1.1, item 4: a type that holds no union
            // exports as it always did.
            Self::Union { alias } => {
                let mut map = serializer.serialize_map(Some(1))?;
                map.serialize_entry("union", alias)?;
                map.end()
            }
            Self::List { elem, max } => {
                let stated = max.stated();
                // The lower count beside the bound, where one is stated
                // (docs/adr/0086, section 15.3): a list that states none is
                // the shape it always was.
                let least = stated.map_or(0, |bound| bound.min);
                let entries = 1 + usize::from(stated.is_some()) + usize::from(least > 0);
                let mut map = serializer.serialize_map(Some(entries))?;
                map.serialize_entry("list", &**elem)?;
                if let Some(bound) = stated {
                    map.serialize_entry("max", bound)?;
                }
                if least > 0 {
                    map.serialize_entry("min", &least)?;
                }
                map.end()
            }
            // docs/adr/0108, D1: keyed by its constructor, as a list is, its
            // value and its bound beside it; no lower count, which neither
            // states. The comparison its type names, where it names one, is
            // its `order` (docs/adr/0207, D1).
            Self::Map {
                key,
                value,
                max,
                order,
                lookup,
            } => {
                let stated = max.stated();
                let comparison = order.comparison();
                let lookup = lookup.word();
                let entries = 2
                    + usize::from(stated.is_some())
                    + usize::from(comparison.is_some())
                    + usize::from(lookup.is_some());
                let mut map = serializer.serialize_map(Some(entries))?;
                map.serialize_entry("map", &**key)?;
                map.serialize_entry("value", &**value)?;
                if let Some(bound) = stated {
                    map.serialize_entry("max", bound)?;
                }
                if let Some(alias) = comparison {
                    map.serialize_entry(MapOrder::WORD, alias)?;
                }
                if let Some(word) = lookup {
                    map.serialize_entry(MapLookup::WORD, word)?;
                }
                map.end()
            }
            Self::Set {
                key,
                max,
                order,
                lookup,
            } => {
                let stated = max.stated();
                let comparison = order.comparison();
                let lookup = lookup.word();
                let entries = 1
                    + usize::from(stated.is_some())
                    + usize::from(comparison.is_some())
                    + usize::from(lookup.is_some());
                let mut map = serializer.serialize_map(Some(entries))?;
                map.serialize_entry("set", &**key)?;
                if let Some(bound) = stated {
                    map.serialize_entry("max", bound)?;
                }
                if let Some(alias) = comparison {
                    map.serialize_entry(MapOrder::WORD, alias)?;
                }
                if let Some(word) = lookup {
                    map.serialize_entry(MapLookup::WORD, word)?;
                }
                map.end()
            }
            Self::Decimal(decimal) => {
                let mut map = serializer.serialize_map(Some(1))?;
                map.serialize_entry("decimal", decimal)?;
                map.end()
            }
            // docs/adr/0166, D6: a generic crosses the forge-AST with its
            // parameters, each use keyed by its constructor as a record is.
            Self::Param { name } => {
                let mut map = serializer.serialize_map(Some(1))?;
                map.serialize_entry("param", name)?;
                map.end()
            }
            // docs/adr/0164, D3: keyed by its constructor as a record or a
            // union is, its node bound beside it and its depth bound where it
            // states one.
            Self::Inductive {
                sort,
                alias,
                nodes,
                depth,
            } => {
                let mut map = serializer.serialize_map(Some(2 + usize::from(depth.is_some())))?;
                map.serialize_entry(sort.word(), alias)?;
                map.serialize_entry("nodes", nodes)?;
                if let Some(depth) = depth {
                    map.serialize_entry("depth", depth)?;
                }
                map.end()
            }
            // docs/adr/0163, "Amendment (2026-12-25)", A1: keyed by its
            // constructor with its bound of bytes, its other two beside it.
            Self::JsonObject(object) => {
                let mut map = serializer.serialize_map(Some(3))?;
                map.serialize_entry(JsonObjectType::WORD, &object.bytes)?;
                map.serialize_entry("depth", &object.depth)?;
                map.serialize_entry("members", &object.members)?;
                map.end()
            }
        }
    }
}

/// The schema of the shape [`TypeOf`]'s `Serialize` writes: one definition
/// for a [`ValueType`], whose every bound is required, and one for a
/// [`WrittenType`], whose bounds may be left out.
#[cfg(test)]
impl<B: BoundSlot> schemars::JsonSchema for TypeOf<B> {
    fn schema_name() -> String {
        B::SCHEMA_NAME.to_string()
    }

    fn json_schema(generator: &mut schemars::gen::SchemaGenerator) -> schemars::schema::Schema {
        let scalar = generator.subschema_for::<SceType>();
        let this = generator.subschema_for::<Self>();
        // A bound, and a list's lower count: one of zero is not written, so one
        // that is written is at least 1 too.
        let bound = serde_json::json!({"type": "integer", "format": "uint32", "minimum": 1});
        // An upper bound may be a bound parameter of a generic document,
        // spelled `$N` (docs/adr/0166, D2), or an expression of them
        // (docs/adr/0192, D1); a lower count is a number.
        let upper = serde_json::json!({"anyOf": [
            bound.clone(),
            {"type": "string", "pattern": BOUND_EXPR_PATTERN}
        ]});
        let list_required = if B::REQUIRED {
            serde_json::json!(["list", "max"])
        } else {
            serde_json::json!(["list"])
        };
        let (map_required, set_required) = if B::REQUIRED {
            (
                serde_json::json!(["map", "value", "max"]),
                serde_json::json!(["set", "max"]),
            )
        } else {
            (
                serde_json::json!(["map", "value"]),
                serde_json::json!(["set"]),
            )
        };
        let mut schema = serde_json::json!({
            "description": "A type of the one type grammar (docs/adr/0086, section 1): a \
                            scalar's bare name, or an object keyed by its constructor, its \
                            bound beside it.",
            "anyOf": [
                scalar,
                {"type": "object", "required": ["string"], "properties": {"string": upper}},
                {"type": "object", "required": ["bytes"], "properties": {"bytes": upper}},
                {"type": "object", "required": ["regexp"], "properties": {"regexp": upper}},
                {"type": "object", "required": ["optional"], "properties": {"optional": this}},
                {"type": "object", "required": ["record"], "properties": {"record": {"type": "string"}}},
                {"type": "object", "required": ["union"], "properties": {"union": {"type": "string"}}},
                {
                    "type": "object",
                    "required": list_required,
                    "properties": {"list": this, "max": upper, "min": bound}
                },
                {
                    "type": "object",
                    "required": map_required,
                    "properties": {
                        "map": this,
                        "value": this,
                        "max": upper,
                        "order": {"type": "string"},
                        "lookup": {"const": "sorted"}
                    }
                },
                {
                    "type": "object",
                    "required": set_required,
                    "properties": {
                        "set": this,
                        "max": upper,
                        "order": {"type": "string"},
                        "lookup": {"const": "sorted"}
                    }
                },
                {
                    "type": "object",
                    "required": ["decimal"],
                    "properties": {"decimal": generator.subschema_for::<DecimalType>()}
                },
                {"type": "object", "required": ["param"], "properties": {"param": {"type": "string"}}},
                {
                    "type": "object",
                    "required": ["record", "nodes"],
                    "properties": {"record": {"type": "string"}, "nodes": bound, "depth": bound}
                },
                {
                    "type": "object",
                    "required": ["union", "nodes"],
                    "properties": {"union": {"type": "string"}, "nodes": bound, "depth": bound}
                },
                {
                    "type": "object",
                    "required": ["json_object", "depth", "members"],
                    "properties": {"json_object": bound, "depth": bound, "members": bound}
                }
            ]
        });
        // A type that leaves a bound out writes a text, a byte string and a
        // regexp of no bound by the bare name (the serializer above). The first
        // two are names of `SceType`, which the scalar arm admits; a regexp is no
        // scalar, so its bare name is an arm of its own, beside its keyed one. A
        // value type states every bound and never writes it.
        if !B::REQUIRED {
            let arms = schema["anyOf"]
                .as_array_mut()
                .expect("the arms of a type are an array");
            let keyed_regexp = arms
                .iter()
                .position(|arm| arm["required"] == serde_json::json!(["regexp"]))
                .expect("a regexp has a keyed arm");
            arms.insert(
                keyed_regexp + 1,
                serde_json::json!({"type": "string", "const": "regexp"}),
            );
        }
        serde_json::from_value(schema).expect("the schema of a type is a JSON schema")
    }
}

/// A type whose every bound is stated: what a position holds.
pub type ValueType = TypeOf<Bound>;

/// A type as its author wrote it: a bound may be left to an attribute.
pub type WrittenType = TypeOf<Option<Bound>>;

/// Why no generator meets a type parameter: a generic document generates
/// nothing, and what reaches a generator is an instance, a written document of
/// concrete types (docs/adr/0166, D5 and D6).
pub const GENERIC_GENERATES_NOTHING: &str =
    "a type parameter reaches no generator: a generic document generates nothing, and each \
     instance is a written document of concrete types (docs/adr/0166, D5 and D6)";

/// What stands where a bound is written: a stated bound, or one that may be
/// absent. The one reading the printer needs of either.
pub trait BoundSlot {
    /// The name of the schema of a type of this kind.
    #[cfg(test)]
    const SCHEMA_NAME: &'static str;
    /// Whether a type of this kind states every bound.
    #[cfg(test)]
    const REQUIRED: bool;
    /// The bound written there, if one is.
    fn stated(&self) -> Option<&Bound>;
}

impl BoundSlot for Bound {
    #[cfg(test)]
    const SCHEMA_NAME: &'static str = "ValueType";
    #[cfg(test)]
    const REQUIRED: bool = true;
    fn stated(&self) -> Option<&Bound> {
        Some(self)
    }
}

impl BoundSlot for Option<Bound> {
    #[cfg(test)]
    const SCHEMA_NAME: &'static str = "WrittenType";
    #[cfg(test)]
    const REQUIRED: bool = false;
    fn stated(&self) -> Option<&Bound> {
        self.as_ref()
    }
}

/// The bracket after a type that takes a bound, or nothing where none is written.
fn bracket<B: BoundSlot>(f: &mut fmt::Formatter<'_>, max: &B) -> fmt::Result {
    match max.stated() {
        Some(bound) => write!(f, "{bound}"),
        None => Ok(()),
    }
}

impl<B: BoundSlot> fmt::Display for TypeOf<B> {
    /// The type as the grammar spells it, every bound in its bracket:
    /// `list<string[8]>[4]`, `optional<int64>`, `string[merge_text=96]`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Scalar(t) => write!(f, "{}", t.as_attr()),
            Self::Text { max } => {
                write!(f, "string")?;
                bracket(f, max)
            }
            Self::Regexp { max } => {
                write!(f, "regexp")?;
                bracket(f, max)
            }
            Self::Bytes { max } => {
                write!(f, "bytes")?;
                bracket(f, max)
            }
            Self::Optional { elem } => write!(f, "optional<{elem}>"),
            Self::Record { alias } => write!(f, "record:{alias}"),
            Self::Union { alias } => write!(f, "union:{alias}"),
            Self::List { elem, max } => {
                write!(f, "list<{elem}>")?;
                bracket(f, max)
            }
            Self::Map {
                key,
                value,
                max,
                order,
                lookup,
            } => {
                write!(
                    f,
                    "map<{key}, {value}{}{}>",
                    order.written_after(),
                    lookup.written_after()
                )?;
                bracket(f, max)
            }
            Self::Set {
                key,
                max,
                order,
                lookup,
            } => {
                write!(
                    f,
                    "set<{key}{}{}>",
                    order.written_after(),
                    lookup.written_after()
                )?;
                bracket(f, max)
            }
            Self::Decimal(decimal) => write!(f, "{decimal}"),
            Self::Param { name } => write!(f, "${name}"),
            Self::Inductive {
                sort,
                alias,
                nodes,
                depth,
            } => write!(
                f,
                "{}:{alias}{}",
                sort.word(),
                member_bracket(nodes, depth.as_deref())
            ),
            Self::JsonObject(object) => write!(f, "{object}"),
        }
    }
}

impl<B> TypeOf<B> {
    /// The name of the constructor at the top of the type, as a refusal names
    /// it: `list`, `map`, `set`, `optional`, `record`, `union`, `string`,
    /// `bytes`, `decimal`, or the scalar's own spelling.
    pub fn constructor(&self) -> String {
        match self {
            Self::Scalar(t) => t.as_attr(),
            Self::Text { .. } => "string".to_string(),
            Self::Regexp { .. } => "regexp".to_string(),
            Self::Bytes { .. } => "bytes".to_string(),
            Self::Optional { .. } => "optional".to_string(),
            Self::Record { .. } => "record".to_string(),
            Self::Union { .. } => "union".to_string(),
            Self::List { .. } => "list".to_string(),
            Self::Map { .. } => "map".to_string(),
            Self::Set { .. } => "set".to_string(),
            Self::Decimal(_) => "decimal".to_string(),
            Self::Param { name } => format!("${name}"),
            // docs/adr/0164, D3: the grammar gains no constructor; a member's
            // use is its record or its union.
            Self::Inductive { sort, .. } => sort.word().to_string(),
            Self::JsonObject(_) => JsonObjectType::WORD.to_string(),
        }
    }

    /// The outermost map or set the type holds at any depth, itself
    /// included, or `None`: what a position no map stands in yet names when it
    /// refuses one (docs/adr/0108, D7 and D10).
    pub fn keyed(&self) -> Option<&Self> {
        let mut found = None;
        self.walk(&mut |ty| {
            if found.is_none() && matches!(ty, Self::Map { .. } | Self::Set { .. }) {
                found = Some(ty);
            }
        });
        found
    }

    /// The key of a map or a set, or `None` for any other type.
    pub fn map_key(&self) -> Option<&Self> {
        match self {
            Self::Map { key, .. } | Self::Set { key, .. } => Some(key),
            Self::Scalar(_)
            | Self::Text { .. }
            | Self::Regexp { .. }
            | Self::Bytes { .. }
            | Self::Optional { .. }
            | Self::Record { .. }
            | Self::Union { .. }
            | Self::List { .. }
            | Self::Decimal(_)
            | Self::Param { .. }
            | Self::JsonObject(_)
            | Self::Inductive { .. } => None,
        }
    }

    /// The outermost map or set the type holds at any depth, itself included,
    /// whose type names the sorted lookup (docs/adr/0263, D1), or `None`: what
    /// a lowering that keeps no such map refuses by name (D6).
    pub fn sorted_map(&self) -> Option<&Self> {
        let mut found = None;
        self.walk(&mut |ty| {
            if found.is_none()
                && matches!(
                    ty,
                    Self::Map {
                        lookup: MapLookup::Sorted,
                        ..
                    } | Self::Set {
                        lookup: MapLookup::Sorted,
                        ..
                    }
                )
            {
                found = Some(ty);
            }
        });
        found
    }

    /// How a map or a set finds a key (docs/adr/0263, D1), or `None` for any
    /// other type.
    pub fn map_lookup(&self) -> Option<MapLookup> {
        match self {
            Self::Map { lookup, .. } | Self::Set { lookup, .. } => Some(*lookup),
            Self::Scalar(_)
            | Self::Text { .. }
            | Self::Regexp { .. }
            | Self::Bytes { .. }
            | Self::Optional { .. }
            | Self::Record { .. }
            | Self::Union { .. }
            | Self::List { .. }
            | Self::Decimal(_)
            | Self::Param { .. }
            | Self::JsonObject(_)
            | Self::Inductive { .. } => None,
        }
    }

    /// The order a map or a set is walked in (docs/adr/0207, D1), or `None`
    /// for any other type.
    pub fn map_order(&self) -> Option<&MapOrder> {
        match self {
            Self::Map { order, .. } | Self::Set { order, .. } => Some(order),
            Self::Scalar(_)
            | Self::Text { .. }
            | Self::Regexp { .. }
            | Self::Bytes { .. }
            | Self::Optional { .. }
            | Self::Record { .. }
            | Self::Union { .. }
            | Self::List { .. }
            | Self::Decimal(_)
            | Self::Param { .. }
            | Self::JsonObject(_)
            | Self::Inductive { .. } => None,
        }
    }

    /// The outermost map or set the type holds at any depth, itself included,
    /// whose type names a comparison it is walked in (docs/adr/0207, D1), or
    /// `None`: what a lowering that walks no map in such an order refuses by
    /// name (D8).
    pub fn ordered_map(&self) -> Option<&Self> {
        self.ordered_maps().first().map(|ordered| ordered.map)
    }

    /// Every map or set the type holds at any depth, itself included, whose
    /// type names a comparison it is walked in (docs/adr/0207, D1), outermost
    /// first, each with its key and the alias of its comparison: what the
    /// comparison is judged against where the type is declared (D2).
    pub fn ordered_maps(&self) -> Vec<OrderedMap<'_, B>> {
        let mut found = Vec::new();
        self.walk(&mut |ty| {
            let comparison = ty.map_order().and_then(MapOrder::comparison);
            if let (Some(comparison), Some(key)) = (comparison, ty.map_key()) {
                found.push(OrderedMap {
                    map: ty,
                    key,
                    comparison,
                });
            }
        });
        found
    }

    /// The value of a map, or `None` for a set, whose entries carry none, and
    /// for any other type.
    pub fn map_value(&self) -> Option<&Self> {
        match self {
            Self::Map { value, .. } => Some(value),
            Self::Scalar(_)
            | Self::Text { .. }
            | Self::Regexp { .. }
            | Self::Bytes { .. }
            | Self::Optional { .. }
            | Self::Record { .. }
            | Self::Union { .. }
            | Self::List { .. }
            | Self::Set { .. }
            | Self::Decimal(_)
            | Self::Param { .. }
            | Self::JsonObject(_)
            | Self::Inductive { .. } => None,
        }
    }

    /// Whether the record `alias` stands in the type where a record that holds
    /// a map is held (docs/adr/0108, D13 item 2): the type is that record
    /// whole, or a map that holds it as its value, at any depth of a map held
    /// at a key.
    pub fn holds_whole_or_at_a_key(&self, alias: &str) -> bool {
        let mut part = Some(self);
        while let Some(ty) = part {
            if matches!(ty, Self::Record { alias: named } if named == alias) {
                return true;
            }
            part = ty.map_value();
        }
        false
    }

    /// Whether the type is a value a statechart's map holds at a key
    /// (docs/adr/0108, D3 and D12): a number, a bool, an enum, a text, a byte
    /// string or a record; a list of fixed-width numbers, bools or records, as a
    /// list variable holds one; a set; or a map whose value is again one of
    /// these. An optional value and a union are none, and nor is a list of
    /// anything else, a map held inside a list among it. A value of a member of
    /// an inductive document is none: no lowering holds one yet
    /// (docs/adr/0164, D13).
    pub fn held_at_a_key(&self) -> bool {
        match self {
            Self::Scalar(_)
            | Self::Text { .. }
            | Self::Bytes { .. }
            | Self::Record { .. }
            | Self::Set { .. } => true,
            Self::List { elem, .. } => match &**elem {
                Self::Scalar(t) => WrittenType::list_elem_admitted(t),
                Self::Record { .. } => true,
                Self::Text { .. }
                | Self::Regexp { .. }
                | Self::Bytes { .. }
                | Self::Optional { .. }
                | Self::Union { .. }
                | Self::List { .. }
                | Self::Map { .. }
                | Self::Set { .. }
                | Self::Decimal(_)
                | Self::Param { .. }
                | Self::JsonObject(_)
                | Self::Inductive { .. } => false,
            },
            Self::Map { value, .. } => value.held_at_a_key(),
            Self::Optional { .. } | Self::Union { .. } | Self::Inductive { .. } => false,
            // docs/adr/0163, "Amendment (2026-12-25)", A1: a map holds none.
            Self::JsonObject(_) => false,
            // A decimal is held at a key where a lowering holds one (docs/adr/0162,
            // Order of work), and no lowering of a statechart's map does yet.
            Self::Decimal(_) => false,
            // docs/adr/0149, D6: what a put writes is held to no check of a
            // regular expression, so a map holds none at a key.
            Self::Regexp { .. } => false,
            // docs/adr/0166, D4: a parameter is held where its classes entail
            // it, which the check once decides; read alone, it is not.
            Self::Param { .. } => false,
        }
    }

    /// Whether the type is a map, a set or a list: a container, which a map's
    /// value of it holds at a key only where a lowering holds a nested value
    /// (docs/adr/0108, D12), and which is read through its length, its keys or
    /// elements and a loop, never as an operand (D12 rule 6).
    pub fn is_container(&self) -> bool {
        matches!(
            self,
            Self::Map { .. } | Self::Set { .. } | Self::List { .. }
        )
    }

    /// The first decimal the type holds at any depth, itself included, in the
    /// order its parts are written; `None` for a type that holds none. A
    /// record's and a union's decimals are their own documents'.
    pub fn decimal_inside(&self) -> Option<DecimalType> {
        let mut found = None;
        self.walk(&mut |ty| {
            if let (None, Self::Decimal(decimal)) = (found, ty) {
                found = Some(*decimal);
            }
        });
        found
    }

    /// The aliases of every union the type names, in the order they are
    /// written, at every depth. The records a union's cases hold are its own
    /// document's, and are not among them.
    pub fn union_aliases(&self) -> Vec<&str> {
        let mut out = Vec::new();
        self.walk(&mut |ty| {
            if let Self::Union { alias } = ty {
                out.push(alias.as_str());
            }
        });
        out
    }

    /// Every use of a member of an inductive document the type holds, in the
    /// order they are written, at every depth (docs/adr/0164, D3). A record or
    /// a union written with no bracket is no use of a member, and is among
    /// [`Self::record_aliases`] and [`Self::union_aliases`] instead.
    pub fn member_uses(&self) -> Vec<MemberUse<'_>> {
        let mut out = Vec::new();
        self.walk(&mut |ty| {
            if let Self::Inductive {
                sort,
                alias,
                nodes,
                depth,
            } = ty
            {
                out.push(MemberUse {
                    sort: *sort,
                    alias,
                    nodes,
                    depth: depth.as_deref(),
                });
            }
        });
        out
    }

    /// The aliases of every enum the type names, in the order they are
    /// written, at every depth.
    pub fn enum_aliases(&self) -> Vec<&str> {
        let mut out = Vec::new();
        self.walk(&mut |ty| {
            if let Self::Scalar(SceType::Enum(reference)) = ty {
                out.push(reference.alias.as_str());
            }
        });
        out
    }

    /// The aliases of every record the type names, in the order they are
    /// written, at every depth.
    pub fn record_aliases(&self) -> Vec<&str> {
        let mut out = Vec::new();
        self.walk(&mut |ty| {
            if let Self::Record { alias } = ty {
                out.push(alias.as_str());
            }
        });
        out
    }

    /// The open value each open bound of the type names (`[@room]`,
    /// docs/adr/0206, D2), outermost first, each as often as a bound names it.
    pub fn open_values_named(&self) -> Vec<&str>
    where
        B: BoundSlot,
    {
        let mut out = Vec::new();
        self.walk(&mut |ty| {
            let stated = match ty {
                Self::Text { max }
                | Self::Regexp { max }
                | Self::Bytes { max }
                | Self::List { max, .. }
                | Self::Map { max, .. }
                | Self::Set { max, .. } => max.stated(),
                Self::Scalar(_)
                | Self::Optional { .. }
                | Self::Record { .. }
                | Self::Union { .. }
                | Self::Decimal(_)
                | Self::Param { .. }
                | Self::JsonObject(_)
                | Self::Inductive { .. } => None,
            };
            if let Some(open) = stated.and_then(|bound| bound.open.as_ref()) {
                out.push(open.name.as_str());
            }
        });
        out
    }

    /// Every type the type is made of, itself first, outermost to innermost;
    /// a map's key before its value.
    fn walk<'a>(&'a self, visit: &mut dyn FnMut(&'a Self)) {
        visit(self);
        match self {
            Self::Optional { elem } | Self::List { elem, .. } => elem.walk(visit),
            Self::Map { key, value, .. } => {
                key.walk(visit);
                value.walk(visit);
            }
            Self::Set { key, .. } => key.walk(visit),
            // A member's fields are its own document's, as a record's are.
            Self::Scalar(_)
            | Self::Text { .. }
            | Self::Regexp { .. }
            | Self::Bytes { .. }
            | Self::Record { .. }
            | Self::Union { .. }
            | Self::Decimal(_)
            | Self::Param { .. }
            | Self::JsonObject(_)
            | Self::Inductive { .. } => {}
        }
    }

    /// How deep the type nests: 1 for a type of no element, one more for each
    /// `optional<…>`, `list<…>`, `map<…>` and `set<…>` around it, a map as deep
    /// as the deeper of its key and its value.
    pub fn depth(&self) -> usize {
        match self {
            Self::Optional { elem } | Self::List { elem, .. } => 1 + elem.depth(),
            Self::Map { key, value, .. } => 1 + key.depth().max(value.depth()),
            Self::Set { key, .. } => 1 + key.depth(),
            Self::Scalar(_)
            | Self::Text { .. }
            | Self::Regexp { .. }
            | Self::Bytes { .. }
            | Self::Record { .. }
            | Self::Union { .. }
            | Self::Decimal(_)
            | Self::Param { .. }
            | Self::JsonObject(_)
            | Self::Inductive { .. } => 1,
        }
    }

    /// The type as one scalar: a fixed-width number, `bool` or an enum, or a
    /// text or a byte string read as `string` or `bytes`; `None` for a list,
    /// a map, a set, a record, a union or an optional value. An optional
    /// scalar is not a scalar: a value of it may be absent. A written type and
    /// a resolved one answer alike: the bound plays no part. A decimal is one
    /// value too, and no scalar the backends share a spelling of: it is
    /// [`Self::decimal`].
    pub fn scalar(&self) -> Option<&SceType> {
        match self {
            Self::Scalar(t) => Some(t),
            Self::Text { .. } | Self::Regexp { .. } => Some(&TEXT_SCALAR),
            Self::Bytes { .. } => Some(&BYTES_SCALAR),
            Self::List { .. }
            | Self::Map { .. }
            | Self::Set { .. }
            | Self::Record { .. }
            | Self::Union { .. }
            | Self::Optional { .. }
            | Self::Decimal(_)
            | Self::Param { .. }
            | Self::JsonObject(_)
            | Self::Inductive { .. } => None,
        }
    }

    /// Whether a value of the type is a regular expression supplied at run time
    /// (docs/adr/0149, D3), `regexp[N]` or `optional<regexp[N]>`: a place of it
    /// is given a value by the one judge of
    /// [`crate::forge::regexp_value`]. The bound plays no part.
    pub fn is_regexp(&self) -> bool {
        match self {
            Self::Regexp { .. } => true,
            Self::Optional { elem } => matches!(**elem, Self::Regexp { .. }),
            Self::Scalar(_)
            | Self::Text { .. }
            | Self::Bytes { .. }
            | Self::List { .. }
            | Self::Map { .. }
            | Self::Set { .. }
            | Self::Record { .. }
            | Self::Union { .. }
            | Self::Decimal(_)
            | Self::Param { .. }
            | Self::JsonObject(_)
            | Self::Inductive { .. } => false,
        }
    }

    /// The decimal a value of the type is (docs/adr/0162, D1), and `None` for
    /// every other type, an optional decimal among them, a value of which may be
    /// absent.
    pub fn decimal(&self) -> Option<DecimalType> {
        match self {
            Self::Decimal(decimal) => Some(*decimal),
            Self::Scalar(_)
            | Self::Text { .. }
            | Self::Regexp { .. }
            | Self::Bytes { .. }
            | Self::Optional { .. }
            | Self::List { .. }
            | Self::Map { .. }
            | Self::Set { .. }
            | Self::Record { .. }
            | Self::Union { .. }
            | Self::Param { .. }
            | Self::JsonObject(_)
            | Self::Inductive { .. } => None,
        }
    }

    /// The decimal a value of the type is where it is present: of
    /// `decimal(P, S)` and of `optional<decimal(P, S)>`; `None` for every other
    /// type, one that holds a decimal inside a list or a record among them.
    pub fn present_decimal(&self) -> Option<DecimalType> {
        self.optional_elem().unwrap_or(self).decimal()
    }

    /// The JSON object of no schema a value of the type is, where present:
    /// `json_object[...]` or `optional<json_object[...]>` (docs/adr/0163,
    /// "Amendment (2026-12-25)", A1), and `None` for every other type.
    pub fn json_object(&self) -> Option<&JsonObjectType> {
        match self {
            Self::JsonObject(object) => Some(object),
            Self::Optional { elem } => elem.json_object(),
            Self::Scalar(_)
            | Self::Text { .. }
            | Self::Regexp { .. }
            | Self::Bytes { .. }
            | Self::List { .. }
            | Self::Map { .. }
            | Self::Set { .. }
            | Self::Record { .. }
            | Self::Union { .. }
            | Self::Decimal(_)
            | Self::Param { .. }
            | Self::Inductive { .. } => None,
        }
    }

    /// The first JSON object of no schema the type holds at any depth, itself
    /// included, in the order its parts are written; `None` for a type that
    /// holds none. A record's and a union's are their own documents'.
    pub fn json_object_inside(&self) -> Option<&JsonObjectType> {
        let mut found = None;
        self.walk(&mut |ty| {
            if let (None, Self::JsonObject(object)) = (found, ty) {
                found = Some(&**object);
            }
        });
        found
    }

    /// The element of an optional value, or `None` for any other type. A
    /// written type and a resolved one answer alike: the bound plays no part.
    pub fn optional_elem(&self) -> Option<&Self> {
        match self {
            Self::Optional { elem } => Some(elem),
            Self::Scalar(_)
            | Self::Text { .. }
            | Self::Regexp { .. }
            | Self::Bytes { .. }
            | Self::List { .. }
            | Self::Map { .. }
            | Self::Set { .. }
            | Self::Record { .. }
            | Self::Union { .. }
            | Self::Decimal(_)
            | Self::Param { .. }
            | Self::JsonObject(_)
            | Self::Inductive { .. } => None,
        }
    }

    /// The type parameters the type names, in the order they are written,
    /// at every depth (docs/adr/0166, D1).
    pub fn type_params(&self) -> Vec<&str> {
        let mut out = Vec::new();
        self.walk(&mut |ty| {
            if let Self::Param { name } = ty {
                out.push(name.as_str());
            }
        });
        out
    }
}

impl<B: BoundSlot> TypeOf<B> {
    /// The bound parameters the type names, each bound's in the order of
    /// their names, the bounds in the order they are written, at every depth
    /// (docs/adr/0166, D1; docs/adr/0192, D1).
    pub fn bound_params(&self) -> Vec<&str> {
        self.stated_bounds()
            .into_iter()
            .flat_map(Bound::parameters)
            .collect()
    }

    /// Every bound the type states of a length, in the order they are
    /// written, at every depth: a text's, a byte string's, a list's, a map's
    /// and a set's, and no node bound of a member of an inductive document,
    /// which its own rule reads (docs/adr/0164, D3).
    pub fn stated_bounds(&self) -> Vec<&Bound> {
        let mut out = Vec::new();
        self.walk(&mut |ty| {
            let max = match ty {
                Self::Text { max }
                | Self::Regexp { max }
                | Self::Bytes { max }
                | Self::List { max, .. }
                | Self::Map { max, .. }
                | Self::Set { max, .. } => max.stated(),
                Self::Scalar(_)
                | Self::Optional { .. }
                | Self::Record { .. }
                | Self::Union { .. }
                | Self::Decimal(_)
                | Self::Param { .. } => None,
                // A member's bracket is read by its own rule, which names no
                // bound parameter (docs/adr/0164, D3).
                Self::Inductive { .. } => None,
                // Nor do the three of a JSON object of no schema (docs/adr/0163,
                // "Amendment (2026-12-25)", A1), each a number or `name=N`.
                Self::JsonObject(_) => None,
            };
            if let Some(bound) = max {
                out.push(bound);
            }
        });
        out
    }
}

/// Why a type is no key by its constructor alone (docs/adr/0108, D1), or
/// `None` for one that may be a key: a fixed-width integer, `bool`, an enum, a
/// text, a byte string or a record. Whether a record's fields are keys is read
/// from the record ([`map_key_refusal`]).
fn not_a_key_by_constructor<B>(key: &TypeOf<B>) -> Option<NotAKeyWhy> {
    match key {
        TypeOf::Scalar(SceType::Float32 | SceType::Float64) => Some(NotAKeyWhy::Float),
        TypeOf::Scalar(_)
        | TypeOf::Text { .. }
        | TypeOf::Regexp { .. }
        | TypeOf::Bytes { .. }
        | TypeOf::Record { .. }
        | TypeOf::Decimal(_) => None,
        TypeOf::Optional { .. } => Some(NotAKeyWhy::MayBeAbsent),
        TypeOf::Union { .. } => Some(NotAKeyWhy::Union),
        TypeOf::List { .. } | TypeOf::Map { .. } | TypeOf::Set { .. } => {
            Some(NotAKeyWhy::Collection)
        }
        TypeOf::Inductive { .. } => Some(NotAKeyWhy::Inductive),
        TypeOf::JsonObject(_) => Some(NotAKeyWhy::JsonObject),
        // docs/adr/0166, D2 and D4: a parameter is a key where it holds the
        // class `key`, which the check once decides of its declaration.
        TypeOf::Param { .. } => None,
    }
}

/// Why a type's text is refused: what it breaks, and where in the type.
///
/// `place` is the part of the type the refusal is about, spelled as the
/// grammar spells it, so a refusal of `list<list<string>[4]>[3]` names
/// `string` and not the whole type.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TypeRefusal {
    /// A word that names no type: a misspelled keyword, or an empty one.
    Unknown { written: String },
    /// The text is not a type of the grammar past `place`: a missing `<`,
    /// `>` or `]`, or text after the type.
    Malformed {
        place: String,
        expected: &'static str,
    },
    /// A bracket that is not a positive 32-bit integer or `name=N`.
    BadBound { place: String, written: String },
    /// A bound naming an open value (`[@room]`, docs/adr/0206, D2) in a type
    /// that is no statechart variable's: `place` is the part of the type,
    /// `written` the bracket's text.
    OpenBoundMisplaced { place: String, written: String },
    /// A bound expression whose `/` divides by what is no positive natural
    /// written in digits (docs/adr/0192, D1): `place` is the part of the
    /// type, `written` the right operand.
    BadDivisor { place: String, written: String },
    /// A lower count beside a bound written as an expression of bound
    /// parameters (docs/adr/0192, D1): `place` is the part of the type.
    ExpressionBesideCount { place: String },
    /// A bracket on a type that has no bound: a number, `bool`, an enum, a
    /// record, a union or an optional.
    BoundOnUnboundable { place: String },
    /// `optional<optional<T>>`.
    NestedOptional { place: String },
    /// A text, byte string or list with no bound.
    Unbounded { place: String },
    /// The outermost type carries a bracket and an attribute bounds it too.
    BothForms { place: String },
    /// An attribute states a bound beside a type that has none to state.
    NothingToBound { place: String },
    /// A depth bound past the node bound of a member's use, as written or
    /// after a build moved either (docs/adr/0164, D3): a path from the root of
    /// a tree holds no more nodes than the tree.
    DepthPastNodes {
        place: String,
        depth: u32,
        nodes: u32,
    },
    /// A list's lower count past its bound, as written or after a build moved
    /// the bound (docs/adr/0086, section 15.2): the type has no value.
    CountPastBound {
        place: String,
        least: u32,
        most: u32,
    },
    /// A lower count where nothing reads it (docs/adr/0086, sections 15.2,
    /// 15.7 and 15.8): in the bracket of a text or a byte string, or in the
    /// type of a place that is filled an element at a time. `place` is the
    /// part of the type that states it; `why` says where it stands.
    CountMisplaced { place: String, why: CountPlace },
    /// A map or a set whose key is no key (docs/adr/0108, D1): `place` is the
    /// map or the set, `key` the type of its key, `why` what makes it none.
    NotAKey {
        place: String,
        key: String,
        why: NotAKeyWhy,
    },
    /// `decimal` whose parameters break the grammar (docs/adr/0162, D1): a
    /// precision outside 1 to 38, a scale past the precision, a parameter that
    /// is not a whole number written in decimal digits with no sign and no
    /// leading zero (a limit name among them), or a parameter left out. `place`
    /// is the decimal as written.
    DecimalParameters { place: String },
    /// `json_object` that does not state its three bounds in their one form
    /// (docs/adr/0163, "Amendment (2026-12-25)", A1): `place` is the type as
    /// written.
    JsonObjectBounds { place: String },
    /// `json_object` whose bound of bytes, as written or after a build moved it,
    /// is below those of `{}`: the type has no value.
    JsonObjectTooSmall { place: String, bytes: u32 },
    /// Types inside one another, or a bound's expression, deeper than a type
    /// is read ([`crate::nesting::DEEPEST`]).
    TooDeep,
}

impl From<TooDeep> for TypeRefusal {
    fn from(_: TooDeep) -> Self {
        Self::TooDeep
    }
}

/// What makes a type no key of a map or a set (docs/adr/0108, D1). A key's
/// equality is exact and its every value bounded.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NotAKeyWhy {
    /// `float32` or `float64`: `NaN` is not equal to itself and `-0.0`
    /// equals `0.0`.
    Float,
    /// `optional<T>`: an absent value is no key.
    MayBeAbsent,
    /// `union:<alias>`.
    Union,
    /// A list, a map or a set: a collection is compared by no equality a key
    /// has.
    Collection,
    /// A value of a member of an inductive document (docs/adr/0164, D9): its
    /// values are bounded only through its bracket, and a key held inside a
    /// node of its own document would put one node in two places of a term.
    Inductive,
    /// A JSON object of no schema (docs/adr/0163, "Amendment (2026-12-25)", A7).
    JsonObject,
    /// A record one of whose fields is no key: the field's name, its path from
    /// the key's record where it lies in a record of a field
    /// (`peer.half`), and why its type is none.
    Field {
        field: String,
        ty: String,
        why: Box<NotAKeyWhy>,
    },
}

impl NotAKeyWhy {
    /// The reason as a refusal states it.
    pub fn sentence(&self) -> String {
        match self {
            Self::Float => {
                "a float is no key: NaN is not equal to itself and -0.0 equals 0.0".to_string()
            }
            Self::MayBeAbsent => "an optional value is no key: a key is present".to_string(),
            Self::Union => "a union is no key".to_string(),
            Self::Collection => "a list, a map or a set is no key".to_string(),
            Self::Inductive => "a value of a member of an inductive document is no key: it is a \
                                tree, and nothing asks for a tree as a key (docs/adr/0164, D9)"
                .to_string(),
            Self::JsonObject => {
                format!("a JSON object of no schema is no key ({JSON_OBJECT}, A7)")
            }
            Self::Field { field, ty, why } => format!(
                "its field `{field}` is a `{ty}`, and every field of a record key is itself a \
                 key: {}",
                why.sentence()
            ),
        }
    }
}

/// Where a lower count stands that nothing reads (docs/adr/0086, section 15).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CountPlace {
    /// In the bracket of a `string` or `bytes`, which counts bytes from above
    /// only.
    Length,
    /// In the type of a variable or an algorithm's slot, which starts empty
    /// and is filled an element at a time.
    Built,
    /// On a list a later revision of its schema adds, which a delivery that
    /// lacks it reads as the empty list.
    Added,
    /// In the bracket of a `map` or a `set`, which holds what its puts and
    /// removes leave and states no fewest entries (docs/adr/0108, D1).
    Keyed,
}

impl TypeRefusal {
    /// The rule the type breaks, as a refusal's sentence states it.
    pub fn rule(&self) -> String {
        match self {
            Self::Unknown { written } => format!(
                "`{written}` names no type: a type is a number (uint8 to uint64, int8 to \
                 int64, float32, float64, decimal(P, S)), bool, enum:<alias>, string[N], \
                 bytes[N], optional<T>, record:<alias>, union:<alias>, list<T>[N], \
                 map<K, T>[N], set<K>[N] or json_object[N, depth D, members K]"
            ),
            Self::Malformed { place, expected } => {
                format!("the type is not complete after `{place}`: {expected}")
            }
            Self::BadBound { place, written } => format!(
                "the bound `[{written}]` of `{place}` is a whole number of at least one that \
                 fits 32 bits, or `name=N` with such a number; a list's may follow its lower \
                 count, a whole number of zero or more, as `M..N`"
            ),
            Self::OpenBoundMisplaced { place, written } => format!(
                "the bound `[{written}]` of `{place}` names an open value, which bounds a \
                 statechart's own variable alone: an event's field, a codec's entry, an \
                 algorithm's slot and every other interface states a bound the build fixes, \
                 since its largest encoding is fixed at build (docs/adr/0206, D2)"
            ),
            Self::BadDivisor { place, written } => format!(
                "the bound of `{place}` divides by `{written}`: a bound expression divides by a \
                 positive whole number written in digits, never by a parameter or an \
                 expression of one, so no bound falls as a parameter grows (docs/adr/0192, D1)"
            ),
            Self::ExpressionBesideCount { place } => format!(
                "`{place}` states a lower count beside a bound written as an expression: a \
                 lower count stands beside a number, `name=N` or one bound parameter \
                 (`[J..$N]`, docs/adr/0166, D2), never an expression of them (docs/adr/0192, \
                 D1)"
            ),
            Self::BoundOnUnboundable { place } => format!(
                "`{place}` takes no bound: a bound is written after a string, a bytes, a \
                 list, a map or a set, the types whose values have a length, and a node \
                 bound after a record or a union that is a member of an inductive document \
                 imported with <sce:import kind=\"inductive\">, used outside its document \
                 (docs/adr/0164, D3)"
            ),
            Self::NestedOptional { place } => format!(
                "`{place}` is an optional value inside an optional value, and the wire spells \
                 both absences as one null"
            ),
            Self::Unbounded { place } => format!(
                "`{place}` has no bound: every string, bytes, list, map and set states the \
                 most it holds in its type (`string[N]`, `bytes[N]`, `list<T>[N]`, \
                 `map<K, T>[N]`, `set<K>[N]`), so the type has a largest value the build can \
                 size"
            ),
            Self::BothForms { place } => format!(
                "the bound of `{place}` is written in the type and by an attribute: one bound, \
                 one spelling, and the type's is the one that stays"
            ),
            Self::NothingToBound { place } => format!(
                "`{place}` has no length to bound: an attribute bound stands beside a \
                 string, a bytes, a list, a map or a set"
            ),
            Self::DepthPastNodes {
                place,
                depth,
                nodes,
            } => format!(
                "the depth bound {depth} of `{place}` is past its node bound {nodes}: a path \
                 from the root of a tree holds no more nodes than the tree, so a depth bound \
                 is at most the node bound (docs/adr/0164, D3)"
            ),
            Self::CountPastBound { place, least, most } => format!(
                "the lower count {least} of `{place}` is past its bound {most}: a list holds \
                 at least its lower count and at most its bound, so the lower count is at \
                 most the bound, or the type has no value"
            ),
            Self::CountMisplaced { place, why } => match why {
                CountPlace::Length => format!(
                    "`{place}` takes no lower count: a string's or a bytes' bracket is the most \
                     bytes it holds, and only a list states the fewest elements it holds \
                     (`list<T>[M..N]`)"
                ),
                CountPlace::Built => format!(
                    "`{place}` states a lower count, and a variable or an algorithm's slot \
                     starts empty and is filled an element at a time, so no lower count holds \
                     of it until it is full: its type states none (`list<T>[N]`)"
                ),
                CountPlace::Added => format!(
                    "`{place}` states a lower count, and a list a later revision adds reads \
                     as the empty list from a delivery that lacks it: it states none \
                     (`list<T>[N]`), or is declared optional<…> and reads absent"
                ),
                CountPlace::Keyed => format!(
                    "`{place}` states a lower count, and a map or a set holds what its puts \
                     and removes leave, so no lower count holds of it: its bracket states \
                     the most entries alone (`map<K, T>[N]`, `set<K>[N]`), as a variable's \
                     does (docs/adr/0108, D1)"
                ),
            },
            Self::NotAKey { place, key, why } => format!(
                "`{key}` is no key of `{place}`: {}; a key is a fixed-width integer, bool, \
                 enum:<alias>, string[N], bytes[N] or a record whose every field is a key, \
                 whose equality is exact and whose every value is bounded (docs/adr/0108, D1)",
                why.sentence()
            ),
            Self::DecimalParameters { place } => format!(
                "`{place}` is no decimal type: a decimal is `decimal(P, S)`, its precision P \
                 a whole number from 1 to {max} and its scale S one from 0 to P, both written, \
                 each in decimal digits with no sign and no leading zero, as in \
                 `decimal(9, 2)` (docs/adr/0162, D1)",
                max = DecimalType::MAX_PRECISION
            ),
            Self::JsonObjectBounds { place } => format!(
                "`{place}` does not state its three bounds: a JSON object of no schema is \
                 `json_object[B, depth D, members K]`, as in `json_object[16384, depth 4, \
                 members 64]`, a value of at most B bytes of canonical text, D levels and K \
                 members, each bound a whole number of at least one or `name=N` with such a \
                 number ({JSON_OBJECT_LANDING})"
            ),
            Self::JsonObjectTooSmall { place, bytes } => format!(
                "`{place}` holds texts of at most {bytes} byte(s), and the shortest JSON object, \
                 `{{}}`, takes {least}: the type has no value ({JSON_OBJECT_LANDING})",
                least = JsonObjectType::LEAST_BYTES
            ),
            Self::TooDeep => crate::nesting::too_deep(
                "the type, or the expression a bound in it is written as, nests",
            ),
        }
    }
}

/// A reader over the text of one type. `open` says whether a bound may name
/// an open value (`[@room]`, docs/adr/0206, D2): only where a statechart's own
/// variable is read.
struct Cursor<'a> {
    text: &'a str,
    pos: usize,
    open: bool,
    /// How many types it is inside of.
    depth: Depth,
}

impl<'a> Cursor<'a> {
    fn skip_ws(&mut self) {
        let rest = &self.text[self.pos..];
        self.pos += rest.len() - rest.trim_start().len();
    }

    fn peek(&self) -> Option<char> {
        self.text[self.pos..].chars().next()
    }

    /// Consume `c` after any whitespace, or say it is not there.
    fn eat(&mut self, c: char) -> bool {
        self.skip_ws();
        if self.peek() == Some(c) {
            self.pos += c.len_utf8();
            true
        } else {
            false
        }
    }

    /// The run of characters `keep` takes, from here.
    fn take_while(&mut self, keep: impl Fn(char) -> bool) -> &'a str {
        let rest = &self.text[self.pos..];
        let len = rest.find(|c: char| !keep(c)).unwrap_or(rest.len());
        self.pos += len;
        &rest[..len]
    }

    /// The text from `start` to here, trimmed: the part of the type read since.
    fn since(&self, start: usize) -> String {
        self.text[start..self.pos].trim().to_string()
    }
}

fn is_word(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

fn is_limit_name(c: char) -> bool {
    is_word(c) || c == '-' || c == '.'
}

/// An alias as `enum:` and `record:` take it: a letter or `_`, then letters,
/// digits and `_`.
fn is_alias(text: &str) -> bool {
    let mut chars = text.chars();
    chars
        .next()
        .is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
        && chars.all(is_word)
}

/// Whether `text` names a parameter of a generic document (docs/adr/0166,
/// D1): an alias's spelling, a letter or `_` and then letters, digits and `_`.
pub fn is_parameter_name(text: &str) -> bool {
    is_alias(text)
}

/// The scalar a keyword names: a fixed-width number or `bool`.
fn fixed_scalar(word: &str) -> Option<SceType> {
    SceType::from_attr(word)
        .filter(|t| !matches!(t, SceType::String | SceType::Bytes | SceType::Enum(_)))
}

impl WrittenType {
    /// Read the text of a type, every bound as written. The text is the
    /// attribute's decoded value (`list<int64>[16]`, not `list&lt;…`).
    pub fn read(text: &str) -> Result<Self, TypeRefusal> {
        Self::read_in(text, false)
    }

    /// Read the type of a statechart's own variable, where a bound may name an
    /// open value of the statechart (`bytes[@room]`, docs/adr/0206, D2), which
    /// [`Self::read`] refuses everywhere else as
    /// [`TypeRefusal::OpenBoundMisplaced`]. Each open bound reads at the
    /// greatest a bound ranges over until [`Self::bind_open_values`] gives it
    /// its open value's range.
    pub fn read_admitting_open(text: &str) -> Result<Self, TypeRefusal> {
        Self::read_in(text, true)
    }

    fn read_in(text: &str, open: bool) -> Result<Self, TypeRefusal> {
        let mut cursor = Cursor {
            text,
            pos: 0,
            open,
            depth: Depth::default(),
        };
        let ty = read_type(&mut cursor)?;
        cursor.skip_ws();
        if cursor.pos < text.len() {
            return Err(TypeRefusal::Malformed {
                place: text.trim().to_string(),
                expected: "nothing follows a complete type",
            });
        }
        Ok(ty)
    }

    /// The bound written on the outermost type that takes one, seen through
    /// every `optional<…>` around it: `Some(slot)` for a text, a byte string,
    /// a list, a map or a set, `None` for a type with no length (a number,
    /// `bool`, an enum, a record, or an optional over one of them). What a
    /// legacy attribute bounds.
    pub fn outer_bound(&self) -> Option<&Option<Bound>> {
        match self {
            Self::Text { max }
            | Self::Regexp { max }
            | Self::Bytes { max }
            | Self::List { max, .. }
            | Self::Map { max, .. }
            | Self::Set { max, .. } => Some(max),
            Self::Optional { elem } => elem.outer_bound(),
            // A node bound bounds no length: no legacy attribute is its
            // synonym (docs/adr/0164, D3).
            Self::Scalar(_)
            | Self::Record { .. }
            | Self::Union { .. }
            | Self::Decimal(_)
            | Self::Param { .. }
            | Self::JsonObject(_)
            | Self::Inductive { .. } => None,
        }
    }

    /// The outermost text, byte string, list, map or set of the type, seen
    /// through every `optional<…>`, or `None` for a type with no length: the
    /// type a legacy attribute bounds, and so which attribute a position reads
    /// for it.
    pub fn outermost_bounded(&self) -> Option<&Self> {
        match self {
            Self::Text { .. }
            | Self::Regexp { .. }
            | Self::Bytes { .. }
            | Self::List { .. }
            | Self::Map { .. }
            | Self::Set { .. } => Some(self),
            Self::Optional { elem } => elem.outermost_bounded(),
            Self::Scalar(_)
            | Self::Record { .. }
            | Self::Union { .. }
            | Self::Decimal(_)
            | Self::Param { .. }
            | Self::JsonObject(_)
            | Self::Inductive { .. } => None,
        }
    }

    /// The same type with `bound` as the bound of its outermost bounded type:
    /// the reading of a legacy attribute as the bracket it is a synonym of.
    ///
    /// Refused when the type already writes that bracket (one bound, one
    /// spelling, even when the numbers agree) and when the type has no bound to
    /// state.
    pub fn with_outer_bound(self, bound: Bound) -> Result<Self, TypeRefusal> {
        let place = self.to_string();
        self.set_outer(bound, &place)
    }

    fn set_outer(self, bound: Bound, place: &str) -> Result<Self, TypeRefusal> {
        match self {
            Self::Text { max: None } => Ok(Self::Text { max: Some(bound) }),
            Self::Regexp { max: None } => Ok(Self::Regexp { max: Some(bound) }),
            Self::Bytes { max: None } => Ok(Self::Bytes { max: Some(bound) }),
            Self::List { elem, max: None } => Ok(Self::List {
                elem,
                max: Some(bound),
            }),
            Self::Map {
                key,
                value,
                max: None,
                order,
                lookup,
            } => Ok(Self::Map {
                key,
                value,
                max: Some(bound),
                order,
                lookup,
            }),
            Self::Set {
                key,
                max: None,
                order,
                lookup,
            } => Ok(Self::Set {
                key,
                max: Some(bound),
                order,
                lookup,
            }),
            Self::Text { max: Some(_) }
            | Self::Regexp { max: Some(_) }
            | Self::Bytes { max: Some(_) }
            | Self::List { max: Some(_), .. }
            | Self::Map { max: Some(_), .. }
            | Self::Set { max: Some(_), .. } => Err(TypeRefusal::BothForms {
                place: place.to_string(),
            }),
            Self::Optional { elem } => Ok(Self::Optional {
                elem: Box::new(elem.set_outer(bound, place)?),
            }),
            Self::Scalar(_)
            | Self::Record { .. }
            | Self::Union { .. }
            | Self::Decimal(_)
            | Self::Param { .. }
            | Self::JsonObject(_)
            | Self::Inductive { .. } => Err(TypeRefusal::NothingToBound {
                place: place.to_string(),
            }),
        }
    }

    /// The type with every bound stated, or the refusal of the outermost text,
    /// byte string or list that states none, or of the outermost list whose
    /// lower count is past its bound, which a build that moved the bound below
    /// the lower count leaves (docs/adr/0086, section 15.2).
    pub fn bounded(self) -> Result<ValueType, TypeRefusal> {
        let place = self.to_string();
        let required = |max: Option<Bound>| {
            max.ok_or_else(|| TypeRefusal::Unbounded {
                place: place.clone(),
            })
        };
        Ok(match self {
            Self::Scalar(t) => ValueType::Scalar(t),
            Self::Decimal(decimal) => ValueType::Decimal(decimal),
            Self::Text { max } => ValueType::Text {
                max: required(max)?,
            },
            Self::Regexp { max } => ValueType::Regexp {
                max: required(max)?,
            },
            Self::Bytes { max } => ValueType::Bytes {
                max: required(max)?,
            },
            Self::Record { alias } => ValueType::Record { alias },
            Self::Union { alias } => ValueType::Union { alias },
            Self::Param { name } => ValueType::Param { name },
            // docs/adr/0164, D3: the depth bound is at most the node bound, as
            // written and after a build moved either.
            Self::Inductive {
                sort,
                alias,
                nodes,
                depth,
            } => {
                if let Some(depth) = depth.as_ref().filter(|depth| depth.max > nodes.max) {
                    return Err(TypeRefusal::DepthPastNodes {
                        place: place.clone(),
                        depth: depth.max,
                        nodes: nodes.max,
                    });
                }
                ValueType::Inductive {
                    sort,
                    alias,
                    nodes,
                    depth,
                }
            }
            // docs/adr/0163, "Amendment (2026-12-25)", A1: judged again after a
            // build moved a bound.
            Self::JsonObject(object) => match object.refusal() {
                Some(refusal) => return Err(refusal),
                None => ValueType::JsonObject(object),
            },
            Self::Optional { elem } => ValueType::Optional {
                elem: Box::new(elem.bounded()?),
            },
            Self::List { elem, max } => {
                let max = required(max)?;
                if max.min > max.max {
                    return Err(TypeRefusal::CountPastBound {
                        place: place.clone(),
                        least: max.min,
                        most: max.max,
                    });
                }
                ValueType::List {
                    elem: Box::new(elem.bounded()?),
                    max,
                }
            }
            // A map's and a set's bracket states no lower count: the reader
            // refuses one (docs/adr/0108, D1).
            Self::Map {
                key,
                value,
                max,
                order,
                lookup,
            } => {
                let max = required(max)?;
                ValueType::Map {
                    key: Box::new(key.bounded()?),
                    value: Box::new(value.bounded()?),
                    max,
                    order,
                    lookup,
                }
            }
            Self::Set {
                key,
                max,
                order,
                lookup,
            } => {
                let max = required(max)?;
                ValueType::Set {
                    key: Box::new(key.bounded()?),
                    max,
                    order,
                    lookup,
                }
            }
        })
    }

    /// The refusal of the outermost list of the type, at any depth, that states
    /// a lower count, or `None`: the check of a place that is filled an element
    /// at a time, a variable or an algorithm's slot, whose own type states none
    /// (docs/adr/0086, section 15.7).
    pub fn lower_count_inside(&self) -> Option<TypeRefusal> {
        let mut found = None;
        self.walk(&mut |ty| {
            if let Self::List {
                max: Some(bound), ..
            } = ty
            {
                if bound.min > 0 && found.is_none() {
                    found = Some(TypeRefusal::CountMisplaced {
                        place: ty.to_string(),
                        why: CountPlace::Built,
                    });
                }
            }
        });
        found
    }

    /// The refusal [`Self::bounded`] would give for a bound left out below the
    /// outermost bounded type, or `None`: the check of a position whose
    /// outermost bound is its argument's (an algorithm's parameter), and so is
    /// not written, while every bound inside it is.
    pub fn unbounded_inside(&self) -> Option<TypeRefusal> {
        match self {
            Self::Scalar(_)
            | Self::Text { .. }
            | Self::Regexp { .. }
            | Self::Bytes { .. }
            | Self::Record { .. }
            | Self::Union { .. }
            | Self::Decimal(_)
            | Self::Param { .. }
            | Self::JsonObject(_)
            | Self::Inductive { .. } => None,
            Self::Optional { elem } => elem.unbounded_inside(),
            Self::List { elem, .. } => (**elem).clone().bounded().err(),
            Self::Map { key, value, .. } => (**key)
                .clone()
                .bounded()
                .err()
                .or_else(|| (**value).clone().bounded().err()),
            Self::Set { key, .. } => (**key).clone().bounded().err(),
        }
    }

    /// The same type with every open bound (`[@room]`, docs/adr/0206, D2)
    /// given the least and the build maximum `bind` answers for its open
    /// value, `(least, max)`: what the statechart's judge and every lane read.
    /// `Err` is the name of the first open value, outermost first, `bind`
    /// knows none of.
    pub fn bind_open_values(
        self,
        bind: &dyn Fn(&str) -> Option<(u32, u32)>,
    ) -> Result<Self, String> {
        let bound = |max: Option<Bound>| max.map(|b| bind_open(b, bind)).transpose();
        Ok(match self {
            Self::Scalar(t) => Self::Scalar(t),
            Self::Decimal(decimal) => Self::Decimal(decimal),
            Self::Record { alias } => Self::Record { alias },
            Self::Union { alias } => Self::Union { alias },
            Self::Param { name } => Self::Param { name },
            // A member's bounds are read where no open bound stands.
            Self::Inductive {
                sort,
                alias,
                nodes,
                depth,
            } => Self::Inductive {
                sort,
                alias,
                nodes,
                depth,
            },
            // Nor are those of a JSON object of no schema.
            Self::JsonObject(object) => Self::JsonObject(object),
            Self::Text { max } => Self::Text { max: bound(max)? },
            Self::Regexp { max } => Self::Regexp { max: bound(max)? },
            Self::Bytes { max } => Self::Bytes { max: bound(max)? },
            Self::Optional { elem } => Self::Optional {
                elem: Box::new(elem.bind_open_values(bind)?),
            },
            Self::List { elem, max } => {
                let max = bound(max)?;
                Self::List {
                    elem: Box::new(elem.bind_open_values(bind)?),
                    max,
                }
            }
            Self::Map {
                key,
                value,
                max,
                order,
                lookup,
            } => {
                let max = bound(max)?;
                Self::Map {
                    key: Box::new(key.bind_open_values(bind)?),
                    value: Box::new(value.bind_open_values(bind)?),
                    max,
                    order,
                    lookup,
                }
            }
            Self::Set {
                key,
                max,
                order,
                lookup,
            } => {
                let max = bound(max)?;
                Self::Set {
                    key: Box::new(key.bind_open_values(bind)?),
                    max,
                    order,
                    lookup,
                }
            }
        })
    }

    /// The same type with the number of every named bound replaced by the one
    /// `resolve` gives its name: what a build that moves a limit holds
    /// (`crate::limits::resolve`). A bound no name carries is kept.
    pub fn resolve_limits(self, resolve: &mut dyn FnMut(&str, u32) -> u32) -> Self {
        // A name moves the upper bound alone; a list's lower count is a
        // literal of the type (docs/adr/0086, section 15.2).
        let mut bound = |max: Option<Bound>| {
            max.map(|b| {
                let max = match b.limit.as_deref() {
                    Some(name) => resolve(name, b.max),
                    None => b.max,
                };
                Bound { max, ..b }
            })
        };
        match self {
            Self::Scalar(t) => Self::Scalar(t),
            Self::Decimal(decimal) => Self::Decimal(decimal),
            Self::Record { alias } => Self::Record { alias },
            Self::Union { alias } => Self::Union { alias },
            Self::Param { name } => Self::Param { name },
            // docs/adr/0164, D3: a node bound and a depth bound are each moved
            // by their name, as every bound is.
            Self::Inductive {
                sort,
                alias,
                nodes,
                depth,
            } => Self::Inductive {
                sort,
                alias,
                nodes: Box::new(bound(Some(*nodes)).expect("a stated bound stays stated")),
                depth: bound(depth.map(|depth| *depth)).map(Box::new),
            },
            // docs/adr/0163, "Amendment (2026-12-25)", A1: so is each bound of
            // a JSON object of no schema.
            Self::JsonObject(object) => Self::JsonObject(Box::new(
                object.each_bound(|b| bound(Some(b)).expect("a stated bound stays stated")),
            )),
            Self::Text { max } => Self::Text { max: bound(max) },
            Self::Regexp { max } => Self::Regexp { max: bound(max) },
            Self::Bytes { max } => Self::Bytes { max: bound(max) },
            Self::Optional { elem } => Self::Optional {
                elem: Box::new(elem.resolve_limits(resolve)),
            },
            Self::List { elem, max } => {
                let max = bound(max);
                Self::List {
                    elem: Box::new(elem.resolve_limits(resolve)),
                    max,
                }
            }
            Self::Map {
                key,
                value,
                max,
                order,
                lookup,
            } => {
                let max = bound(max);
                Self::Map {
                    key: Box::new(key.resolve_limits(resolve)),
                    value: Box::new(value.resolve_limits(resolve)),
                    max,
                    order,
                    lookup,
                }
            }
            Self::Set {
                key,
                max,
                order,
                lookup,
            } => {
                let max = bound(max);
                Self::Set {
                    key: Box::new(key.resolve_limits(resolve)),
                    max,
                    order,
                    lookup,
                }
            }
        }
    }
}

/// `bound` with the least and the build maximum `bind` answers for the open
/// value it names (docs/adr/0206, D2), or the open value's name where `bind`
/// knows none. A bound that names no open value is kept.
fn bind_open(bound: Bound, bind: &dyn Fn(&str) -> Option<(u32, u32)>) -> Result<Bound, String> {
    let name = match &bound.open {
        Some(open) => open.name.clone(),
        None => return Ok(bound),
    };
    let (least, max) = bind(&name).ok_or_else(|| name.clone())?;
    Ok(Bound {
        max,
        open: Some(OpenBound { name, least }),
        ..bound
    })
}

/// The scalar a leaf of a value type is read as, with the bound of a text or a
/// byte string, or `None` for a type that is not one leaf.
fn value_leaf(ty: &ValueType) -> Option<(SceType, Option<&Bound>)> {
    match ty {
        ValueType::Scalar(t) => Some((t.clone(), None)),
        ValueType::Text { max } => Some((SceType::String, Some(max))),
        ValueType::Bytes { max } => Some((SceType::Bytes, Some(max))),
        // docs/adr/0149, D3: a regular expression is a text that a check made,
        // and the scalar `string` carries no check: it is read by the
        // composed reader of its type, which checks it ([`Composition`]).
        ValueType::Regexp { .. }
        | ValueType::Optional { .. }
        | ValueType::Record { .. }
        | ValueType::Union { .. }
        | ValueType::Param { .. }
        | ValueType::List { .. }
        | ValueType::Map { .. }
        | ValueType::Set { .. }
        | ValueType::Decimal(_)
        | ValueType::JsonObject(_)
        | ValueType::Inductive { .. } => None,
    }
}

impl ValueType {
    /// The type seen as one entry: a scalar, a text or a byte string, or an
    /// optional one, with the bound of its text or byte string. The leaf view
    /// a lowering that holds no list, record or nested optional reads an event
    /// schema's field through; any other type is a composition, named so that
    /// such a lowering refuses it by name (docs/adr/0086, section 7.3).
    pub fn entry(&self) -> Result<(EntryType, Option<&Bound>), Composition> {
        if let Some((t, max)) = value_leaf(self) {
            return Ok((EntryType::Scalar(t), max));
        }
        match self {
            Self::Optional { elem } => value_leaf(elem)
                .map(|(t, max)| (EntryType::Optional { elem: t }, max))
                .ok_or_else(|| Composition::of(&**elem)),
            Self::Scalar(_)
            | Self::Text { .. }
            | Self::Regexp { .. }
            | Self::Bytes { .. }
            | Self::Record { .. }
            | Self::Union { .. }
            | Self::List { .. }
            | Self::Map { .. }
            | Self::Set { .. }
            | Self::Decimal(_)
            | Self::Param { .. }
            | Self::JsonObject(_)
            | Self::Inductive { .. } => Err(Composition::of(self)),
        }
    }

    /// Whether a value of the type may be absent anywhere inside it: the type
    /// is `optional<…>` or holds one at some depth. What a unit that declares
    /// the backend's optional type asks.
    pub fn holds_optional(&self) -> bool {
        let mut found = false;
        self.walk(&mut |ty| found |= matches!(ty, Self::Optional { .. }));
        found
    }

    /// Whether a value of the type holds a text: the type is `string[B]`, or holds
    /// one in an `optional<…>`, a `list<…>`, a `map<…>` or a `set<…>`. A record,
    /// a union or a member is named, never written out, and its fields are read in
    /// its own document.
    pub fn holds_text(&self) -> bool {
        let mut found = false;
        self.walk(&mut |ty| found |= matches!(ty, Self::Text { .. } | Self::Regexp { .. }));
        found
    }

    /// The enum a value of the type holds at its one leaf, seen through every
    /// `optional<…>` and `list<…>` around it; `None` for a type whose leaf is
    /// no enum, or that names a record (whose enums are its own schema's). A
    /// type has one leaf: a record is named, never written out. A map and a
    /// set have a leaf in their key and another in their value, and answer
    /// `None`: an event schema's field, the one place this is read, holds
    /// neither (docs/adr/0108, D7), and [`TypeOf::enum_aliases`] names every
    /// enum of either.
    pub fn enum_leaf(&self) -> Option<&crate::forge::model::EnumRef> {
        match self {
            Self::Scalar(SceType::Enum(reference)) => Some(reference),
            Self::Optional { elem } | Self::List { elem, .. } => elem.enum_leaf(),
            Self::Scalar(_)
            | Self::Text { .. }
            | Self::Regexp { .. }
            | Self::Bytes { .. }
            | Self::Record { .. }
            | Self::Union { .. }
            | Self::Map { .. }
            | Self::Set { .. }
            | Self::Decimal(_)
            | Self::Param { .. }
            | Self::JsonObject(_)
            | Self::Inductive { .. } => None,
        }
    }

    /// [`Self::enum_leaf`], to be renamed in place.
    pub fn enum_leaf_mut(&mut self) -> Option<&mut crate::forge::model::EnumRef> {
        match self {
            Self::Scalar(SceType::Enum(reference)) => Some(reference),
            Self::Optional { elem } | Self::List { elem, .. } => elem.enum_leaf_mut(),
            Self::Scalar(_)
            | Self::Text { .. }
            | Self::Regexp { .. }
            | Self::Bytes { .. }
            | Self::Record { .. }
            | Self::Union { .. }
            | Self::Map { .. }
            | Self::Set { .. }
            | Self::Decimal(_)
            | Self::Param { .. }
            | Self::JsonObject(_)
            | Self::Inductive { .. } => None,
        }
    }

    /// The bound of the outermost text, byte string, list, map or set of the
    /// type, seen through every `optional<…>`, and that part of the type;
    /// `None` for a type with no length (a number, `bool`, an enum, a record,
    /// or an optional over one): what a unit names its field's outer bound by.
    pub fn outermost_bound(&self) -> Option<(&Bound, &Self)> {
        match self {
            Self::Text { max }
            | Self::Regexp { max }
            | Self::Bytes { max }
            | Self::List { max, .. }
            | Self::Map { max, .. }
            | Self::Set { max, .. } => Some((max, self)),
            Self::Optional { elem } => elem.outermost_bound(),
            Self::Scalar(_)
            | Self::Record { .. }
            | Self::Union { .. }
            | Self::Decimal(_)
            | Self::Param { .. }
            | Self::JsonObject(_)
            | Self::Inductive { .. } => None,
        }
    }

    /// The same type, as a type that may leave a bound out: what a printer of
    /// the written form reads.
    pub fn written(&self) -> WrittenType {
        match self {
            Self::Scalar(t) => WrittenType::Scalar(t.clone()),
            Self::Decimal(decimal) => WrittenType::Decimal(*decimal),
            Self::Text { max } => WrittenType::Text {
                max: Some(max.clone()),
            },
            Self::Regexp { max } => WrittenType::Regexp {
                max: Some(max.clone()),
            },
            Self::Bytes { max } => WrittenType::Bytes {
                max: Some(max.clone()),
            },
            Self::Optional { elem } => WrittenType::Optional {
                elem: Box::new(elem.written()),
            },
            Self::Record { alias } => WrittenType::Record {
                alias: alias.clone(),
            },
            Self::Union { alias } => WrittenType::Union {
                alias: alias.clone(),
            },
            Self::List { elem, max } => WrittenType::List {
                elem: Box::new(elem.written()),
                max: Some(max.clone()),
            },
            Self::Map {
                key,
                value,
                max,
                order,
                lookup,
            } => WrittenType::Map {
                key: Box::new(key.written()),
                value: Box::new(value.written()),
                max: Some(max.clone()),
                order: order.clone(),
                lookup: *lookup,
            },
            Self::Set {
                key,
                max,
                order,
                lookup,
            } => WrittenType::Set {
                key: Box::new(key.written()),
                max: Some(max.clone()),
                order: order.clone(),
                lookup: *lookup,
            },
            Self::Param { name } => WrittenType::Param { name: name.clone() },
            Self::Inductive {
                sort,
                alias,
                nodes,
                depth,
            } => WrittenType::Inductive {
                sort: *sort,
                alias: alias.clone(),
                nodes: nodes.clone(),
                depth: depth.clone(),
            },
            Self::JsonObject(object) => WrittenType::JsonObject(object.clone()),
        }
    }
}

/// What a map or a set writes after its key, and after its value for a map,
/// from the cursor on: `, order:<alias>` (docs/adr/0207, D1), `, lookup:sorted`
/// (docs/adr/0263, D1), both in that order, or neither, the put order and the
/// hashed lookup. Which document an alias names, and whether it is a
/// comparison of the key, is judged where the type's imports are read.
fn read_map_modes(
    cursor: &mut Cursor<'_>,
    start: usize,
) -> Result<(MapOrder, MapLookup), TypeRefusal> {
    const EXPECTED: &str = "after a map's value, or a set's key, a `,` is followed by the order \
                            its keys are walked in, `order:<alias>`, naming the comparison the \
                            document imports under that alias (docs/adr/0207, D1), or by \
                            `lookup:sorted` (docs/adr/0263, D1), the order before the lookup";
    let mut order = MapOrder::Put;
    let mut lookup = MapLookup::Hashed;
    while cursor.eat(',') {
        cursor.skip_ws();
        let word = cursor.take_while(is_word);
        if cursor.peek() != Some(':') {
            return Err(TypeRefusal::Malformed {
                place: cursor.since(start),
                expected: EXPECTED,
            });
        }
        cursor.pos += 1;
        let written = cursor.take_while(is_word);
        if word == MapOrder::WORD
            && order == MapOrder::Put
            && lookup == MapLookup::Hashed
            && is_alias(written)
        {
            order = MapOrder::By(written.to_string());
        } else if word == MapLookup::WORD
            && lookup == MapLookup::Hashed
            && written == MapLookup::SORTED
        {
            lookup = MapLookup::Sorted;
        } else {
            return Err(TypeRefusal::Malformed {
                place: cursor.since(start),
                expected: EXPECTED,
            });
        }
    }
    Ok((order, lookup))
}

/// One type, from the cursor on: the cursor is a type deeper within it.
fn read_type(cursor: &mut Cursor<'_>) -> Result<WrittenType, TypeRefusal> {
    cursor.depth.enter()?;
    let ty = one_type(cursor)?;
    cursor.depth.leave();
    Ok(ty)
}

fn one_type(cursor: &mut Cursor<'_>) -> Result<WrittenType, TypeRefusal> {
    cursor.skip_ws();
    let start = cursor.pos;
    // docs/adr/0166, D1: `$E`, a type parameter of the document, named as an
    // alias is; which parameters the document declares is its reader's.
    if cursor.peek() == Some('$') {
        cursor.pos += 1;
        let name = cursor.take_while(is_word);
        if !is_alias(name) {
            return Err(TypeRefusal::Unknown {
                written: cursor.since(start),
            });
        }
        let ty = WrittenType::Param {
            name: name.to_string(),
        };
        cursor.skip_ws();
        if cursor.peek() == Some('[') {
            let place = cursor.since(start);
            return Err(TypeRefusal::BoundOnUnboundable { place });
        }
        return Ok(ty);
    }
    let word = cursor.take_while(is_word);
    let ty = match word {
        "optional" => {
            let elem = read_element(cursor, start, "optional")?;
            if matches!(elem, WrittenType::Optional { .. }) {
                return Err(TypeRefusal::NestedOptional {
                    place: cursor.since(start),
                });
            }
            WrittenType::Optional {
                elem: Box::new(elem),
            }
        }
        "list" => {
            let elem = read_element(cursor, start, "list")?;
            let max = read_bracket(cursor, start, Counted::Elements)?;
            return Ok(WrittenType::List {
                elem: Box::new(elem),
                max,
            });
        }
        // docs/adr/0108, D1: the key first, then for a map its value, then the
        // bound, which states no lower count. The key is judged once the type
        // is read, so the refusal names the whole map or set.
        "map" | "set" => {
            if !cursor.eat('<') {
                return Err(TypeRefusal::Malformed {
                    place: cursor.since(start),
                    expected: if word == "map" {
                        "`map` takes its key and its value in angle brackets, as in \
                         `map<uint32, int64>[16]`"
                    } else {
                        "`set` takes its key in angle brackets, as in `set<uint32>[16]`"
                    },
                });
            }
            let key = read_type(cursor)?;
            let value = if word == "map" {
                if !cursor.eat(',') {
                    return Err(TypeRefusal::Malformed {
                        place: cursor.since(start),
                        expected: "a `,` separates a map's key from its value",
                    });
                }
                Some(read_type(cursor)?)
            } else {
                None
            };
            let (order, lookup) = read_map_modes(cursor, start)?;
            if !cursor.eat('>') {
                return Err(TypeRefusal::Malformed {
                    place: cursor.since(start),
                    expected: "a `>` closes the element",
                });
            }
            let max = read_bracket(cursor, start, Counted::Entries)?;
            let refused = not_a_key_by_constructor(&key);
            let key_text = key.to_string();
            let ty = match value {
                Some(value) => WrittenType::Map {
                    key: Box::new(key),
                    value: Box::new(value),
                    max,
                    order,
                    lookup,
                },
                None => WrittenType::Set {
                    key: Box::new(key),
                    max,
                    order,
                    lookup,
                },
            };
            return match refused {
                Some(why) => Err(TypeRefusal::NotAKey {
                    place: ty.to_string(),
                    key: key_text,
                    why,
                }),
                None => Ok(ty),
            };
        }
        "string" => {
            let max = read_bracket(cursor, start, Counted::Bytes)?;
            return Ok(WrittenType::Text { max });
        }
        // docs/adr/0149, D3: a text bounded in bytes, as `string[N]` is.
        "regexp" => {
            let max = read_bracket(cursor, start, Counted::Bytes)?;
            return Ok(WrittenType::Regexp { max });
        }
        "bytes" => {
            let max = read_bracket(cursor, start, Counted::Bytes)?;
            return Ok(WrittenType::Bytes { max });
        }
        // docs/adr/0162, D1: both parameters, in parentheses.
        "decimal" => WrittenType::Decimal(read_decimal_parameters(cursor, start)?),
        // docs/adr/0163, "Amendment (2026-12-25)", A1: its three bounds.
        JsonObjectType::WORD => {
            let object = json_object::read(cursor, start)?;
            return Ok(WrittenType::JsonObject(Box::new(object)));
        }
        "enum" | "record" | "union" => {
            if cursor.peek() != Some(':') {
                return Err(TypeRefusal::Malformed {
                    place: cursor.since(start),
                    expected: "an alias follows `:`, as in `enum:Level`, `record:Item` or \
                               `union:Shape`",
                });
            }
            cursor.pos += 1;
            let alias = cursor.take_while(is_word);
            if !is_alias(alias) {
                return Err(TypeRefusal::Unknown {
                    written: cursor.since(start),
                });
            }
            let sort = match word {
                "enum" => {
                    return no_bound_follows(
                        cursor,
                        start,
                        WrittenType::Scalar(SceType::Enum(crate::forge::model::EnumRef {
                            alias: alias.to_string(),
                        })),
                    )
                }
                "record" => MemberSort::Record,
                _ => MemberSort::Union,
            };
            // docs/adr/0164, D3: a bracket after a record or a union is the
            // node bound of a use of a member of an inductive document.
            cursor.skip_ws();
            if cursor.peek() == Some('[') {
                let (nodes, depth) = read_member_bracket(cursor, start)?;
                return Ok(WrittenType::Inductive {
                    sort,
                    alias: alias.to_string(),
                    nodes: Box::new(nodes),
                    depth: depth.map(Box::new),
                });
            }
            match sort {
                MemberSort::Record => WrittenType::Record {
                    alias: alias.to_string(),
                },
                MemberSort::Union => WrittenType::Union {
                    alias: alias.to_string(),
                },
            }
        }
        other => match fixed_scalar(other) {
            Some(t) => WrittenType::Scalar(t),
            None => {
                let rest = &cursor.text[start..];
                let written = rest
                    .split(|c: char| matches!(c, '<' | '>' | '[' | ']' | ',') || c.is_whitespace())
                    .next()
                    .unwrap_or(rest);
                return Err(TypeRefusal::Unknown {
                    written: written.to_string(),
                });
            }
        },
    };
    no_bound_follows(cursor, start, ty)
}

/// `ty`, read from `start`, when no bracket follows it: a type of no length
/// takes no bound.
fn no_bound_follows(
    cursor: &mut Cursor<'_>,
    start: usize,
    ty: WrittenType,
) -> Result<WrittenType, TypeRefusal> {
    cursor.skip_ws();
    if cursor.peek() == Some('[') {
        let place = cursor.since(start);
        return Err(TypeRefusal::BoundOnUnboundable { place });
    }
    Ok(ty)
}

/// The `(P, S)` after `decimal` (docs/adr/0162, D1), or the refusal of the
/// decimal as written, to its closing parenthesis where it has one: a
/// parameter left out or out of its range, and one that is no whole number
/// written in decimal digits with no sign and no leading zero, are one breach
/// of the grammar.
fn read_decimal_parameters(
    cursor: &mut Cursor<'_>,
    start: usize,
) -> Result<DecimalType, TypeRefusal> {
    let text = cursor.text;
    let refused = || {
        let rest = &text[start..];
        let written = match rest.find(')') {
            Some(end) => &rest[..=end],
            None => rest,
        };
        TypeRefusal::DecimalParameters {
            place: written.trim().to_string(),
        }
    };
    if !cursor.eat('(') {
        return Err(refused());
    }
    let precision = read_decimal_parameter(cursor);
    if !cursor.eat(',') {
        return Err(refused());
    }
    let scale = read_decimal_parameter(cursor);
    if !cursor.eat(')') {
        return Err(refused());
    }
    precision
        .zip(scale)
        .and_then(|(precision, scale)| DecimalType::new(precision, scale))
        .ok_or_else(refused)
}

/// One parameter of a decimal, read to the next `,` or `)`: its value where it
/// is a whole number written in decimal digits with no sign and no leading
/// zero, as a bound is (docs/adr/0086, section 1.3), or `None`.
fn read_decimal_parameter(cursor: &mut Cursor<'_>) -> Option<u8> {
    cursor.skip_ws();
    let written = cursor
        .take_while(|c| !matches!(c, ',' | ')' | '<' | '>' | '[' | ']'))
        .trim();
    let canonical = !written.is_empty()
        && written.bytes().all(|b| b.is_ascii_digit())
        && (written == "0" || !written.starts_with('0'));
    if canonical {
        written.parse().ok()
    } else {
        None
    }
}

/// One bound of a bracket that states several, written as every bound is, `N` or
/// `name=N` with `N` a whole number of at least one that fits 32 bits, or
/// `None`.
fn inner_bound(text: &str) -> Option<Bound> {
    let positive = |value: &str| -> Option<u32> {
        let value = value.trim();
        if value.is_empty() || !value.chars().all(|c| c.is_ascii_digit()) {
            return None;
        }
        value.parse::<u32>().ok().filter(|n| *n > 0)
    };
    let text = text.trim();
    match text.split_once('=') {
        Some((name, value)) => {
            let name = name.trim();
            let starts_well = name
                .chars()
                .next()
                .is_some_and(|c| c.is_ascii_alphabetic() || c == '_');
            if !starts_well || !name.chars().all(is_limit_name) {
                return None;
            }
            Some(Bound::named(name, positive(value)?))
        }
        None => positive(text).map(Bound::of),
    }
}

/// The bracket after a use of a member of an inductive document
/// (docs/adr/0164, D3): its node bound, written as every bound is (`N` or
/// `name=N`), and after a comma, where it states one, `depth` and its depth
/// bound, written the same way: `[512]`, `[config_nodes=512, depth 16]`. A
/// lower count is no part of either, and a depth bound past the node bound
/// leaves no tree whose every path is within it.
fn read_member_bracket(
    cursor: &mut Cursor<'_>,
    start: usize,
) -> Result<(Bound, Option<Bound>), TypeRefusal> {
    let before = cursor.pos;
    let place = cursor.text[start..before].trim().to_string();
    // The cursor stands on the `[`.
    let open = cursor.pos + 1;
    let Some(close) = cursor.text[open..].find(']') else {
        return Err(TypeRefusal::Malformed {
            place: cursor.since(start),
            expected: "a `]` closes the node bound",
        });
    };
    let inside = &cursor.text[open..open + close];
    cursor.pos = open + close + 1;
    let refused = |written: &str| TypeRefusal::BadBound {
        place: place.clone(),
        written: written.trim().to_string(),
    };
    let one_bound = |text: &str| inner_bound(text).ok_or_else(|| refused(text));
    let (nodes_text, depth_text) = match inside.split_once(',') {
        Some((nodes, depth)) => (nodes, Some(depth)),
        None => (inside, None),
    };
    let nodes = one_bound(nodes_text)?;
    let depth = match depth_text {
        None => None,
        Some(text) => {
            let Some(bound) = text.trim_start().strip_prefix("depth") else {
                return Err(TypeRefusal::Malformed {
                    place: cursor.since(start),
                    expected: "the second part of a member's bracket is its depth bound, as \
                               in `record:Node[512, depth 16]`",
                });
            };
            if !bound.starts_with(char::is_whitespace) {
                return Err(TypeRefusal::Malformed {
                    place: cursor.since(start),
                    expected: "a space follows `depth`, as in `record:Node[512, depth 16]`",
                });
            }
            Some(one_bound(bound)?)
        }
    };
    if let Some(depth) = depth.as_ref().filter(|depth| depth.max > nodes.max) {
        return Err(TypeRefusal::DepthPastNodes {
            place: cursor.since(start),
            depth: depth.max,
            nodes: nodes.max,
        });
    }
    Ok((nodes, depth))
}

/// The `<T>` after `optional` or `list`.
fn read_element(
    cursor: &mut Cursor<'_>,
    start: usize,
    constructor: &str,
) -> Result<WrittenType, TypeRefusal> {
    if !cursor.eat('<') {
        return Err(TypeRefusal::Malformed {
            place: cursor.since(start),
            expected: if constructor == "list" {
                "`list` takes its element in angle brackets, as in `list<int64>[16]`"
            } else {
                "`optional` takes its element in angle brackets, as in `optional<int64>`"
            },
        });
    }
    let elem = read_type(cursor)?;
    if !cursor.eat('>') {
        return Err(TypeRefusal::Malformed {
            place: cursor.since(start),
            expected: "a `>` closes the element",
        });
    }
    Ok(elem)
}

/// What the bracket of a type counts: a list's elements, which it bounds from
/// below and above, a text's or a byte string's bytes, which it bounds from
/// above only (docs/adr/0086, section 15.2), or a map's or a set's entries,
/// which it bounds from above only (docs/adr/0108, D1).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Counted {
    Elements,
    Bytes,
    Entries,
}

/// The bracket after a type that takes one, or `None` when none is written.
///
/// A list's bracket may write its lower count before `..` (`[3..8]`,
/// `[3..name=8]`): a whole number of zero or more, at most the bound written.
/// A text before `..` that is no such number is read as the bracket always
/// was, so a limit name that holds `..` keeps its reading and a negative count
/// is refused as a malformed bound.
fn read_bracket(
    cursor: &mut Cursor<'_>,
    start: usize,
    counted: Counted,
) -> Result<Option<Bound>, TypeRefusal> {
    let before = cursor.pos;
    if !cursor.eat('[') {
        cursor.pos = before;
        return Ok(None);
    }
    let open = cursor.pos;
    let Some(close) = cursor.text[open..].find(']') else {
        return Err(TypeRefusal::Malformed {
            place: cursor.since(start),
            expected: "a `]` closes the bound",
        });
    };
    let inside = &cursor.text[open..open + close];
    cursor.pos = open + close + 1;
    let place = cursor.text[start..before].trim().to_string();
    let refused = || TypeRefusal::BadBound {
        place: place.clone(),
        written: inside.to_string(),
    };
    let digits = |text: &str| {
        let text = text.trim();
        !text.is_empty() && text.chars().all(|c| c.is_ascii_digit())
    };
    let whole = |text: &str| {
        if digits(text) {
            text.trim().parse::<u32>().ok()
        } else {
            None
        }
    };
    let number = |text: &str| whole(text).filter(|n| *n > 0);
    // The lower count, where the text before `..` is written in digits; one
    // past 32 bits is a malformed bound.
    let (least, upper) = match inside.split_once("..") {
        Some((lower, upper)) if digits(lower) => (Some(whole(lower).ok_or_else(refused)?), upper),
        _ => (None, inside),
    };
    // docs/adr/0166, D2, and docs/adr/0192, D1: a bound written as the bound
    // parameters of the document, one alone (`[$N]`, `[J..$N]`) or an
    // expression of them, read into its normal form. A lower count stands
    // beside a number, a limit or one parameter alone.
    let expression = upper.contains(['$', '+', '*', '/', '(', ')']);
    // docs/adr/0206, D2: a bound written as the open value it is, `[@room]`,
    // read only where a statechart's own variable is read; anywhere else it
    // names a value no interface's largest encoding can be fixed at.
    let open = upper.trim().strip_prefix('@');
    let bound = match (open, upper.split_once('=')) {
        (Some(name), _) => {
            if !cursor.open {
                return Err(TypeRefusal::OpenBoundMisplaced {
                    place: place.clone(),
                    written: inside.to_string(),
                });
            }
            if !is_parameter_name(name) {
                return Err(refused());
            }
            Bound::open_value(name)
        }
        (None, _) if expression => {
            let expr = BoundExpr::read(upper).map_err(|why| match why {
                ExprRefusal::Malformed => refused(),
                ExprRefusal::TooDeep => TypeRefusal::TooDeep,
                ExprRefusal::Divisor { written } => TypeRefusal::BadDivisor {
                    place: place.clone(),
                    written,
                },
            })?;
            if least.is_some() && expr.lone_parameter().is_none() {
                return Err(TypeRefusal::ExpressionBesideCount {
                    place: cursor.since(start),
                });
            }
            Bound::expression(expr)
        }
        (None, Some((name, value))) => {
            let name = name.trim();
            let starts_well = name
                .chars()
                .next()
                .is_some_and(|c| c.is_ascii_alphabetic() || c == '_');
            if !starts_well || !name.chars().all(is_limit_name) {
                return Err(refused());
            }
            let max = number(value).ok_or_else(refused)?;
            Bound::named(name, max)
        }
        (None, None) => Bound::of(number(upper).ok_or_else(refused)?),
    };
    let Some(least) = least else {
        return Ok(Some(bound));
    };
    match counted {
        Counted::Bytes => {
            return Err(TypeRefusal::CountMisplaced {
                place: cursor.since(start),
                why: CountPlace::Length,
            })
        }
        Counted::Entries => {
            return Err(TypeRefusal::CountMisplaced {
                place: cursor.since(start),
                why: CountPlace::Keyed,
            })
        }
        Counted::Elements => {}
    }
    if least > bound.max {
        return Err(TypeRefusal::CountPastBound {
            place: cursor.since(start),
            least,
            most: bound.max,
        });
    }
    Ok(Some(bound.at_least(least)))
}

/// `written`, the text of a type as a document spells it (`list&lt;uint8&gt;[1..3]`
/// in XML), with every lower count removed from its brackets
/// (`list&lt;uint8&gt;[3]`): the one type that keeps everything else the
/// declaration says, which a refusal of a lower count nothing reads offers as
/// its replacement (docs/adr/0086, section 15.13). A bracket whose text before
/// `..` is not written in digits is kept as it is, as the reader keeps it.
pub fn without_lower_counts(written: &str) -> String {
    let mut out = String::with_capacity(written.len());
    let mut rest = written;
    while let Some(open) = rest.find('[') {
        out.push_str(&rest[..=open]);
        let after = &rest[open + 1..];
        let Some(close) = after.find(']') else {
            out.push_str(after);
            return out;
        };
        let inside = &after[..close];
        match inside.split_once("..") {
            Some((lower, upper))
                if !lower.trim().is_empty() && lower.trim().chars().all(|c| c.is_ascii_digit()) =>
            {
                out.push_str(upper.trim_start());
            }
            _ => out.push_str(inside),
        }
        out.push(']');
        rest = &after[close + 1..];
    }
    out.push_str(rest);
    out
}

// ── The narrowing onto the shapes a position lowers ─────────────────────────

/// A type a position's lowering does not hold yet: the part of the type it
/// stops at, and why. Refused by name where the position is read, with
/// `generate/unsupported-feature` (docs/adr/0086, section 7.3), never as a
/// rule of the grammar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Composition {
    /// The part of the type that is composed, as the grammar spells it.
    pub place: String,
    /// The constructor of that part: `list`, `record`, `optional`.
    pub constructor: String,
}

impl Composition {
    /// The composition `ty` is, named by its whole text and its outermost
    /// constructor.
    pub fn of<B: BoundSlot>(ty: &TypeOf<B>) -> Self {
        Self {
            place: ty.to_string(),
            constructor: match ty {
                // docs/adr/0164, D13: named as the tree it is, so its refusal
                // names the record that lands it ([`Self::landing`]).
                TypeOf::Inductive { sort, .. } => format!("{INDUCTIVE_PREFIX}{}", sort.word()),
                other => other.constructor(),
            },
        }
    }

    /// The sentence of the refusal of the composition where `element` declares
    /// it, in `position` (`an algorithm`, `a statechart's variable`): one
    /// wording for every place a slot's composition is refused by name.
    pub fn sentence(&self, element: &str, position: &str) -> String {
        format!(
            "{element}: `{}` in {position} is a type of the language, and no backend lowers \
             its {} there yet{}",
            self.place,
            self.constructor,
            self.landing()
                .map_or_else(String::new, |record| format!(" ({record})"))
        )
    }

    /// The record that lands the lowering of this composition where it is
    /// one of its own: a map's and a set's, docs/adr/0108 (D10), a decimal's,
    /// docs/adr/0162 (its order of work), and a value of a member of an
    /// inductive document's, docs/adr/0164 (D13). `None` for a composition of
    /// docs/adr/0086, whose refusals name it as they always did.
    pub fn landing(&self) -> Option<&'static str> {
        if self.constructor.starts_with(INDUCTIVE_PREFIX) {
            return Some(INDUCTIVE_LANDING);
        }
        match self.constructor.as_str() {
            "map" | "set" => Some(MAP_LANDING),
            "decimal" => Some(DECIMAL_LANDING),
            "regexp" => Some(REGEXP_LANDING),
            JsonObjectType::WORD => Some(JSON_OBJECT_LANDING),
            _ => None,
        }
    }
}

/// The record a refusal of a regular expression supplied at run time names,
/// where a lowering reads it through no reader of its own type: the decision
/// that holds the type, its decode check and `regexp(t)` on every lane
/// (docs/adr/0149, D6).
pub const REGEXP_LANDING: &str = "docs/adr/0149, D6";

/// What a composition names the constructor of a value of a member of an
/// inductive document by, before `record` or `union`: `inductive record`.
const INDUCTIVE_PREFIX: &str = "inductive ";

/// The record a refusal of a value of a member of an inductive document names:
/// the decision of the lanes that lower one (docs/adr/0164, D13).
pub const INDUCTIVE_LANDING: &str = "docs/adr/0164, D13";

/// The sentence of the refusal of a value of a member of an inductive
/// document, spelled `place`, by a position or a walk that holds none yet: the
/// type is the language's, and its lowering lands on the lanes D13 names. One
/// wording for every such refusal, as [`map_unlowered`] is for a map.
pub fn inductive_unlowered(place: &str) -> String {
    format!(
        "`{place}`: a value of a member of an inductive document is a type of the \
         language, and no lowering holds one here yet ({INDUCTIVE_LANDING})"
    )
}

/// The sentence of the refusal of a JSON object of no schema, spelled `place`,
/// where one stands in a place that holds none: the places that do are said, as
/// the record lists them (docs/adr/0163, "Amendment (2026-12-25)", A1). One
/// wording for every such refusal.
pub fn json_object_unlowered(place: &str) -> String {
    format!(
        "`{place}`: a JSON object of no schema is a field of an event schema, a variable of a \
         statechart or an optional of either, in a record that is itself a field, a variable, an \
         optional, an element of a list, the value of a map or the case of a union that stands in \
         one of these, a row of a table of a view or of its result, a parameter of a view whose \
         members a read asks for, a change of the page of an operation of a seam that pulls, or a \
         parameter of an algorithm that is a record or a list of one, \
         and nothing else holds one yet \
         ({JSON_OBJECT_LANDING})"
    )
}

/// The sentence of the refusal of a JSON object of no schema, spelled `place`,
/// by `lane`, a backend (`the kotlin backend`) or a lane that is no backend
/// (`the Interpreter`), which does not serve one: the lanes that do are the ones
/// [`crate::forge::codegen_matrix::JSON_OBJECT_BACKENDS`] lists (docs/adr/0163,
/// "Amendment (2026-12-25)", A5). One wording for every lane's refusal.
pub fn json_object_unserved(place: &str, lane: &str) -> String {
    let served: Vec<&str> = crate::forge::codegen_matrix::JSON_OBJECT_BACKENDS
        .iter()
        .map(|lang| crate::forge::codegen_matrix::language_wire_name(*lang))
        .collect();
    format!(
        "`{place}`: a JSON object of no schema is a type of the language, and {lane} does not \
         serve one; the lanes that serve one are {} ({JSON_OBJECT}, A5)",
        served.join(", ")
    )
}

/// [`json_object_unserved`] for the backend `lang`.
pub fn json_object_unserved_on(place: &str, lang: crate::language::Language) -> String {
    json_object_unserved(
        place,
        &format!(
            "the {} backend",
            crate::forge::codegen_matrix::language_wire_name(lang)
        ),
    )
}

/// The record a refusal of a map or a set names: the decision that lands it
/// on each lane, one step at a time (docs/adr/0108, D10).
pub const MAP_LANDING: &str = "docs/adr/0108, D10";

/// The record a refusal of a map whose value is a map, a set, a list or a
/// record that holds a list names: the section that lowers a nested value and
/// a write through a nested place, lane by lane (docs/adr/0108, D12).
pub const MAP_VALUE_LANDING: &str = "docs/adr/0108, D12";

/// The record a refusal of a list whose element is a record that holds a list,
/// and of a record that holds a map, names: the section that holds each in the
/// machine's own record, lane by lane (docs/adr/0108, D13).
pub const HELD_RECORD_LANDING: &str = "docs/adr/0108, D13";

/// The record a refusal of a call that lends an algorithm a map names: the
/// step that lowers a map slot, an `inout` one and the statement that calls
/// it (docs/adr/0108, D6 items 1, 2 and 4).
pub const MAP_CALL_LANDING: &str = "docs/adr/0108, Order of work, step 7";

/// The record a refusal of a map or a set walked in the order of the
/// comparison its type names cites: the decision that lands its walk on each
/// lane, one step at a time (docs/adr/0207, D8).
pub const MAP_ORDER_LANDING: &str = "docs/adr/0207, D8";

/// The record a refusal of a map or a set of the sorted lookup names, on a
/// lane that keeps none (docs/adr/0263, D6).
pub const MAP_LOOKUP_LANDING: &str = "docs/adr/0263, D6";

/// The sentence of the refusal of a map or a set of the sorted lookup that a
/// record's field holds (docs/adr/0263, D6).
pub fn record_map_lookup_unheld(place: &str) -> String {
    format!(
        "`{place}`: a map or a set an event schema's field holds finds a key by the lane's hash \
         index, and one of the sorted lookup is held by a statechart's variable and an \
         algorithm's slot alone ({MAP_LOOKUP_LANDING})"
    )
}

/// The step that lowers, lane by lane, a map or a set walked in the order of
/// a comparison in an algorithm's parameter, local or return (docs/adr/0207,
/// D6), which a refusal of one there cites.
pub const MAP_ORDER_SLOT_LANDING: &str = "docs/adr/0207, Order of work, step 7";

/// The sentence of the refusal of a map or a set, spelled `place`, by a
/// position or a walk that holds none yet: the type is the language's, and
/// its lowering lands lane by lane (docs/adr/0108, D10). One wording for
/// every such refusal, as [`union_unlowered`] is for a union.
pub fn map_unlowered(place: &str) -> String {
    format!(
        "`{place}`: a map or a set is a type of the language, and no lowering holds one \
         here yet ({MAP_LANDING})"
    )
}

/// The sentence of the refusal of `value`, the value of the map `map`, where
/// a map's entry is read and its value is none a map holds at a key
/// ([`TypeOf::held_at_a_key`], docs/adr/0108, D3 and D12): one wording for a
/// statechart's own map and for a map a record holds (D13 item 2).
pub fn map_value_unread(value: &str, map: &str) -> String {
    format!(
        "`{value}` as the value of `{map}`: a map's entry is read here when its value is a \
         number, a bool, an enum, a text, a byte string, a record, a list of numbers, bools or \
         records, a set, or a map of such a value ({MAP_VALUE_LANDING}), and a map of any other \
         value is a type of the language no judgment or lowering holds yet ({MAP_LANDING})"
    )
}

/// The sentence of the refusal of a map or a set a record holds, spelled
/// `place`, by the unit of the record's schema: an event schema's field may be
/// one (docs/adr/0108, D13 item 2), which the machine that holds the record
/// keeps in a record of its own, and no unit declares yet. One wording for
/// every backend's unit, as [`map_unlowered`] is for a slot.
pub fn record_map_unlowered(place: &str) -> String {
    format!(
        "`{place}`: a map or a set a record holds is a type of the language, and no unit of an \
         event schema declares one yet ({HELD_RECORD_LANDING})"
    )
}

/// The record a refusal of a map or a set walked in the order of a comparison
/// in an event schema's field names: the decision of where such a map stands
/// (docs/adr/0207, D6).
pub const MAP_ORDER_PLACES: &str = "docs/adr/0207, D6";

/// The sentence of the refusal of a map or a set an event schema's field
/// holds, spelled `place`, whose type names the comparison it is walked in:
/// a record holds its map in the order its keys were put (docs/adr/0108, D13
/// item 2), and an order is a comparison judged where a statechart's variable
/// or an algorithm declares the type (docs/adr/0207, D2 and D6), which a
/// schema's field is not. One wording for the parser, which refuses the
/// field, and for the walk that names the type a record's field is held in
/// (`crate::forge::composed_lowering::machine_type`).
pub fn record_map_order_unheld(place: &str) -> String {
    format!(
        "`{place}`: a map or a set an event schema's field holds is walked in the order its \
         keys were put ({HELD_RECORD_LANDING}), and one walked in the order of the comparison \
         its type names stands in a statechart's variable and in an algorithm's parameter, \
         local or return, where the comparison is judged ({MAP_ORDER_PLACES})"
    )
}

/// The sentence of the refusal of `union:<alias>` by a walk of a type that
/// does not lower a union yet (docs/adr/0092, section 7): what each such walk
/// answers, one wording for all, as [`Composition::sentence`] is for a slot.
pub fn union_unlowered(alias: &str) -> String {
    format!(
        "`{}{alias}`: {}",
        WrittenType::UNION_PREFIX,
        crate::forge::union_check::NOT_LOWERED_YET
    )
}

/// The record a refusal of a decimal names where a lane that serves one does
/// not lower it in that place yet: the order of work that lands each place, one
/// step at a time (docs/adr/0162, "Order of work"). A slot holds no decimal
/// until the step that lowers its expressions, and a position refuses one by
/// name until then ([`Composition::landing`]).
pub const DECIMAL_LANDING: &str = "docs/adr/0162, Order of work";

/// The sentence of the refusal of a decimal, spelled `place`, by a place a lane
/// that serves one does not lower it in yet: the type is the language's, and
/// each place's lowering lands a step at a time ([`DECIMAL_LANDING`]). One
/// wording for every such refusal, as [`map_unlowered`] is for a map.
pub fn decimal_unlowered(place: &str) -> String {
    format!(
        "`{place}`: a decimal is a type of the language, and no lowering holds one here yet \
         ({DECIMAL_LANDING})"
    )
}

/// The record that says which lanes serve a decimal (docs/adr/0162, D12).
pub const DECIMAL_LANES: &str = "docs/adr/0162, D12";

/// The sentence of the refusal of a decimal, spelled `place`, by the backend
/// `lang`, which does not serve one (docs/adr/0162, D12): the type is the
/// language's, and the lanes that serve it are the ones
/// [`crate::forge::codegen_matrix::DECIMAL_BACKENDS`] lists, named here from
/// that one table. One wording for every lane's refusal, as
/// [`union_unlowered`] is for a union.
pub fn decimal_unserved_on(place: &str, lang: crate::language::Language) -> String {
    decimal_unserved(
        place,
        &format!(
            "the {} backend",
            crate::forge::codegen_matrix::language_wire_name(lang)
        ),
    )
}

/// [`decimal_unserved_on`]'s sentence for `lane`, as the refusal names it: a
/// backend (`the kotlin backend`), or a lane that is no backend (`the
/// Interpreter`, `the TTCN-3 export`).
pub fn decimal_unserved(place: &str, lane: &str) -> String {
    let served: Vec<&str> = crate::forge::codegen_matrix::DECIMAL_BACKENDS
        .iter()
        .map(|lang| crate::forge::codegen_matrix::language_wire_name(*lang))
        .collect();
    format!(
        "`{place}`: a decimal is a type of the language, and {lane} does not serve one; the \
         lanes that serve one are {} ({DECIMAL_LANES})",
        served.join(", ")
    )
}

// ── A slot: an algorithm's parameter, return and local, a statechart's variable ──

/// The scalar a text reads as through [`WrittenType::scalar`].
static TEXT_SCALAR: SceType = SceType::String;
/// The scalar a byte string reads as through [`WrittenType::scalar`].
static BYTES_SCALAR: SceType = SceType::Bytes;

impl WrittenType {
    /// The prefix of an optional type's spelling, `optional<T>`.
    pub const OPTIONAL_PREFIX: &'static str = "optional<";

    /// The prefix of a record type's spelling, `record:<alias>`.
    pub const RECORD_PREFIX: &'static str = "record:";

    /// The prefix of a union type's spelling, `union:<alias>`.
    pub const UNION_PREFIX: &'static str = "union:";

    /// The prefix of a list type's spelling, `list<T>`.
    pub const LIST_PREFIX: &'static str = "list<";

    /// What stands inside `optional<…>` in `text`, untrimmed, or `None` when
    /// `text` is not written as an optional type. The one reading of the
    /// spelling, so the parser, the statechart's rules and a codec's entry
    /// cannot disagree about what is written as one.
    pub fn optional_inner(text: &str) -> Option<&str> {
        text.trim()
            .strip_prefix(Self::OPTIONAL_PREFIX)
            .and_then(|t| t.strip_suffix('>'))
    }

    /// Whether the lowerings of every slot hold a list of `elem` today: a
    /// fixed-width number or `bool`. A list of records is held too
    /// ([`Self::slot_view`]); a list of anything else is a composition they do
    /// not lower yet. A list of the values of an enum is an algorithm's alone
    /// ([`Self::algorithm_view`]): a statechart's variable holds none, so the
    /// element is not one of these.
    pub fn list_elem_admitted(elem: &SceType) -> bool {
        matches!(
            elem,
            SceType::Uint8
                | SceType::Uint16
                | SceType::Uint32
                | SceType::Uint64
                | SceType::Int8
                | SceType::Int16
                | SceType::Int32
                | SceType::Int64
                | SceType::Float32
                | SceType::Float64
                | SceType::Bool
        )
    }

    /// The type of one value of the scalar `t`, as written with no bound: a
    /// text for `string`, a byte string for `bytes`, the scalar itself
    /// otherwise. The one way a scalar becomes a type, so a text is never a
    /// `Scalar`.
    pub fn of_scalar(t: SceType) -> Self {
        match t {
            SceType::String => Self::Text { max: None },
            SceType::Bytes => Self::Bytes { max: None },
            other => Self::Scalar(other),
        }
    }

    /// The element type of a list, or `None` for any other type.
    pub fn list_elem(&self) -> Option<&Self> {
        match self {
            Self::List { elem, .. } => Some(elem),
            Self::Scalar(_)
            | Self::Text { .. }
            | Self::Regexp { .. }
            | Self::Bytes { .. }
            | Self::Record { .. }
            | Self::Union { .. }
            | Self::Map { .. }
            | Self::Set { .. }
            | Self::Optional { .. }
            | Self::Decimal(_)
            | Self::Param { .. }
            | Self::JsonObject(_)
            | Self::Inductive { .. } => None,
        }
    }

    /// The import alias of the enum a list holds values of, or `None` for any
    /// other type, a list of another element among them.
    pub fn list_enum_alias(&self) -> Option<&str> {
        match self.list_elem() {
            Some(Self::Scalar(SceType::Enum(reference))) => Some(reference.alias.as_str()),
            _ => None,
        }
    }

    /// The import alias a record names, or `None` for any other type. An
    /// optional record is not a record: it may be absent. A use of a record
    /// member of an inductive document is a tree, not a record a slot holds
    /// whole, and is not one either (docs/adr/0164, D3).
    pub fn record_alias(&self) -> Option<&str> {
        match self {
            Self::Record { alias } => Some(alias),
            Self::Scalar(_)
            | Self::Text { .. }
            | Self::Regexp { .. }
            | Self::Bytes { .. }
            | Self::Union { .. }
            | Self::List { .. }
            | Self::Map { .. }
            | Self::Set { .. }
            | Self::Optional { .. }
            | Self::Decimal(_)
            | Self::Param { .. }
            | Self::JsonObject(_)
            | Self::Inductive { .. } => None,
        }
    }

    /// The import alias a union names, or `None` for any other type. An
    /// optional union is not a union: it may be absent.
    pub fn union_alias(&self) -> Option<&str> {
        match self {
            Self::Union { alias } => Some(alias),
            Self::Scalar(_)
            | Self::Text { .. }
            | Self::Regexp { .. }
            | Self::Bytes { .. }
            | Self::Record { .. }
            | Self::List { .. }
            | Self::Map { .. }
            | Self::Set { .. }
            | Self::Optional { .. }
            | Self::Decimal(_)
            | Self::Param { .. }
            | Self::JsonObject(_)
            | Self::Inductive { .. } => None,
        }
    }

    /// Whether a local of this type is a buffer filled by `<sce:append>`, a
    /// byte string or a list, and so starts empty, takes no `init`, and is the
    /// one shape a buffer-returning algorithm returns.
    pub fn is_append_buffer(&self) -> bool {
        matches!(self, Self::Bytes { .. } | Self::List { .. })
    }

    /// The `type=` attribute spelling: the type as the grammar spells it,
    /// every bound it states in its bracket.
    pub fn as_attr(&self) -> String {
        self.to_string()
    }

    /// Read the `type=` spelling [`Self::as_attr`] writes, for text SCE wrote
    /// itself: a type of the grammar that a slot's lowerings hold
    /// ([`Self::slot_view`]), or `None`. A document's types are read by the
    /// parser, which adds the refusals a document needs.
    pub fn from_attr(s: &str) -> Option<Self> {
        Self::read(s).ok().filter(|ty| ty.slot_view().is_ok())
    }

    /// [`Self::from_attr`] for an algorithm's parameter, return or local, whose
    /// slot holds a union whole too ([`Self::algorithm_view`]).
    pub fn algorithm_from_attr(s: &str) -> Option<Self> {
        Self::read(s).ok().filter(|ty| ty.algorithm_view().is_ok())
    }

    /// [`Self::algorithm_from_attr`] for an algorithm's parameter, whose type is
    /// held by [`Self::parameter_view`].
    pub fn parameter_from_attr(s: &str) -> Option<Self> {
        Self::read(s).ok().filter(|ty| ty.parameter_view().is_ok())
    }

    /// The type as the lowerings of a slot (an algorithm's parameter, return
    /// and local, a statechart's variable) hold it today: a scalar, a text or a
    /// byte string; a record; a list of fixed-width numbers, `bool` or
    /// records; an optional scalar, text, byte string or record. Any other
    /// type is a composition those lowerings do not hold yet, named by the
    /// part of it they stop at, so that a lowering refuses it by name
    /// (docs/adr/0086, section 7.3), as [`ValueType::entry`] does for an
    /// event schema's field. A union is held only by the positions that say so
    /// beside this one: a statechart's variable where its lowering holds one
    /// ([`Self::variable_view`]) and an algorithm's slot, whole
    /// ([`Self::algorithm_view`]) (docs/adr/0092, landing order). A map and a
    /// set are held by no slot yet, at any depth (docs/adr/0108, D10): each
    /// is refused by name, its constructor naming the record that lands it
    /// ([`Composition::landing`]). So is a value of a member of an inductive
    /// document, at any depth (docs/adr/0164, D13). So is a regular
    /// expression supplied at run time, at any depth, whose every store is
    /// held to its check (docs/adr/0149, D3): a statechart's variable and an
    /// algorithm's parameter, return and local hold one whole
    /// ([`Self::variable_view`], [`Self::algorithm_view`]), and an element of a
    /// list, a key and a value of a map, whose writers judge none, do not.
    pub fn slot_view(&self) -> Result<&Self, Composition> {
        match self {
            // docs/adr/0166, D4 and D5: a parameter stands where its classes
            // entail the position's rule, which the check once decides, and
            // each instance is held here again at its argument.
            Self::Scalar(_)
            | Self::Text { .. }
            | Self::Bytes { .. }
            | Self::Record { .. }
            | Self::Param { .. } => Ok(self),
            Self::Regexp { .. }
            | Self::Union { .. }
            | Self::Map { .. }
            | Self::Set { .. }
            | Self::Decimal(_)
            | Self::JsonObject(_)
            | Self::Inductive { .. } => Err(Composition::of(self)),
            Self::List { elem, .. } => match &**elem {
                Self::Scalar(t) if Self::list_elem_admitted(t) => Ok(self),
                Self::Record { .. } | Self::Param { .. } => Ok(self),
                other @ (Self::Scalar(_)
                | Self::Text { .. }
                | Self::Regexp { .. }
                | Self::Bytes { .. }
                | Self::Optional { .. }
                | Self::Union { .. }
                | Self::List { .. }
                | Self::Map { .. }
                | Self::Set { .. }
                | Self::Decimal(_)
                | Self::JsonObject(_)
                | Self::Inductive { .. }) => Err(Composition::of(other)),
            },
            Self::Optional { elem } => match &**elem {
                Self::Scalar(_)
                | Self::Text { .. }
                | Self::Bytes { .. }
                | Self::Record { .. }
                | Self::Param { .. } => Ok(self),
                other @ (Self::Regexp { .. }
                | Self::Optional { .. }
                | Self::Union { .. }
                | Self::List { .. }
                | Self::Map { .. }
                | Self::Set { .. }
                | Self::Decimal(_)
                | Self::JsonObject(_)
                | Self::Inductive { .. }) => Err(Composition::of(other)),
            },
        }
    }

    /// The type as a lowering of a statechart's variable holds it: what every
    /// slot holds ([`Self::slot_view`]), and, where the lowering holds unions
    /// (`unions`, [`crate::forge::event_schema_check::ComposedLowering::unions`]),
    /// `union:U` and `optional<union:U>` too (docs/adr/0092, section 6.1 item 5
    /// and its amendment of 2026-11-07). A lowering that holds none refuses a
    /// union by name, as every slot does. Where the lowering holds a list of
    /// texts (`texts`,
    /// [`crate::forge::event_schema_check::ComposedLowering::text_lists`]),
    /// `list<string[N]>[M]` is held too (docs/adr/0086, section 7.3): each
    /// element a text of the bound its element type states, as a `string[N]`
    /// variable is ([`Self::is_list_of_texts`]). `regexp[N]` and
    /// `optional<regexp[N]>` are held by every lowering, as a `string[N]` is:
    /// what a statement writes into one is judged by
    /// [`crate::forge::regexp_value`] (docs/adr/0149, D6).
    pub fn variable_view(&self, unions: bool, texts: bool) -> Result<&Self, Composition> {
        match self {
            Self::Regexp { .. } => Ok(self),
            Self::Optional { .. } if self.is_regexp() => Ok(self),
            Self::Union { .. } if unions => Ok(self),
            Self::Optional { elem } if unions && matches!(**elem, Self::Union { .. }) => Ok(self),
            Self::List { .. } if texts && self.is_list_of_texts() => Ok(self),
            Self::Scalar(_)
            | Self::Text { .. }
            | Self::Bytes { .. }
            | Self::Optional { .. }
            | Self::Record { .. }
            | Self::Union { .. }
            | Self::List { .. }
            | Self::Map { .. }
            | Self::Set { .. }
            | Self::Decimal(_)
            | Self::Param { .. }
            | Self::JsonObject(_)
            | Self::Inductive { .. } => self.slot_view(),
        }
    }

    /// Whether the type is a list whose element is a text of a stated bound,
    /// `list<string[N]>`: the one list a statechart's variable holds beside a
    /// list of numbers, `bool`s or records where its lowering holds one
    /// ([`Self::variable_view`]). A text element with no bound is no type of
    /// the language, and is not one.
    pub fn is_list_of_texts(&self) -> bool {
        matches!(self.list_elem(), Some(Self::Text { max: Some(_) }))
    }

    /// The type as an algorithm's parameter, return or local holds it: what
    /// every slot holds ([`Self::slot_view`]), `union:U` whole (docs/adr/0092,
    /// section 1.1 item 3, Landing order step 5) and `list<union:U>`, a list of
    /// such values (docs/adr/0099, "Still open" item 2): read by `len`, by a
    /// `<sce:foreach>` whose item is a union of its own, and by an index whose
    /// element a union local takes whole. A union inside an optional value is a
    /// composition no algorithm holds yet, refused by name as every slot refuses
    /// one (docs/adr/0086, section 7.3). Which backend lowers an algorithm's
    /// union is said where the algorithm is rendered
    /// ([`crate::forge::codegen_matrix::ALGORITHM_UNION_BACKENDS`]).
    ///
    /// `list<enum:E>`, a list of the values of an enum, is held too, and by an
    /// algorithm alone (SCE_FORGE.md §4.12): it is read as a list of numbers is,
    /// each element a value of its enum. Which backend lowers one is said where
    /// the algorithm is rendered
    /// ([`crate::forge::codegen_matrix::ALGORITHM_ENUM_LIST_BACKENDS`]).
    ///
    /// A `map<K, V>` and a `set<K>` are held whole too (docs/adr/0108, D5): a
    /// parameter that views a statechart's map, read by `len`, `has`, `m[k]`
    /// and `<sce:foreach>`, written in place where it is `inout`, a local and a
    /// return. Its key and its value are held as every slot holds them
    /// ([`Self::slot_view`]), so a map inside a map, a list or an optional value
    /// is a composition no algorithm holds, refused by name. Which backend
    /// lowers an algorithm's map is said where the algorithm is rendered
    /// ([`crate::forge::codegen_matrix::ALGORITHM_MAP_BACKENDS`]).
    ///
    /// `regexp[N]` and `optional<regexp[N]>` are held whole as a `string[N]` is,
    /// each value of one judged by [`crate::forge::regexp_value`] where it is
    /// handed, stored or returned (docs/adr/0149, D6).
    ///
    /// `decimal(P, S)` and `optional<decimal(P, S)>` are held whole as a number
    /// is (docs/adr/0162, D12); which backend lowers one is said before it is
    /// rendered ([`crate::forge::decimal_lanes`]).
    pub fn algorithm_view(&self) -> Result<&Self, Composition> {
        match self {
            Self::Union { .. } | Self::Regexp { .. } | Self::Decimal(_) => Ok(self),
            Self::Optional { .. } if self.is_regexp() => Ok(self),
            Self::Optional { elem } if matches!(**elem, Self::Decimal(_)) => Ok(self),
            Self::List { elem, .. }
                if matches!(**elem, Self::Union { .. } | Self::Scalar(SceType::Enum(_))) =>
            {
                Ok(self)
            }
            Self::Map { key, value, .. } => {
                key.slot_view()?;
                value.slot_view()?;
                Ok(self)
            }
            Self::Set { key, .. } => {
                key.slot_view()?;
                Ok(self)
            }
            Self::Scalar(_)
            | Self::Text { .. }
            | Self::Bytes { .. }
            | Self::Optional { .. }
            | Self::Record { .. }
            | Self::List { .. }
            | Self::Param { .. }
            | Self::JsonObject(_)
            | Self::Inductive { .. } => self.slot_view(),
        }
    }

    /// The type as an algorithm's parameter holds it: what every slot of an
    /// algorithm holds ([`Self::algorithm_view`]), and `list<string[N]>`, a list
    /// of texts each of the bound its element type states, read by `len`, by an
    /// index and by a `<sce:foreach>` whose item is a text of that bound
    /// (docs/adr/0223, D6). A parameter is a view of its argument that the body
    /// reads and never writes, so each element is the text the argument holds,
    /// as a `string[N]` parameter is; a return and a local hold no list of texts,
    /// which no body builds an element of.
    pub fn parameter_view(&self) -> Result<&Self, Composition> {
        if self.is_list_of_texts() {
            return Ok(self);
        }
        self.algorithm_view()
    }

    /// The bound stated on the outermost text, byte string or list of the
    /// type, seen through every `optional<…>`: what a held slot (a return, a
    /// local, a statechart's variable) holds at most, and `None` for a
    /// parameter, whose outermost bound is its argument's, and for a type with
    /// no length.
    pub fn stated_outer_bound(&self) -> Option<&Bound> {
        self.outer_bound().and_then(Option::as_ref)
    }

    /// The most bytes a value of the type holds where it is stored whole, a
    /// text or the present text or byte string of an optional value: what a
    /// local holds each value written to it to, and an algorithm each optional
    /// value it returns ([`crate::forge::int_ranges`]). `None` for a type
    /// whose value is held another way: a number, which its type bounds; a
    /// `bytes[N]`, a list, a map or a set, written an element or an entry at a
    /// time; a `regexp[N]`, held where it is made
    /// ([`crate::forge::regexp_value`]); a `json_object[…]`, which the checker
    /// lets a store take only where all three bounds hold, its one reader
    /// judging what comes from outside; and a record or a union, whose every
    /// field is judged as it is written.
    pub fn whole_value_bound(&self) -> Option<&Bound> {
        match self {
            Self::Text { max } => max.as_ref(),
            Self::Optional { elem } => match elem.as_ref() {
                Self::Text { max } | Self::Bytes { max } => max.as_ref(),
                Self::Scalar(_)
                | Self::Regexp { .. }
                | Self::Optional { .. }
                | Self::Record { .. }
                | Self::Union { .. }
                | Self::List { .. }
                | Self::Map { .. }
                | Self::Set { .. }
                | Self::Decimal(_)
                | Self::Param { .. }
                | Self::JsonObject(_)
                | Self::Inductive { .. } => None,
            },
            Self::Scalar(_)
            | Self::Bytes { .. }
            | Self::Regexp { .. }
            | Self::Record { .. }
            | Self::Union { .. }
            | Self::List { .. }
            | Self::Map { .. }
            | Self::Set { .. }
            | Self::Decimal(_)
            | Self::Param { .. }
            | Self::JsonObject(_)
            | Self::Inductive { .. } => None,
        }
    }

    /// The same type with its outermost bound left out: the shape two slots
    /// are compared by where each states its own bound (a buffer local and
    /// the return it is).
    pub fn without_outer_bound(&self) -> Self {
        self.clone().split_outer_bound().0
    }

    /// The same type with the bound of its outermost text, byte string or
    /// list, seen through every `optional<…>`, taken out of it, and that
    /// bound.
    pub fn split_outer_bound(self) -> (Self, Option<Bound>) {
        match self {
            Self::Text { max } => (Self::Text { max: None }, max),
            Self::Regexp { max } => (Self::Regexp { max: None }, max),
            Self::Bytes { max } => (Self::Bytes { max: None }, max),
            Self::List { elem, max } => (Self::List { elem, max: None }, max),
            Self::Map {
                key,
                value,
                max,
                order,
                lookup,
            } => (
                Self::Map {
                    key,
                    value,
                    max: None,
                    order,
                    lookup,
                },
                max,
            ),
            Self::Set {
                key,
                max,
                order,
                lookup,
            } => (
                Self::Set {
                    key,
                    max: None,
                    order,
                    lookup,
                },
                max,
            ),
            Self::Optional { elem } => {
                let (elem, max) = elem.split_outer_bound();
                (
                    Self::Optional {
                        elem: Box::new(elem),
                    },
                    max,
                )
            }
            // A node bound is no outer bound: it stays in the type.
            other @ (Self::Scalar(_)
            | Self::Record { .. }
            | Self::Union { .. }
            | Self::Decimal(_)
            | Self::Param { .. }
            | Self::JsonObject(_)
            | Self::Inductive { .. }) => (other, None),
        }
    }
}

// ── The size calculus (docs/adr/0086, section 2) ────────────────────────────

/// What the size of a type needs from outside it: the fields of the records it
/// names and the variants of the enums it names. A build answers from its
/// imports; a test answers from a table.
pub trait TypeEnv {
    /// The fields of the record `alias` names, in the schema's order, or `None`
    /// when no record goes by that alias.
    fn record_fields(&self, alias: &str) -> Option<Vec<(String, ValueType)>>;
    /// The enum `alias` names: its variants, each with its declared name and
    /// number, its underlying type, and whether it is closed; `None` when no
    /// enum goes by that alias.
    fn enum_type(&self, alias: &str) -> Option<&ScopedEnum>;
    /// The environment the fields of the record `alias` names are read in: the
    /// record's own document, whose aliases name its enums and records, and
    /// which need not be the aliases of the document that names the record.
    /// `None` when the record's fields are read here, as a table that holds
    /// one set of aliases answers.
    fn record_scope(&self, _alias: &str) -> Option<&dyn TypeEnv> {
        None
    }
    /// The fields a later revision of the schema of the record `alias` names
    /// added, by id (docs/adr/0044): what a reader of a record written before
    /// one of them existed reads in its place. `None` where the environment
    /// does not say, as a table that holds only fields answers: no field is
    /// known to have been added later.
    fn record_added(
        &self,
        _alias: &str,
    ) -> Option<&std::collections::BTreeMap<String, AddedField>> {
        None
    }
    /// What tells the record `alias` names from every other, across the
    /// documents its fields are read in: what a record that holds itself is
    /// found by. The alias itself where one set of aliases is read.
    fn record_key(&self, alias: &str) -> String {
        alias.to_string()
    }
    /// The name of the document the record `alias` names (its `<scxml
    /// name>`): what a grammar of a type that holds the record names it by
    /// ([`json_schema_of`], [`gbnf_of`]). The alias itself where one set of
    /// aliases is read.
    fn record_name(&self, alias: &str) -> String {
        alias.to_string()
    }
    /// The union `alias` names (docs/adr/0092, section 1.1): the key its tag
    /// is written under, each case with its variant's declared name and
    /// number and the alias of the record it holds, in the tag enum's
    /// declaration order, and the scope its own document names those records
    /// in; `None` when no union goes by that alias.
    fn union_type(&self, alias: &str) -> Option<&ScopedUnion>;
    /// The member of an inductive document `alias` names (docs/adr/0164, D1):
    /// its sort, its least value and its least depth, and a cycle of its
    /// document it is on; `None` when no inductive import goes by that alias,
    /// as a table that holds no inductive document answers.
    fn member(&self, _alias: &str) -> Option<&ScopedMember> {
        None
    }
    /// The member `alias` names inside the inductive document whose members'
    /// fields this environment reads, where a member is named with no bracket
    /// (docs/adr/0164, D3): the document and the member's position in it.
    /// `None` everywhere else, a member being named outside its document only
    /// by a use with its bracket ([`Self::member`]).
    fn inner_member(&self, _alias: &str) -> Option<(&ScopedGroup, usize)> {
        None
    }
}

/// A member of an inductive document, as a use of it is judged and a fold
/// meets it (docs/adr/0164, D1 to D3): what tells it from every other member,
/// the name it is saved by, its sort, the fewest nodes and the fewest levels a
/// value of it holds, and a cycle of its document it lies on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScopedMember {
    /// The document it is declared in, and the member: what tells two members
    /// apart across documents.
    pub identity: String,
    /// Its lineage, `<document name>/<member>` (docs/adr/0164, D1): the name
    /// its revisions and its saved shape are keyed by.
    pub lineage: String,
    /// `record` or `union`.
    pub sort: MemberSort,
    /// The fewest nodes a value of it holds, its least value: a node bound
    /// below it leaves the type no value.
    pub least_nodes: u64,
    /// The fewest levels a value of it holds, its least depth: a depth bound
    /// below it leaves the type no value.
    pub least_depth: u64,
    /// A cycle of its document through it, by member name, the member first
    /// and last: every member lies on one (docs/adr/0164, D2).
    pub cycle: Vec<String>,
    /// The first map or set a value of it may hold, spelled as its member's
    /// field writes it, in it or in a member it reaches: a value of a member
    /// that holds one stands in no wire position (docs/adr/0164, D9). `None`
    /// when it holds none.
    pub map_place: Option<String>,
    /// Its document, as the folds over a value of it read the document: a
    /// value of it is a term of the document's members.
    pub group: ScopedGroup,
    /// Its position among [`ScopedGroup::members`].
    pub at: usize,
}

/// An inductive document, as the folds over a value of one of its members
/// read it (docs/adr/0164, D2 and D4): its identity, its name, each member's
/// fields or cases, and the scope its own imports name its enums, records,
/// unions and the members of other inductive documents in. A member's fields
/// name the document's members by name, with no bracket
/// ([`TypeEnv::inner_member`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScopedGroup {
    /// What tells the document from every other.
    pub identity: String,
    /// Its `<scxml name>`: what a member's lineage and its JSON Schema's
    /// `$defs` entry are named by, `<document name>/<member>`.
    pub name: String,
    /// Its members, in document order.
    pub members: Vec<GroupMember>,
    pub scope: TypeScope,
}

/// One member of a [`ScopedGroup`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GroupMember {
    pub name: String,
    pub body: GroupBody,
}

/// What a member of a [`ScopedGroup`] holds: a record member's fields, or a
/// union member's tag, the alias of its tag's enum in the document's scope,
/// and its cases in the enum's declaration order, a case's record a record
/// member of the document or an imported event schema.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GroupBody {
    Record {
        fields: Vec<(String, ValueType)>,
    },
    Union {
        tag: String,
        tag_enum: String,
        cases: Vec<ScopedCase>,
    },
}

impl ScopedGroup {
    /// The position of the member `name`, if the document declares one.
    pub fn position(&self, name: &str) -> Option<usize> {
        self.members.iter().position(|member| member.name == name)
    }

    /// The fields of the record member `name`, or `None` where `name` names
    /// no record member of the document.
    pub fn record_member(&self, name: &str) -> Option<&[(String, ValueType)]> {
        match &self.members[self.position(name)?].body {
            GroupBody::Record { fields } => Some(fields),
            GroupBody::Union { .. } => None,
        }
    }

    /// What tells the member at `at` from every other member of every
    /// document.
    fn member_key(&self, at: usize) -> String {
        format!("{}#{}", self.identity, self.members[at].name)
    }

    /// The name of the member at `at`'s JSON Schema in `$defs`, its lineage
    /// (docs/adr/0164, D1 and D4).
    fn member_lineage(&self, at: usize) -> String {
        format!("{}/{}", self.name, self.members[at].name)
    }
}

/// The environment a member's fields are read in by a fold that descends into
/// them: its document's scope, and the document's members by name
/// ([`TypeEnv::inner_member`]).
struct MemberEnv<'g> {
    group: &'g ScopedGroup,
}

impl TypeEnv for MemberEnv<'_> {
    fn record_fields(&self, alias: &str) -> Option<Vec<(String, ValueType)>> {
        self.group.scope.record_fields(alias)
    }
    fn enum_type(&self, alias: &str) -> Option<&ScopedEnum> {
        self.group.scope.enum_type(alias)
    }
    fn record_scope(&self, alias: &str) -> Option<&dyn TypeEnv> {
        self.group.scope.record_scope(alias)
    }
    fn record_added(&self, alias: &str) -> Option<&std::collections::BTreeMap<String, AddedField>> {
        self.group.scope.record_added(alias)
    }
    fn record_key(&self, alias: &str) -> String {
        self.group.scope.record_key(alias)
    }
    fn record_name(&self, alias: &str) -> String {
        self.group.scope.record_name(alias)
    }
    fn union_type(&self, alias: &str) -> Option<&ScopedUnion> {
        self.group.scope.union_type(alias)
    }
    fn member(&self, alias: &str) -> Option<&ScopedMember> {
        self.group.scope.member(alias)
    }
    fn inner_member(&self, alias: &str) -> Option<(&ScopedGroup, usize)> {
        self.group.position(alias).map(|at| (self.group, at))
    }
}

/// Whether two declared types, an enum, a record or a union, each named by
/// the identity of the document that declares it and the name that document
/// gives itself, are one type: a declared type is its document, whatever alias
/// a document imports it under (SCE_FORGE.md section 4.12; docs/adr/0086,
/// section 5.1; docs/adr/0092, section 6.1, item 7). Two read from files are
/// told apart by their identities; where either was read from no file (a table
/// of one set of aliases, a machine's own model), by the names the documents
/// give themselves. The one rule every judge of a lane and the formal model
/// hold an enum, a record and a union to.
pub fn same_declaration(
    identity: &str,
    name: &str,
    other_identity: &str,
    other_name: &str,
) -> bool {
    if identity.is_empty() || other_identity.is_empty() {
        name == other_name
    } else {
        identity == other_identity
    }
}

/// What a set of declared types read alike names the document of `identity`
/// and `name` by ([`same_declaration`] of two read alike): its identity, or
/// its name where it was read from no file.
pub fn declaration_key<'a>(identity: &'a str, name: &'a str) -> &'a str {
    if identity.is_empty() {
        name
    } else {
        identity
    }
}

/// An enum, as a size reads it: the document it is (its identity), the name of
/// its document, its variants, its underlying type, and whether it is closed.
/// Its JSON value is the name of a variant; its CBOR value is a number
/// (docs/adr/0086, section 9.2).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScopedEnum {
    /// The identity of the document that declares it
    /// (`ImportSource::identity`), which every alias of that document names
    /// alike; empty for an enum read from no file.
    pub identity: String,
    /// The document's name, which its unit is named by on every backend: what
    /// a unit that holds a value of the enum through a record of another
    /// document names the enum's type by.
    pub name: String,
    /// Every variant, in declaration order.
    pub variants: Vec<ScopedVariant>,
    /// The integer its numbers are (`sce:underlying-type`).
    pub underlying: SceType,
    /// Whether a number no variant declares is refused (`sce:strict-variants`,
    /// true unless the document says otherwise). A closed enum holds only its
    /// declared numbers; an open one every number of its underlying type.
    pub strict: bool,
}

impl ScopedEnum {
    /// Whether this is the enum a rounding of a decimal takes its mode from
    /// ([`crate::forge::expr::decimal::names_roundings`]).
    pub fn names_roundings(&self) -> bool {
        crate::forge::expr::decimal::names_roundings(
            &self.name,
            &self.underlying,
            self.strict,
            self.variants.iter().map(|v| (v.name.as_str(), v.value)),
        )
    }

    /// Whether `other` is this enum: one document ([`same_declaration`]),
    /// holding the values this enum holds. One file holds one set of values,
    /// so the values tell apart only two enums read from no file that share
    /// a name. An enum of the same variants declared by another document is
    /// another enum, whatever alias it is imported under (docs/adr/0086,
    /// section 5.1).
    pub fn is(&self, other: &ScopedEnum) -> bool {
        same_declaration(&self.identity, &self.name, &other.identity, &other.name)
            && self.holds_the_values_of(other)
    }

    /// Whether `other` holds the values this enum holds: the same variants
    /// with the same numbers, the same underlying type, closed alike: what a
    /// value of one crosses into a place of the other as, since a value crosses
    /// as the name of its variant.
    pub fn holds_the_values_of(&self, other: &ScopedEnum) -> bool {
        self.variants == other.variants
            && self.underlying == other.underlying
            && self.strict == other.strict
    }
}

/// A variant of an enum, as a size reads it: its declared name and its
/// declared number (`value=`, ADR 0047).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScopedVariant {
    pub name: String,
    pub value: i128,
}

/// A record, as a size reads it: the document it is (its identity), the name
/// that document gives itself, its fields in the schema's order, and the scope
/// its own document names types in.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ScopedRecord {
    pub identity: String,
    /// The document's `<scxml name>`, which a grammar of the record names it by.
    pub name: String,
    pub fields: Vec<(String, ValueType)>,
    pub scope: TypeScope,
    /// The fields a revision of the schema after its first added, by id
    /// (docs/adr/0044); empty for a schema of one revision.
    pub added: std::collections::BTreeMap<String, AddedField>,
    /// What a saved state names the record by and grows it through (docs/adr/0044,
    /// docs/adr/0112, D5): the schema's identity and revisions, whichever depth of a
    /// statechart's types it is held at.
    pub lineage: ScopedLineage,
    /// The most bytes the blobs of the references a field's own type names may
    /// hold, by field id (docs/adr/0153, D7); empty for a record none of whose
    /// fields names the record of a reference.
    pub blobs: std::collections::BTreeMap<String, BlobBound>,
}

/// The most bytes the blob a place's references name may hold (docs/adr/0153,
/// D7), as the build resolved it, and the name a build moves it by: a bound of
/// the place, beside its type, since the record of a reference is one document
/// wherever it stands ([`crate::forge::blob_ref`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BlobBound {
    pub max: u32,
    pub limit: String,
}

/// A record's identity and revisions as a saved state names them (docs/adr/0112,
/// D5): the event its schema declares, which names it whatever file it is read
/// from, its revision, the revision each field became optional at, and the
/// variants of the first revision of each enum a field is of, which a revision's
/// digest names.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ScopedLineage {
    /// The event the schema declares (`sce:event-name`).
    pub event: String,
    /// The schema's `sce:revision`, 1 when it declares none.
    pub revision: u32,
    /// Each field a revision widened from `T` to `optional<T>`
    /// (`sce:optional-since`), by id.
    pub optional_since: std::collections::BTreeMap<String, u32>,
    /// For each field of an enum, by id, the names of the variants the enum's
    /// first revision declares, in order of name.
    pub first_variants: std::collections::BTreeMap<String, Vec<String>>,
}

/// A field a revision of an event schema after its first added (docs/adr/0044):
/// the revision that added it, and its `sce:default` as the schema writes it.
/// A record written before that revision lacks the field, and a reader of it
/// takes the default in its place, the empty list for a list, which declares
/// none, and absence for an optional field that declares none (docs/SCE_ACCEPTED_SUBSET.md,
/// "An event schema that grows").
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AddedField {
    /// The revision that added it (`sce:since`), 2 or more.
    pub since: u32,
    /// Its `sce:default`, verbatim; `None` where it declares none.
    pub default: Option<String>,
}

/// A union, as a size reads it (docs/adr/0092, section 1.1): the document it
/// is (its identity), the name that document gives itself, the key its tag is
/// written under, the alias of its tag's enum, each case in the enum's
/// declaration order, and the scope its own document names the enum and the
/// cases' records in.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ScopedUnion {
    pub identity: String,
    /// The document's `<scxml name>`.
    pub name: String,
    /// The key the tag is written under, beside the case's fields.
    pub tag: String,
    /// The alias, in [`Self::scope`], of the enum the tag is a value of.
    pub tag_enum: String,
    /// One case per variant of the tag's enum, in the enum's declaration
    /// order.
    pub cases: Vec<ScopedCase>,
    pub scope: TypeScope,
}

/// A case of a [`ScopedUnion`]: the variant of the tag's enum it is for, by
/// its declared name and number, and the alias, in the union's scope, of the
/// record it holds, or `None` for an empty case, its tag alone.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScopedCase {
    pub variant: ScopedVariant,
    pub record: Option<String>,
}

impl ScopedUnion {
    /// What tells this union from every other ([`declaration_key`]).
    pub fn document_key(&self) -> &str {
        declaration_key(&self.identity, &self.name)
    }

    /// What tells this union from every other record and union, across the
    /// documents its cases are read in: its identity, or `alias` where none
    /// was read (a table of one set of aliases).
    fn key(&self, alias: &str) -> String {
        if self.identity.is_empty() {
            format!("{}{alias}", WrittenType::UNION_PREFIX)
        } else {
            self.identity.clone()
        }
    }
}

/// The enums, records and unions one document's aliases name, each record and
/// union with the scope of its own document: the environment a type of that
/// document is sized in ([`TypeEnv`]). A record's fields are read with its own
/// document's aliases, at every depth, so a record that names its enum `Level`
/// is sized by its enum whatever the document that holds the record calls it.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TypeScope {
    pub enums: std::collections::BTreeMap<String, ScopedEnum>,
    pub records: std::collections::BTreeMap<String, ScopedRecord>,
    pub unions: std::collections::BTreeMap<String, ScopedUnion>,
    /// The members of inductive documents the document imports, each by the
    /// alias of its import (docs/adr/0164, D1).
    pub members: std::collections::BTreeMap<String, ScopedMember>,
}

impl TypeEnv for TypeScope {
    fn record_fields(&self, alias: &str) -> Option<Vec<(String, ValueType)>> {
        self.records.get(alias).map(|r| r.fields.clone())
    }
    fn enum_type(&self, alias: &str) -> Option<&ScopedEnum> {
        self.enums.get(alias)
    }
    fn record_scope(&self, alias: &str) -> Option<&dyn TypeEnv> {
        self.records.get(alias).map(|r| &r.scope as &dyn TypeEnv)
    }
    fn record_added(&self, alias: &str) -> Option<&std::collections::BTreeMap<String, AddedField>> {
        self.records.get(alias).map(|r| &r.added)
    }
    fn record_key(&self, alias: &str) -> String {
        self.records
            .get(alias)
            .map_or_else(|| alias.to_string(), |r| r.identity.clone())
    }
    fn record_name(&self, alias: &str) -> String {
        self.records
            .get(alias)
            .map_or_else(|| alias.to_string(), |r| r.name.clone())
    }
    fn union_type(&self, alias: &str) -> Option<&ScopedUnion> {
        self.unions.get(alias)
    }
    fn member(&self, alias: &str) -> Option<&ScopedMember> {
        self.members.get(alias)
    }
}

/// Why a type has no size the build can compute.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SizeError {
    /// An alias no record or enum of the environment goes by.
    Unresolved { alias: String },
    /// A record that holds itself, directly or through other records: the
    /// aliases on the way, the first repeated at the end.
    ContainsItself { cycle: Vec<String> },
    /// A size past 2^64 - 1 bytes.
    Overflow,
    /// A map or a set, spelled `place`, which has no wire form yet
    /// (docs/adr/0108, D7): no number the build makes up stands for its size.
    NoWireForm { place: String },
    /// A type parameter of a generic document, spelled `place`: its size is
    /// each instance's, at its argument (docs/adr/0166, D5).
    Parameter { place: String },
    /// A use of a member of an inductive document, spelled `place`, whose
    /// bounds no term fits: its node bound below its member's least value, or
    /// its depth bound below its least depth, which the import refuses first
    /// (`inductive/bound-below-least-value`, docs/adr/0164, D3).
    NoValue { place: String },
}

/// Why a map or a set has no size and no grammar: its wire form is a decision
/// of its own (docs/adr/0108, D7 and its first open question).
fn no_wire_form(place: &str) -> String {
    format!(
        "`{place}` is a map or a set, which has no wire form yet (docs/adr/0108, D7): a payload \
         and a codec's entry hold none, and a record that holds one crosses no wire"
    )
}

impl fmt::Display for SizeError {
    /// The reason as a refusal states it.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unresolved { alias } => {
                write!(f, "`{alias}` names no record or enum the document imports")
            }
            Self::NoWireForm { place } => f.write_str(&no_wire_form(place)),
            Self::ContainsItself { cycle } => write!(
                f,
                "the record `{}` holds itself ({}), and has no largest value",
                cycle.first().map_or("", String::as_str),
                cycle.join(" -> ")
            ),
            Self::Overflow => write!(f, "it is past 2^64 - 1 bytes"),
            Self::Parameter { place } => write!(
                f,
                "`{place}` is a type parameter, whose size is each instance's at its argument \
                 (docs/adr/0166, D5)"
            ),
            Self::NoValue { place } => write!(
                f,
                "`{place}` has no value: its bounds are below the fewest nodes or levels a \
                 value of its member holds (docs/adr/0164, D3)"
            ),
        }
    }
}

/// The length of a CBOR head whose argument is `n` (RFC 8949 section 3): 1 below
/// 24, 2 below 2^8, 3 below 2^16, 5 below 2^32, 9 otherwise.
pub fn cbor_head_len(n: u64) -> u64 {
    match n {
        0..=23 => 1,
        24..=0xff => 2,
        0x100..=0xffff => 3,
        0x1_0000..=0xffff_ffff => 5,
        _ => 9,
    }
}

/// The length of the deterministic CBOR of the integer `n` (RFC 8949 sections
/// 3.1 and 4.2.1): major type 0 with the argument `n` when it is zero or more,
/// major type 1 with the argument `-1 - n` otherwise, each with its shortest
/// head. `None` when the argument is past 2^64 - 1, which no head holds.
pub fn cbor_integer_len(n: i128) -> Option<u64> {
    let argument = if n < 0 { -1 - n } else { n };
    u64::try_from(argument).ok().map(cbor_head_len)
}

/// The bytes `text` takes inside a JSON string: two for a quote, a backslash
/// and the five controls with a short escape, six for any other control
/// (`\u00XX`), and its UTF-8 bytes otherwise.
pub fn json_escaped_len(text: &str) -> u64 {
    text.chars()
        .map(|c| match c {
            '"' | '\\' | '\u{8}' | '\u{c}' | '\n' | '\r' | '\t' => 2,
            c if (c as u32) < 0x20 => 6,
            c => c.len_utf8() as u64,
        })
        .sum()
}

/// The sizes a type has, computed by one recursion.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Measure {
    /// `J(T)`: the largest JSON text of a value.
    Json,
    /// `C(T)`: the largest deterministic CBOR encoding of a value, a union
    /// written in the form given.
    Cbor(UnionForm),
}

/// How a CBOR encoding writes a union, the one row in which the signed form
/// and a CBOR codec's form of a value still differ in size. docs/adr/0101
/// section 2.5 amended the signed form to the codec's (docs/adr/0092, section
/// 5.3); its writer moves with docs/adr/0092 step 7, and the two rows become
/// one then.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum UnionForm {
    /// The tag's number under the tag's key, beside the case's fields: the
    /// signed form's row as docs/adr/0092 section 5.1 first gave it.
    TagBeside,
    /// A map of one entry, keyed by the case's variant name, whose value is
    /// the case's record or the empty map (docs/adr/0101, section 2.1): a CBOR
    /// codec's row (docs/adr/0101, section 4.1).
    OneEntry,
}

fn add(a: u64, b: u64) -> Result<u64, SizeError> {
    a.checked_add(b).ok_or(SizeError::Overflow)
}

fn mul(a: u64, b: u64) -> Result<u64, SizeError> {
    a.checked_mul(b).ok_or(SizeError::Overflow)
}

/// The value of `term`, a size, at this build's limits, refused past
/// 2^64 - 1 as [`add`] and [`mul`] refuse a sum and a product. Every atom of
/// a size is a limit or a length with its number at this build, so the term
/// has a value there.
pub(crate) fn bytes_at_build(term: &Term) -> Result<u64, SizeError> {
    term.at_build()
        .and_then(|bytes| u64::try_from(bytes).ok())
        .ok_or(SizeError::Overflow)
}

/// `term`, once its value at this build is a size ([`bytes_at_build`]): a
/// size past 2^64 - 1 is refused where it is formed, as a number computed part
/// by part is.
fn checked(term: Term) -> Result<Term, SizeError> {
    bytes_at_build(&term).map(|_| term)
}

/// `a + b` as a term, refused past 2^64 - 1 as [`add`] is.
fn add_terms(a: &Term, b: &Term) -> Result<Term, SizeError> {
    checked(a.plus(b))
}

/// `a * b` as a term, refused past 2^64 - 1 as [`mul`] is.
fn mul_terms(a: &Term, b: &Term) -> Result<Term, SizeError> {
    checked(a.times(b))
}

/// The number `n` as a term.
fn natural(n: u64) -> Term {
    Term::constant(u128::from(n))
}

/// `J` or `C` of a scalar.
fn scalar_size(t: &SceType, measure: Measure, env: &dyn TypeEnv) -> Result<u64, SizeError> {
    Ok(match (t, measure) {
        (SceType::Uint8, Measure::Json) => 3,
        (SceType::Uint16, Measure::Json) => 5,
        (SceType::Uint32, Measure::Json) => 10,
        (SceType::Int8, Measure::Json) => 4,
        (SceType::Int16, Measure::Json) => 6,
        (SceType::Int32, Measure::Json) => 11,
        // A 64-bit integer crosses as the quoted text of its digits.
        (SceType::Uint64 | SceType::Int64, Measure::Json) => 22,
        // A single crosses as the double it widens to, and a double is spelled
        // as ECMAScript's Number::toString spells it (ARCHITECTURE.md, "JSON
        // Number Text"): seventeen digits after `-0.00000`, which only the
        // decimal band from 1e-6 to 1e-5 reaches, are its longest spelling; a
        // spelling with an exponent is at most 24.
        (SceType::Float32 | SceType::Float64, Measure::Json) => 25,
        (SceType::Bool, Measure::Json) => 5,
        (SceType::Uint8 | SceType::Int8, Measure::Cbor(_)) => 2,
        (SceType::Uint16 | SceType::Int16, Measure::Cbor(_)) => 3,
        (SceType::Uint32 | SceType::Int32 | SceType::Float32, Measure::Cbor(_)) => 5,
        (SceType::Uint64 | SceType::Int64 | SceType::Float64, Measure::Cbor(_)) => 9,
        (SceType::Bool, Measure::Cbor(_)) => 1,
        (SceType::Enum(reference), _) => {
            let unresolved = || SizeError::Unresolved {
                alias: reference.alias.clone(),
            };
            let enumeration = env.enum_type(&reference.alias).ok_or_else(unresolved)?;
            match measure {
                Measure::Json => {
                    2 + enumeration
                        .variants
                        .iter()
                        .map(|v| json_escaped_len(&v.name))
                        .max()
                        .unwrap_or(0)
                }
                // A closed enum's value is one of its declared numbers, each
                // written with its shortest head (docs/adr/0086, section 9.2),
                // so the longest of those heads is its size.
                Measure::Cbor(_) if enumeration.strict => {
                    let mut longest: Option<u64> = None;
                    for variant in &enumeration.variants {
                        let len = cbor_integer_len(variant.value).ok_or(SizeError::Overflow)?;
                        longest = longest.max(Some(len));
                    }
                    // A closed enum with no variant holds no value: it was not
                    // read from its document, which declares at least one.
                    longest.ok_or_else(unresolved)?
                }
                // An open enum holds every number of its underlying type.
                Measure::Cbor(_) => {
                    if matches!(enumeration.underlying, SceType::Enum(_)) {
                        return Err(unresolved());
                    }
                    scalar_size(&enumeration.underlying, measure, env)?
                }
            }
        }
        // A `Scalar` never holds a text or a byte string; were one built so, it
        // is sized as the unbounded text it would be, which has no size.
        (SceType::String | SceType::Bytes, _) => return Err(SizeError::Overflow),
    })
}

/// The size of a value of `ty` at this build's limits: the value of
/// [`size_term`] there.
fn size(
    ty: &ValueType,
    measure: Measure,
    env: &dyn TypeEnv,
    records: &mut Vec<String>,
) -> Result<u64, SizeError> {
    bytes_at_build(&size_term(ty, measure, env, records)?)
}

/// The size of a value of `ty` as a term of the limits its bounds name
/// (docs/adr/0118, D2): a bound that names a limit is that limit, every other
/// bound a number, and the term's value at this build's limits is the size. A
/// size past 2^64 - 1 there is refused where it is formed, as the number
/// computed part by part was.
///
/// The largest encoding of a member of an inductive document is a dynamic
/// program over its node count (docs/adr/0164, D4), which no operation of the
/// term writes: it is a length of the term, named by the type as written and
/// valued at this build by that program, so the term names what it does not
/// follow and holds no number for it that every setting of the limits shares.
fn size_term(
    ty: &ValueType,
    measure: Measure,
    env: &dyn TypeEnv,
    records: &mut Vec<String>,
) -> Result<Term, SizeError> {
    match ty {
        ValueType::Scalar(t) => scalar_size(t, measure, env).map(natural),
        ValueType::Decimal(decimal) => Ok(natural(decimal.size(measure))),
        ValueType::Text { max } | ValueType::Regexp { max } | ValueType::Bytes { max } => {
            let b = max.term();
            match measure {
                Measure::Json => json_string_max_term(&b),
                Measure::Cbor(_) => add_terms(&b.cbor_head(), &b),
            }
        }
        // docs/adr/0163, "Amendment (2026-12-25)", A9: the wire's text of a
        // JSON object of no schema is its canonical text itself, and its CBOR
        // form that text as a text.
        ValueType::JsonObject(object) => {
            let b = object.bytes.term();
            match measure {
                Measure::Json => Ok(b),
                Measure::Cbor(_) => add_terms(&b.cbor_head(), &b),
            }
        }
        ValueType::Optional { elem } => {
            let inner = size_term(elem, measure, env, records)?;
            Ok(match measure {
                // `null`.
                Measure::Json => inner.max(&natural(4)),
                // `0xf6` as a list's element. A record's field or a codec's
                // entry left out where it is absent (docs/adr/0101, section
                // 2.1) is counted present, which is as large: every value
                // takes a byte at least.
                Measure::Cbor(_) => inner.max(&natural(1)),
            })
        }
        ValueType::List { elem, max } => {
            let b = max.term();
            let inner = size_term(elem, measure, env, records)?;
            let elements = mul_terms(&b, &inner)?;
            match measure {
                // The brackets, the elements and a comma between each two:
                // `2 + b * inner + (b - 1)` for a list of at least one, and 2
                // for one of none, written `1 + b * inner + max(b, 1)` so that
                // the term subtracts nothing.
                Measure::Json => {
                    add_terms(&add_terms(&natural(1), &elements)?, &b.max(&natural(1)))
                }
                Measure::Cbor(_) => add_terms(&b.cbor_head(), &elements),
            }
        }
        ValueType::Record { alias } => {
            let record_key = env.record_key(alias);
            if records.contains(&record_key) {
                let mut cycle = records.clone();
                cycle.push(record_key);
                return Err(SizeError::ContainsItself { cycle });
            }
            let fields = env
                .record_fields(alias)
                .ok_or_else(|| SizeError::Unresolved {
                    alias: alias.clone(),
                })?;
            // The record's fields name types by its own document's aliases.
            let inner = env.record_scope(alias).unwrap_or(env);
            records.push(record_key);
            let n = fields.len() as u64;
            let mut total = natural(match measure {
                // The braces and a comma between each two members.
                Measure::Json => 2 + n.saturating_sub(1),
                Measure::Cbor(_) => cbor_head_len(n),
            });
            for (id, field) in &fields {
                total = add_terms(
                    &add_terms(&total, &natural(member_key_size(id, measure)))?,
                    &size_term(field, measure, inner, records)?,
                )?;
            }
            records.pop();
            Ok(total)
        }
        // docs/adr/0092, section 5.1, and docs/adr/0101, section 4.1: the
        // largest case, each counted with its own variant's name, so the size
        // is tight.
        ValueType::Union { alias } => {
            let union = enter_union(alias, env, records)?;
            let mut largest = Term::zero();
            for case in &union.cases {
                largest = largest.max(&case_size(union, case, measure, records)?);
            }
            records.pop();
            Ok(largest)
        }
        ValueType::Map { .. } | ValueType::Set { .. } => Err(SizeError::NoWireForm {
            place: ty.to_string(),
        }),
        // docs/adr/0164, D4: the largest encoding of a term of at most its
        // bounds, by dynamic programming over its node count.
        ValueType::Inductive {
            alias,
            nodes,
            depth,
            ..
        } => node_bound::largest(
            ty,
            alias,
            nodes.max,
            depth.as_deref().map(|depth| depth.max),
            node_bound::Fold::Size(measure),
            env,
        )
        .map(|largest| {
            Term::atom(Atom::Size {
                of: ty.to_string(),
                bound: Some(largest),
                limit: None,
                over: None,
            })
        }),
        ValueType::Param { .. } => Err(SizeError::Parameter {
            place: ty.to_string(),
        }),
    }
}

/// The bytes the key of a record's member `id` takes: in JSON its quoted
/// name and its colon, in CBOR the text of its name.
fn member_key_size(id: &str, measure: Measure) -> u64 {
    match measure {
        Measure::Json => 2 + json_escaped_len(id) + 1,
        Measure::Cbor(_) => {
            let len = id.len() as u64;
            cbor_head_len(len) + len
        }
    }
}

/// The refusal of the longest pointer into a value of the member `alias`
/// names of an inductive document (docs/adr/0164, D2): every member lies on a
/// cycle of its document, and the fold of the pointer stops at a record met
/// again on its path, naming that cycle. The pointer is what a lift's refusal
/// names a place by (docs/adr/0087, section 2.4), and the lift of an
/// inductive type is a streaming reader of its own (D4), which states it. An
/// alias no inductive import gives is unresolved.
fn member_holds_itself(alias: &str, env: &dyn TypeEnv) -> SizeError {
    match env.member(alias) {
        Some(member) => SizeError::ContainsItself {
            cycle: member.cycle.clone(),
        },
        None => SizeError::Unresolved {
            alias: alias.to_string(),
        },
    }
}

/// `J` or `C` of the case `case` of `union` (docs/adr/0092, section 5.1): the
/// case's variant and the fields of the record the case holds, none for an
/// empty case.
///
/// - `J`: one object of the tag under its key, whose value is the variant's
///   quoted name, beside the fields: 2 + (`J(quoted t)` + 1 + 2 + the escaped
///   length of the variant's name) + Σ (`J(quoted id)` + 1 + `J(Tf)`) + m, a
///   comma between each two of the m + 1 members;
/// - `C`, the tag beside the fields ([`UnionForm::TagBeside`]): h(1 + m) +
///   `C(t)` + the head of the variant's declared number (as an enum's value is
///   signed, docs/adr/0086 section 9.2) + Σ (`C(id)` + `C(Tf)`);
/// - `C`, a map of one entry ([`UnionForm::OneEntry`], docs/adr/0101 section
///   4.1): h(1) + h(len nc) + len nc + h(m) + Σ (`C(id)` + `C(Tf)`), the case's
///   record an empty map, one byte, where it holds none.
fn case_size(
    union: &ScopedUnion,
    case: &ScopedCase,
    measure: Measure,
    records: &mut Vec<String>,
) -> Result<Term, SizeError> {
    let (fields, inner) = enter_case(union, case, records)?;
    let m = fields.len() as u64;
    let tag = union.tag.len() as u64;
    let head = match measure {
        // The braces, the quoted tag, its colon and the quoted variant name,
        // and a comma between each two members.
        Measure::Json => {
            2 + (2 + json_escaped_len(&union.tag) + 1 + 2 + json_escaped_len(&case.variant.name))
                + m
        }
        Measure::Cbor(UnionForm::TagBeside) => {
            let number = cbor_integer_len(case.variant.value).ok_or(SizeError::Overflow)?;
            add(cbor_head_len(1 + m) + cbor_head_len(tag) + tag, number)?
        }
        // The one entry's map head, its key the variant's name as a text, and
        // the head of the case's record as a map of its fields.
        Measure::Cbor(UnionForm::OneEntry) => {
            let name = case.variant.name.len() as u64;
            cbor_head_len(1) + cbor_head_len(name) + name + cbor_head_len(m)
        }
    };
    let mut total = natural(head);
    for (id, field) in &fields {
        total = add_terms(
            &add_terms(&total, &natural(member_key_size(id, measure)))?,
            &size_term(field, measure, inner, records)?,
        )?;
    }
    leave_case(case, records);
    Ok(total)
}

/// `J` of a text or a byte string of at most `bytes` bytes: every byte at its
/// worst escape, `\u00XX`, and the quotes (docs/adr/0086, section 2.1). What a
/// text whose bound an expression gives is measured by too
/// ([`crate::forge::text_bound`]).
pub fn json_string_max_len(bytes: u64) -> Result<u64, SizeError> {
    bytes_at_build(&json_string_max_term(&natural(bytes))?)
}

/// [`json_string_max_len`] of a text whose bound is the term `bytes`.
fn json_string_max_term(bytes: &Term) -> Result<Term, SizeError> {
    add_terms(&natural(2), &mul_terms(&natural(6), bytes)?)
}

/// `J(T)`: the length of the largest JSON text of a value of `ty`, as the wire
/// spells it (docs/adr/0086, section 2.1).
pub fn json_max_len(ty: &ValueType, env: &dyn TypeEnv) -> Result<u64, SizeError> {
    size(ty, Measure::Json, env, &mut Vec::new())
}

/// `C(T)`: the length of the largest deterministic CBOR encoding of a value of
/// `ty` (RFC 8949 section 4.2.1; docs/adr/0086, section 2.1), as the signed
/// form writes it: a union its tag beside its case's fields until docs/adr/0092
/// step 7 writes the amended form ([`UnionForm::TagBeside`]).
pub fn cbor_max_len(ty: &ValueType, env: &dyn TypeEnv) -> Result<u64, SizeError> {
    size(
        ty,
        Measure::Cbor(UnionForm::TagBeside),
        env,
        &mut Vec::new(),
    )
}

/// `C(T)` of a CBOR codec's entry (docs/adr/0101, section 4.1): the length of
/// the largest deterministic CBOR encoding of a value of `ty` as a codec writes
/// it, a union a map of one entry keyed by its case's variant name. Tight: a
/// value at its largest (every list full, every text at its bound, every number
/// at its longest head, every optional present, every union in its largest
/// case) encodes to exactly this many bytes (docs/adr/0101, section 4.2).
pub fn codec_cbor_max_len(ty: &ValueType, env: &dyn TypeEnv) -> Result<u64, SizeError> {
    size(ty, Measure::Cbor(UnionForm::OneEntry), env, &mut Vec::new())
}

/// [`codec_cbor_max_len`] as a term of the limits the type's bounds name
/// (docs/adr/0118, D2): its value at this build's limits is that length.
pub fn codec_cbor_max_term(ty: &ValueType, env: &dyn TypeEnv) -> Result<Term, SizeError> {
    size_term(ty, Measure::Cbor(UnionForm::OneEntry), env, &mut Vec::new())
}

/// `J` of a payload: the record of `fields`, as a schema's `DATA_MAX_LEN` is.
pub fn payload_json_max_len(
    fields: &[(String, ValueType)],
    env: &dyn TypeEnv,
) -> Result<u64, SizeError> {
    struct Payload<'a> {
        fields: &'a [(String, ValueType)],
        env: &'a dyn TypeEnv,
    }
    impl TypeEnv for Payload<'_> {
        fn record_fields(&self, alias: &str) -> Option<Vec<(String, ValueType)>> {
            if alias.is_empty() {
                Some(self.fields.to_vec())
            } else {
                self.env.record_fields(alias)
            }
        }
        fn enum_type(&self, alias: &str) -> Option<&ScopedEnum> {
            self.env.enum_type(alias)
        }
        fn record_scope(&self, alias: &str) -> Option<&dyn TypeEnv> {
            if alias.is_empty() {
                None
            } else {
                self.env.record_scope(alias)
            }
        }
        fn record_key(&self, alias: &str) -> String {
            self.env.record_key(alias)
        }
        fn record_name(&self, alias: &str) -> String {
            self.env.record_name(alias)
        }
        fn union_type(&self, alias: &str) -> Option<&ScopedUnion> {
            self.env.union_type(alias)
        }
        fn member(&self, alias: &str) -> Option<&ScopedMember> {
            self.env.member(alias)
        }
    }
    json_max_len(
        &ValueType::Record {
            alias: String::new(),
        },
        &Payload { fields, env },
    )
}

/// The cycle through which the record `alias` holds itself, directly or
/// through the records its fields name at any depth, or `None` when it does
/// not: the aliases on the way, `alias` first and last. A record whose alias the
/// environment does not resolve is no cycle here; its refusal is the import's.
pub fn contains_itself(alias: &str, env: &dyn TypeEnv) -> Option<Vec<String>> {
    // `path` holds each record on the way by its key ([`TypeEnv::record_key`]),
    // which tells two records apart across the documents their aliases are
    // read in, and by the alias the cycle is reported by.
    fn visit(
        alias: &str,
        env: &dyn TypeEnv,
        path: &mut Vec<(String, String)>,
    ) -> Option<Vec<String>> {
        let key = env.record_key(alias);
        if let Some(at) = path.iter().position(|(k, _)| *k == key) {
            let mut cycle: Vec<String> = path[at..].iter().map(|(_, a)| a.clone()).collect();
            cycle.push(alias.to_string());
            return Some(cycle);
        }
        let fields = env.record_fields(alias)?;
        // The record's fields name records by its own document's aliases.
        let scope = env.record_scope(alias).unwrap_or(env);
        path.push((key, alias.to_string()));
        for (_, ty) in &fields {
            for inner in ty.record_aliases() {
                if let Some(cycle) = visit(inner, scope, path) {
                    return Some(cycle);
                }
            }
            // A union holds the records of its cases, named by its own
            // document's aliases (docs/adr/0092, section 1.1, item 3).
            for union in ty.union_aliases() {
                let Some(held) = scope.union_type(union) else {
                    continue;
                };
                for record in held.cases.iter().filter_map(|c| c.record.as_deref()) {
                    if let Some(cycle) = visit(record, &held.scope, path) {
                        return Some(cycle);
                    }
                }
            }
        }
        path.pop();
        None
    }
    visit(alias, env, &mut Vec::new())
}

// ── The key of a map (docs/adr/0108, D1) ────────────────────────────────────

/// The refusal of the first map or set `ty` holds, outermost first, whose key
/// is no key (docs/adr/0108, D1), or `None`: what the reader of a type cannot
/// ask alone, whether every field of a record key is itself a key, through
/// every record a field names. A key no constructor makes one is refused here
/// too, as the reader refuses it ([`TypeRefusal::NotAKey`]).
///
/// A record's fields are read through `env`, in the record's own document's
/// scope. A record `env` does not resolve, and one met again inside itself,
/// is no refusal here: the first is its import's, the second
/// [`contains_itself`]'s.
pub fn map_key_refusal<B: BoundSlot>(ty: &TypeOf<B>, env: &dyn TypeEnv) -> Option<TypeRefusal> {
    own_map_key_refusal(ty, env).or_else(|| {
        // ... and the key of every map or set a record the type names holds,
        // through every record its fields name, by the same rule at every
        // depth (docs/adr/0108, D13 item 3).
        ty.record_aliases()
            .into_iter()
            .find_map(|alias| held_map_key_refusal(alias, env, &mut Vec::new()))
    })
}

/// [`map_key_refusal`] of the maps and sets `ty` itself holds, outermost
/// first, the records it names left unread.
fn own_map_key_refusal<B: BoundSlot>(ty: &TypeOf<B>, env: &dyn TypeEnv) -> Option<TypeRefusal> {
    let mut found = None;
    ty.walk(&mut |part| {
        if found.is_some() {
            return;
        }
        let Some(key) = part.map_key() else {
            return;
        };
        let why = match (not_a_key_by_constructor(key), key) {
            (Some(why), _) => Some(why),
            (None, TypeOf::Record { alias }) => record_not_a_key(alias, env, &mut Vec::new()),
            (None, _) => None,
        };
        if let Some(why) = why {
            found = Some(TypeRefusal::NotAKey {
                place: part.to_string(),
                key: key.to_string(),
                why,
            });
        }
    });
    found
}

/// The refusal of the first map or set a field of the record `alias` holds,
/// in the schema's order and through every record a field names, whose key is
/// no key (docs/adr/0108, D13 item 3), each read in its record's own scope.
/// `on_path` holds the key of each record on the way, so a record met again
/// inside itself ends the walk ([`contains_itself`] refuses it).
fn held_map_key_refusal(
    alias: &str,
    env: &dyn TypeEnv,
    on_path: &mut Vec<String>,
) -> Option<TypeRefusal> {
    let record = env.record_key(alias);
    if on_path.contains(&record) {
        return None;
    }
    let fields = env.record_fields(alias)?;
    let scope = env.record_scope(alias).unwrap_or(env);
    on_path.push(record);
    let mut found = None;
    for (_, field) in &fields {
        found = own_map_key_refusal(field, scope).or_else(|| {
            field
                .record_aliases()
                .into_iter()
                .find_map(|inner| held_map_key_refusal(inner, scope, on_path))
        });
        if found.is_some() {
            break;
        }
    }
    on_path.pop();
    found
}

/// A map or a set a record holds (docs/adr/0108, D13 item 2), as
/// [`record_held_map`] finds it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HeldMap {
    /// The path of the field that holds it from the record, through every
    /// record a field names (`hat.subs`).
    pub field: String,
    /// The map or the set, as the grammar spells it.
    pub place: String,
    /// Whether it stands where a record holds one: the type of a field, the
    /// field reached through the records fields name. `false` for one held
    /// inside another type of a field (a list's element, an optional value),
    /// which no record holds.
    pub held: bool,
}

impl HeldMap {
    /// The field and the map or the set it holds, as a refusal of a wire
    /// position names them (`subs: map<uint8, uint16>[2]`).
    pub fn wire_place(&self) -> String {
        format!("{}: {}", self.field, self.place)
    }
}

/// The first map or set the record `alias` holds at any depth, in the
/// schema's order, through every record its fields name and every record a
/// case of a union they name holds, each read in its own document's scope
/// (docs/adr/0108, D13 item 2); `None` for a record that holds none, and for
/// one `env` does not resolve. Such a record has no wire form: each position
/// a wire form holds refuses it by the map it names. A record met again
/// inside itself ends the walk ([`contains_itself`] refuses it).
pub fn record_held_map(alias: &str, env: &dyn TypeEnv) -> Option<HeldMap> {
    record_held_map_on(alias, env, &mut Vec::new())
}

/// The first map or set a record a case of the union `alias` holds, holds at
/// any depth ([`record_held_map`]), in the order of the cases; `None` for a
/// union none of whose cases holds one, and for one `env` does not resolve.
/// No union holds such a record (docs/adr/0108, D13 item 2), so what is found
/// never stands where it is held ([`HeldMap::held`]).
pub fn union_held_map(alias: &str, env: &dyn TypeEnv) -> Option<HeldMap> {
    union_held_map_on(alias, env, &mut Vec::new())
}

/// The first map or set a value of `ty` holds through a record or a union
/// it names, at any depth of the type and of what those hold
/// ([`record_held_map`], [`union_held_map`]), the records first; `None` for a
/// type that names none. What a position a wire form holds asks of its type
/// (docs/adr/0108, D13 item 2): a map or a set the type itself spells is the
/// reader's to refuse, where the type is read.
pub fn wire_held_map<B: BoundSlot>(ty: &TypeOf<B>, env: &dyn TypeEnv) -> Option<HeldMap> {
    ty.record_aliases()
        .into_iter()
        .find_map(|alias| record_held_map(alias, env))
        .or_else(|| {
            ty.union_aliases()
                .into_iter()
                .find_map(|alias| union_held_map(alias, env))
        })
}

fn union_held_map_on(alias: &str, env: &dyn TypeEnv, on_path: &mut Vec<String>) -> Option<HeldMap> {
    let union = env.union_type(alias)?;
    union
        .cases
        .iter()
        .filter_map(|case| case.record.as_deref())
        .find_map(|record| record_held_map_on(record, &union.scope, on_path))
        .map(|held| HeldMap {
            held: false,
            ..held
        })
}

fn record_held_map_on(
    alias: &str,
    env: &dyn TypeEnv,
    on_path: &mut Vec<String>,
) -> Option<HeldMap> {
    let record = env.record_key(alias);
    if on_path.contains(&record) {
        return None;
    }
    let fields = env.record_fields(alias)?;
    let scope = env.record_scope(alias).unwrap_or(env);
    on_path.push(record);
    let mut found = None;
    for (id, ty) in &fields {
        let below = |held: HeldMap| HeldMap {
            field: format!("{id}.{}", held.field),
            ..held
        };
        found = match ty {
            TypeOf::Map { .. } | TypeOf::Set { .. } => Some(HeldMap {
                field: id.clone(),
                place: ty.to_string(),
                held: true,
            }),
            TypeOf::Record { alias: inner } => record_held_map_on(inner, scope, on_path).map(below),
            other => other
                .keyed()
                .map(|keyed| HeldMap {
                    field: id.clone(),
                    place: keyed.to_string(),
                    held: false,
                })
                .or_else(|| {
                    other
                        .record_aliases()
                        .into_iter()
                        .find_map(|inner| record_held_map_on(inner, scope, on_path))
                        .or_else(|| {
                            other
                                .union_aliases()
                                .into_iter()
                                .find_map(|union| union_held_map_on(union, scope, on_path))
                        })
                        .map(|held| HeldMap {
                            held: false,
                            ..below(held)
                        })
                }),
        };
        if found.is_some() {
            break;
        }
    }
    on_path.pop();
    found
}

/// Why the record `alias` names is no key: its first field, in the schema's
/// order, that is none, through every record a field names, by its path from
/// this record (`peer.half`); `None` when every field is a key. `on_path`
/// holds the key of each record on the way ([`TypeEnv::record_key`]).
fn record_not_a_key(
    alias: &str,
    env: &dyn TypeEnv,
    on_path: &mut Vec<String>,
) -> Option<NotAKeyWhy> {
    let record = env.record_key(alias);
    if on_path.contains(&record) {
        return None;
    }
    let fields = env.record_fields(alias)?;
    // The record's fields name types by its own document's aliases.
    let scope = env.record_scope(alias).unwrap_or(env);
    on_path.push(record);
    let mut found = None;
    for (id, field) in &fields {
        let why = match (not_a_key_by_constructor(field), field) {
            (Some(why), _) => Some(NotAKeyWhy::Field {
                field: id.clone(),
                ty: field.to_string(),
                why: Box::new(why),
            }),
            (None, ValueType::Record { alias: inner }) => record_not_a_key(inner, scope, on_path)
                .map(|below| match below {
                    NotAKeyWhy::Field { field, ty, why } => NotAKeyWhy::Field {
                        field: format!("{id}.{field}"),
                        ty,
                        why,
                    },
                    other => other,
                }),
            (None, _) => None,
        };
        if why.is_some() {
            found = why;
            break;
        }
    }
    on_path.pop();
    found
}

// ── What a lift reads of a type (docs/adr/0087, section 2) ──────────────────
//
// Two folds beside the size calculus, by the same recursion and environment:
// the deepest container a value holds, which bounds what a `<sce:lift>` reads
// before it reads a container, and the longest strict RFC 6901 pointer to a
// place a value declares, which bounds the `path` of a refusal it keeps.

/// A record a fold enters: the fields the environment reads it as and the
/// environment those fields are read in, or the refusal of an alias no record
/// goes by and of a record that holds itself. `records` holds each record on
/// the way by its key ([`TypeEnv::record_key`]), which the caller pops.
pub(crate) type EnteredRecord<'e> = (Vec<(String, ValueType)>, &'e dyn TypeEnv);

pub(crate) fn enter_record<'e>(
    alias: &str,
    env: &'e dyn TypeEnv,
    records: &mut Vec<String>,
) -> Result<EnteredRecord<'e>, SizeError> {
    let key = env.record_key(alias);
    if records.contains(&key) {
        let mut cycle = records.clone();
        cycle.push(key);
        return Err(SizeError::ContainsItself { cycle });
    }
    let fields = env
        .record_fields(alias)
        .ok_or_else(|| SizeError::Unresolved {
            alias: alias.to_string(),
        })?;
    records.push(key);
    // The record's fields name types by its own document's aliases.
    Ok((fields, env.record_scope(alias).unwrap_or(env)))
}

/// A union a fold enters (docs/adr/0092, section 1.1): the union the
/// environment reads it as, or the refusal of an alias no union goes by, of a
/// union of no case, and of a union that holds itself through the records of
/// its cases. `records` holds each record and union on the way by its key,
/// which the caller pops.
pub(crate) fn enter_union<'e>(
    alias: &str,
    env: &'e dyn TypeEnv,
    records: &mut Vec<String>,
) -> Result<&'e ScopedUnion, SizeError> {
    let unresolved = || SizeError::Unresolved {
        alias: alias.to_string(),
    };
    let union = env.union_type(alias).ok_or_else(unresolved)?;
    // A union with no case holds no value: it was not read from its
    // document, which declares at least one.
    if union.cases.is_empty() {
        return Err(unresolved());
    }
    let key = union.key(alias);
    if records.contains(&key) {
        let mut cycle = records.clone();
        cycle.push(key);
        return Err(SizeError::ContainsItself { cycle });
    }
    records.push(key);
    Ok(union)
}

/// The fields of the record the case `case` of `union` holds, none for an
/// empty case, and the environment they are read in. `records` gains the
/// record's key where the case holds one, which [`leave_case`] pops.
fn enter_case<'e>(
    union: &'e ScopedUnion,
    case: &ScopedCase,
    records: &mut Vec<String>,
) -> Result<EnteredRecord<'e>, SizeError> {
    // The cases' records are named by the union's own document's aliases.
    let scope: &'e dyn TypeEnv = &union.scope;
    match &case.record {
        Some(record) => enter_record(record, scope, records),
        None => Ok((Vec::new(), scope)),
    }
}

/// Leave what [`enter_case`] entered.
fn leave_case(case: &ScopedCase, records: &mut Vec<String>) {
    if case.record.is_some() {
        records.pop();
    }
}

/// Which JSON form of a value [`depth_at`] counts the containers of.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Nested {
    /// The one a delivery carries, in which a map and a set have no form.
    Carried,
    /// The one a saved state holds, in which a map is an array of its entries,
    /// each an array of the key and its value, and a set an array of its keys
    /// (docs/adr/0108, D8).
    Saved,
    /// The one a delivery carries, each JSON object of no schema counted as no
    /// container: what the type's own constructors open. The part of a text such
    /// an object stands in is held to its own bound (docs/adr/0163, "Amendment
    /// (2026-12-25)", A4).
    Own,
}

fn depth_at(
    ty: &ValueType,
    form: Nested,
    env: &dyn TypeEnv,
    records: &mut Vec<String>,
) -> Result<u32, SizeError> {
    match ty {
        ValueType::Scalar(_)
        | ValueType::Text { .. }
        | ValueType::Regexp { .. }
        | ValueType::Bytes { .. }
        | ValueType::Decimal(_) => Ok(0),
        ValueType::JsonObject(object) => Ok(match form {
            Nested::Carried | Nested::Saved => object.depth.max,
            Nested::Own => 0,
        }),
        ValueType::Optional { elem } => depth_at(elem, form, env, records),
        ValueType::List { elem, .. } => Ok(depth_at(elem, form, env, records)?.saturating_add(1)),
        ValueType::Record { alias } => {
            let (fields, inner) = enter_record(alias, env, records)?;
            let mut deepest = 0u32;
            for (_, field) in &fields {
                deepest = deepest.max(depth_at(field, form, inner, records)?);
            }
            records.pop();
            Ok(deepest.saturating_add(1))
        }
        // docs/adr/0092, section 4.1, item 3: one level, as a record is, and
        // the deepest field of any case; the tag is a value of an enum, no
        // container.
        ValueType::Union { alias } => {
            let union = enter_union(alias, env, records)?;
            let mut deepest = 0u32;
            for case in &union.cases {
                let (fields, inner) = enter_case(union, case, records)?;
                for (_, field) in &fields {
                    deepest = deepest.max(depth_at(field, form, inner, records)?);
                }
                leave_case(case, records);
            }
            records.pop();
            Ok(deepest.saturating_add(1))
        }
        ValueType::Map { key, value, .. } if form == Nested::Saved => {
            let key = depth_at(key, form, env, records)?;
            let value = depth_at(value, form, env, records)?;
            Ok(key.max(value).saturating_add(2))
        }
        ValueType::Set { key, .. } if form == Nested::Saved => {
            Ok(depth_at(key, form, env, records)?.saturating_add(1))
        }
        // No lift reads a map: it has no wire form yet (docs/adr/0108, D7).
        ValueType::Map { .. } | ValueType::Set { .. } => Err(SizeError::NoWireForm {
            place: ty.to_string(),
        }),
        // docs/adr/0164, D4: the deepest nesting of a term of at most its
        // bounds, each node's own containers counted at its place.
        ValueType::Inductive {
            alias,
            nodes,
            depth,
            ..
        } => {
            let deepest = node_bound::largest(
                ty,
                alias,
                nodes.max,
                depth.as_deref().map(|depth| depth.max),
                node_bound::Fold::Depth,
                env,
            )?;
            u32::try_from(deepest).map_err(|_| SizeError::Overflow)
        }
        ValueType::Param { .. } => Err(SizeError::Parameter {
            place: ty.to_string(),
        }),
    }
}

/// `depth(T)`: how deep the deepest container a value of `ty` holds is, the
/// levels counted from 1 for the outermost: a record and a list each add a
/// level, an optional value none, and a number, a truth value, an enum, a text
/// and a byte string are no container (docs/adr/0087, section 2.1, item 4). A
/// lift of a record of `R` refuses a container opened deeper than `depth(R)`
/// before it reads it (`tooDeep`), so its work and its stack are bounded by the
/// type whatever the text holds.
pub fn container_depth(ty: &ValueType, env: &dyn TypeEnv) -> Result<u32, SizeError> {
    depth_at(ty, Nested::Carried, env, &mut Vec::new())
}

/// [`container_depth`] of a value of `ty` with each JSON object of no schema
/// counted as no container: the depth a lift holds a text to outside the parts
/// such an object stands in, each of which is held to its own
/// ([`json_object_places`]; docs/adr/0163, "Amendment (2026-12-25)", A4). The
/// same as [`container_depth`] for a type that holds none.
pub fn own_container_depth(ty: &ValueType, env: &dyn TypeEnv) -> Result<u32, SizeError> {
    depth_at(ty, Nested::Own, env, &mut Vec::new())
}

/// [`container_depth`] of a value of `ty` as a saved state holds it: a map and
/// a set have a form there, two levels and one around what they hold, and every
/// other type the one a delivery carries.
pub fn saved_depth(ty: &ValueType, env: &dyn TypeEnv) -> Result<u32, SizeError> {
    depth_at(ty, Nested::Saved, env, &mut Vec::new())
}

fn pointer_at(
    ty: &ValueType,
    env: &dyn TypeEnv,
    records: &mut Vec<String>,
) -> Result<(String, u64), SizeError> {
    match ty {
        ValueType::Scalar(_)
        | ValueType::Text { .. }
        | ValueType::Regexp { .. }
        | ValueType::Bytes { .. }
        | ValueType::Decimal(_) => Ok((String::new(), 0)),
        // No name below it is one the type declares, so a refusal names the
        // object, and a container inside it too deep is named as far as the
        // pointer's bound lets whole tokens stand (docs/adr/0087, section 2.4).
        ValueType::JsonObject(_) => Ok((String::new(), 0)),
        ValueType::Optional { elem } => pointer_at(elem, env, records),
        ValueType::List { elem, max } => {
            // A list of no element has no index to point at.
            let Some(last) = max.max.checked_sub(1) else {
                return Ok((String::new(), 0));
            };
            let (below, below_len) = pointer_at(elem, env, records)?;
            let token = last.to_string();
            let len = add(add(1, token.len() as u64)?, below_len)?;
            Ok((format!("/{token}{below}"), len))
        }
        ValueType::Record { alias } => {
            let (fields, inner) = enter_record(alias, env, records)?;
            let mut longest = (String::new(), 0u64);
            for (id, field) in &fields {
                let (below, below_len) = pointer_at(field, inner, records)?;
                let token = pointer_token(id);
                let len = add(add(1, token.len() as u64)?, below_len)?;
                if len > longest.1 {
                    longest = (format!("/{token}{below}"), len);
                }
            }
            records.pop();
            Ok(longest)
        }
        // docs/adr/0092, section 4.1, item 3: the union adds no level and no
        // key of its own, so a place it declares is its tag or a field of a
        // case, each one token below the union's pointer. The tag comes first,
        // as it stands first in each case's grammar.
        ValueType::Union { alias } => {
            let union = enter_union(alias, env, records)?;
            let tag = pointer_token(&union.tag);
            let mut longest = (format!("/{tag}"), add(1, tag.len() as u64)?);
            for case in &union.cases {
                let (fields, inner) = enter_case(union, case, records)?;
                for (id, field) in &fields {
                    let (below, below_len) = pointer_at(field, inner, records)?;
                    let token = pointer_token(id);
                    let len = add(add(1, token.len() as u64)?, below_len)?;
                    if len > longest.1 {
                        longest = (format!("/{token}{below}"), len);
                    }
                }
                leave_case(case, records);
            }
            records.pop();
            Ok(longest)
        }
        // No lift reads a map: it has no wire form yet (docs/adr/0108, D7).
        ValueType::Map { .. } | ValueType::Set { .. } => Err(SizeError::NoWireForm {
            place: ty.to_string(),
        }),
        ValueType::Inductive { alias, .. } => Err(member_holds_itself(alias, env)),
        ValueType::Param { .. } => Err(SizeError::Parameter {
            place: ty.to_string(),
        }),
    }
}

/// The longest strict RFC 6901 pointer to a place a value of `ty` declares,
/// with its length in bytes: `/` before each reference token, `~` written `~0`
/// and `/` written `~1`, a list's largest index for its elements, and the empty
/// pointer for a value that holds no place (docs/adr/0087, section 2.4). Every
/// refusal a lift keeps names a place its type declares, so no pointer it
/// writes is longer than this. Of two of one length, the first in the schema's
/// order.
pub fn longest_pointer(ty: &ValueType, env: &dyn TypeEnv) -> Result<(String, u64), SizeError> {
    pointer_at(ty, env, &mut Vec::new())
}

// ── The JSON binding of a value (docs/adr/0163, D8; docs/adr/0185, D3) ──────
//
// A fold beside `S(T)`, `G(T)` and `J(T)`, by the same structural recursion
// over the type and the same environment: the plan the one printer walks to
// write a value as its JSON text (docs/adr/0163, D6), which a reader of the
// same type joins. Each record's members stand in the order of the UTF-8
// bytes of their names (ARCHITECTURE.md, "JSON Object Key Order"): the order
// the printer writes them in, and the order a reader looks a key up in.

/// What one place of a value is written as in JSON.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum JsonSite {
    /// An integer of at most 32 bits, as its digits.
    Number,
    /// A 64-bit integer, as the quoted text of its digits.
    Digits,
    /// A `float32`, by its own shortest digits (docs/adr/0163, D9).
    Float32,
    /// A `float64`, by ECMAScript's notation (ARCHITECTURE.md, "JSON Number
    /// Text").
    Float64,
    /// `true` or `false`.
    Bool,
    /// A value of the enum `alias` names, as its variant's quoted name.
    Name { alias: String },
    /// A text, quoted and escaped.
    Text,
    /// A byte string, each byte the character of its number, quoted and
    /// escaped.
    Bytes,
    /// A decimal, as the quoted canonical text of its type (docs/adr/0162, D9).
    Decimal(DecimalType),
    /// An optional value: its element's text, or `null`.
    Optional(Box<JsonSite>),
    /// A list of at most `max` elements, each written at `elem`.
    List { elem: Box<JsonSite>, max: u32 },
    /// A record, one object of its members.
    Record(JsonRecord),
    /// A union, one object of its case's members, its tag among them.
    Union(JsonUnion),
}

/// A record's plan: the alias the type names it by, what tells it from every
/// other record ([`TypeEnv::record_key`]), and its members in print order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JsonRecord {
    pub alias: String,
    pub key: String,
    pub members: Vec<JsonMember>,
}

/// One member of an object: the key it is written under, and what stands
/// there.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JsonMember {
    pub name: String,
    pub slot: JsonSlot,
}

/// What a member of an object holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum JsonSlot {
    /// The field at `position` in its record's declared order, written at
    /// `site`.
    Field { position: usize, site: JsonSite },
    /// A union's tag, its case's variant name quoted (docs/adr/0092, section
    /// 5.1).
    Tag,
}

/// A union's plan: the alias the type names it by, what tells it from every
/// other record and union, the key its tag is written under, and its cases in
/// the declaration order of the tag's enum.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JsonUnion {
    pub alias: String,
    pub key: String,
    pub tag: String,
    pub cases: Vec<JsonCase>,
}

/// A case of a union: its variant's name, the alias in the union's scope of
/// the record it holds (`None` for an empty case), and the members its object
/// is written with, the tag among them, in print order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JsonCase {
    pub variant: String,
    pub record: Option<String>,
    pub members: Vec<JsonMember>,
}

/// The JSON binding of a type (docs/adr/0185, D3): the plan of its root, the
/// length of the largest text of a value (`J(T)`, which the plan's
/// `MAX_TEXT` is), how deep its deepest container is (as many steps as the
/// longest pointer a print walks holds), and the longest pointer to a float
/// place, `None` where no value of the type holds a float.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JsonBinding {
    pub root: JsonSite,
    pub max_text: u64,
    pub depth: u32,
    pub float_pointer: Option<String>,
}

/// Why a type has no JSON binding.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum JsonBindingError {
    /// The type has no size, which a print's bound is held to.
    Size(SizeError),
    /// A value of a member of an inductive document, spelled `place`: its
    /// text is written by a walk of its own (docs/adr/0164, D4), which no
    /// binding plan holds yet.
    Inductive { place: String },
    /// A JSON object of no schema, spelled `place`: no print of a value and no
    /// place of a text codec holds one (docs/adr/0163, "Amendment
    /// (2026-12-25)", A1).
    JsonObject { place: String },
}

impl From<SizeError> for JsonBindingError {
    fn from(error: SizeError) -> Self {
        Self::Size(error)
    }
}

impl fmt::Display for JsonBindingError {
    /// The reason as a refusal states it.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Size(error) => fmt::Display::fmt(error, f),
            Self::Inductive { place } => f.write_str(&inductive_unlowered(place)),
            Self::JsonObject { place } => f.write_str(&json_object_unlowered(place)),
        }
    }
}

impl JsonSite {
    /// The longest RFC 6901 pointer to a float place a value written at this
    /// site holds, `~` and `/` escaped and a list's largest index for its
    /// elements, or `None` where it holds none: what a refusal of a float that
    /// is not finite names, so no pointer a print writes is longer. Of two of
    /// one length, the first in print order.
    pub fn float_pointer(&self) -> Option<String> {
        match self {
            Self::Float32 | Self::Float64 => Some(String::new()),
            Self::Number
            | Self::Digits
            | Self::Bool
            | Self::Name { .. }
            | Self::Text
            | Self::Bytes
            | Self::Decimal(_) => None,
            Self::Optional(elem) => elem.float_pointer(),
            // A list of no element has no index to point at.
            Self::List { elem, max } => {
                let last = max.checked_sub(1)?;
                elem.float_pointer().map(|below| format!("/{last}{below}"))
            }
            Self::Record(record) => longest_float_member(&record.members),
            Self::Union(union) => {
                longest_float_member(union.cases.iter().flat_map(|case| &case.members))
            }
        }
    }
}

/// The longest pointer to a float place below one of `members`, the first of
/// two of one length.
fn longest_float_member<'m>(members: impl IntoIterator<Item = &'m JsonMember>) -> Option<String> {
    let mut longest: Option<String> = None;
    for member in members {
        let JsonSlot::Field { site, .. } = &member.slot else {
            continue;
        };
        let Some(below) = site.float_pointer() else {
            continue;
        };
        let pointer = format!("/{}{below}", pointer_token(&member.name));
        let longer = match &longest {
            Some(held) => pointer.len() > held.len(),
            None => true,
        };
        if longer {
            longest = Some(pointer);
        }
    }
    longest
}

/// The members of a record whose fields are `fields`, read in `env`, each at
/// its declared position, in declared order.
fn binding_members(
    fields: &[(String, ValueType)],
    env: &dyn TypeEnv,
    records: &mut Vec<String>,
) -> Result<Vec<JsonMember>, JsonBindingError> {
    let mut members = Vec::with_capacity(fields.len());
    for (position, (name, field)) in fields.iter().enumerate() {
        let site = binding_site(field, env, records)?;
        members.push(JsonMember {
            name: name.clone(),
            slot: JsonSlot::Field { position, site },
        });
    }
    Ok(members)
}

/// `members` in print order: the order of the UTF-8 bytes of their names.
fn in_print_order(mut members: Vec<JsonMember>) -> Vec<JsonMember> {
    members.sort_by(|a, b| a.name.as_bytes().cmp(b.name.as_bytes()));
    members
}

fn binding_site(
    ty: &ValueType,
    env: &dyn TypeEnv,
    records: &mut Vec<String>,
) -> Result<JsonSite, JsonBindingError> {
    Ok(match ty {
        ValueType::Scalar(t) => match t {
            SceType::Uint8
            | SceType::Uint16
            | SceType::Uint32
            | SceType::Int8
            | SceType::Int16
            | SceType::Int32 => JsonSite::Number,
            // A 64-bit integer crosses as the quoted text of its digits.
            SceType::Uint64 | SceType::Int64 => JsonSite::Digits,
            SceType::Float32 => JsonSite::Float32,
            SceType::Float64 => JsonSite::Float64,
            SceType::Bool => JsonSite::Bool,
            SceType::Enum(reference) => {
                if env.enum_type(&reference.alias).is_none() {
                    return Err(SizeError::Unresolved {
                        alias: reference.alias.clone(),
                    }
                    .into());
                }
                JsonSite::Name {
                    alias: reference.alias.clone(),
                }
            }
            // A `Scalar` never holds a text or a byte string; were one built
            // so, it is the unbounded text it would be, which has no size.
            SceType::String | SceType::Bytes => return Err(SizeError::Overflow.into()),
        },
        ValueType::Text { .. } | ValueType::Regexp { .. } => JsonSite::Text,
        ValueType::Bytes { .. } => JsonSite::Bytes,
        ValueType::Decimal(decimal) => JsonSite::Decimal(*decimal),
        ValueType::Optional { elem } => {
            JsonSite::Optional(Box::new(binding_site(elem, env, records)?))
        }
        ValueType::List { elem, max } => JsonSite::List {
            elem: Box::new(binding_site(elem, env, records)?),
            max: max.max,
        },
        ValueType::Record { alias } => {
            let key = env.record_key(alias);
            let (fields, inner) = enter_record(alias, env, records)?;
            let members = binding_members(&fields, inner, records)?;
            records.pop();
            JsonSite::Record(JsonRecord {
                alias: alias.clone(),
                key,
                members: in_print_order(members),
            })
        }
        // docs/adr/0092, section 5.1: one object per case, the tag under its
        // key beside the case's fields.
        ValueType::Union { alias } => {
            let union = enter_union(alias, env, records)?;
            let mut cases = Vec::with_capacity(union.cases.len());
            for case in &union.cases {
                let (fields, inner) = enter_case(union, case, records)?;
                let mut members = binding_members(&fields, inner, records)?;
                leave_case(case, records);
                members.push(JsonMember {
                    name: union.tag.clone(),
                    slot: JsonSlot::Tag,
                });
                cases.push(JsonCase {
                    variant: case.variant.name.clone(),
                    record: case.record.clone(),
                    members: in_print_order(members),
                });
            }
            records.pop();
            JsonSite::Union(JsonUnion {
                alias: alias.clone(),
                key: union.key(alias),
                tag: union.tag.clone(),
                cases,
            })
        }
        // No JSON text holds a map: it has no wire form yet (docs/adr/0108, D7).
        ValueType::Map { .. } | ValueType::Set { .. } => {
            return Err(SizeError::NoWireForm {
                place: ty.to_string(),
            }
            .into())
        }
        ValueType::Inductive { .. } => {
            return Err(JsonBindingError::Inductive {
                place: ty.to_string(),
            })
        }
        ValueType::JsonObject(_) => {
            return Err(JsonBindingError::JsonObject {
                place: ty.to_string(),
            })
        }
        ValueType::Param { .. } => {
            return Err(SizeError::Parameter {
                place: ty.to_string(),
            }
            .into())
        }
    })
}

/// The JSON binding of `ty` (docs/adr/0185, D3; docs/adr/0163, D8): the plan
/// one printer writes a value of it by, with `J(T)`, its container depth and
/// its longest pointer to a float place. One exhaustive match over the type,
/// beside `S(T)`, `G(T)` and `J(T)`, so a constructor the language gains has
/// a binding or a refusal before any printer meets it.
pub fn json_binding(ty: &ValueType, env: &dyn TypeEnv) -> Result<JsonBinding, JsonBindingError> {
    let root = binding_site(ty, env, &mut Vec::new())?;
    Ok(JsonBinding {
        max_text: json_max_len(ty, env)?,
        depth: container_depth(ty, env)?,
        float_pointer: root.float_pointer(),
        root,
    })
}

// ── The grammar of a value (docs/adr/0087, section 1) ───────────────────────
//
// Two folds beside the size calculus, by the same structural recursion over
// the type and the same environment: `S(T)`, the JSON Schema (2020-12,
// draft-bhutton-json-schema-01 and draft-bhutton-json-schema-validation-01) of
// a value, and `G(T)`, its GBNF grammar (the grammar format of llama.cpp,
// `grammars/README.md` of ggml-org/llama.cpp and its parser
// `src/llama-grammar.cpp`, read at commit acecd56032dd of 2026-09-12). Each is
// one exhaustive match with an arm per constructor. Both state one spelling of
// each value: a record with every key and no other, its keys in the order the
// record's document declares them (a decoder held to either form writes them
// in the order it states, docs/adr/0087 section 1.1 item 2, where SCE's
// writers order them ascending, ARCHITECTURE.md "JSON Object Key Order"), a
// 64-bit integer as the quoted text of its digits, no whitespace outside a
// text. A reader accepts more, keys in any order among it; a text in the
// language of either is one it accepts.

/// Why a type has no grammar the build can write.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GrammarError {
    /// An alias no record, enum or union of the environment goes by, or a
    /// union of no case.
    Unresolved { alias: String },
    /// A record or a union that holds itself, directly or through other
    /// records and the records of its cases: the keys on the way, the first
    /// repeated at the end.
    ContainsItself { cycle: Vec<String> },
    /// A `Scalar` built over a text or a byte string, whose bound is not part
    /// of it: the reader of a type never builds one.
    Unbounded { constructor: String },
    /// An enum whose set of variants is open (`sce:strict-variants="false"`):
    /// a value of it may be a number no declared name spells, and a grammar
    /// spells a value of an enum by its name.
    OpenEnum { alias: String },
    /// Two records or unions of different documents under one document name,
    /// which a JSON Schema's `$defs` would name alike.
    SharedName { name: String },
    /// A map or a set, spelled `place`, which has no wire form yet
    /// (docs/adr/0108, D7), and so no grammar.
    NoWireForm { place: String },
    /// A type parameter of a generic document, spelled `place`: its grammar
    /// is each instance's, at its argument (docs/adr/0166, D5).
    Parameter { place: String },
    /// A value of a member of an inductive document, spelled `place`, in a
    /// GBNF grammar (docs/adr/0164, D4): a grammar states a node count only by
    /// unfolding the type into rules for each count, and one that recurses
    /// would let a model write a term past its bound, which the lift refuses.
    NoExactGrammar { place: String },
    /// A JSON object of no schema, spelled `place`, in a GBNF grammar
    /// (docs/adr/0163, "Amendment (2026-12-25)", A5): a grammar counts neither
    /// the members nor the bytes of a value nested in another.
    JsonObjectUncounted { place: String },
}

impl fmt::Display for GrammarError {
    /// The reason as a refusal states it.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            // The two a size refuses for are stated as the size states them.
            Self::Unresolved { alias } => fmt::Display::fmt(
                &SizeError::Unresolved {
                    alias: alias.clone(),
                },
                f,
            ),
            Self::ContainsItself { cycle } => fmt::Display::fmt(
                &SizeError::ContainsItself {
                    cycle: cycle.clone(),
                },
                f,
            ),
            Self::Unbounded { constructor } => write!(
                f,
                "a `{constructor}` with no bound has no largest value, and no grammar"
            ),
            Self::OpenEnum { alias } => write!(
                f,
                "the enum `{alias}` is open (`sce:strict-variants=\"false\"`): a value of it may \
                 be a number no name spells, and a grammar spells a value of an enum by its name"
            ),
            Self::SharedName { name } => write!(
                f,
                "two records or unions of different documents are named `{name}`, which the \
                 schema's `$defs` would name alike"
            ),
            Self::NoWireForm { place } => f.write_str(&no_wire_form(place)),
            // A size states it the same way.
            Self::Parameter { place } => fmt::Display::fmt(
                &SizeError::Parameter {
                    place: place.clone(),
                },
                f,
            ),
            Self::NoExactGrammar { place } => write!(
                f,
                "`{place}` is a value of a member of an inductive document, whose node bound a \
                 GBNF grammar states only by unfolding the type into rules for each count of \
                 nodes, and a grammar that recurses would let a model write a value past it \
                 (docs/adr/0164, D4)"
            ),
            Self::JsonObjectUncounted { place } => write!(
                f,
                "`{place}` is a JSON object of no schema, and a GBNF grammar counts neither the \
                 members nor the bytes of a value nested in another, so one that recurses would \
                 let a model write a value past its bounds ({JSON_OBJECT}, A5)"
            ),
        }
    }
}

/// A record as a fold of a grammar meets it.
struct GrammarRecord<'e> {
    /// What tells it from every other record ([`TypeEnv::record_key`]).
    key: String,
    /// Its document's name ([`TypeEnv::record_name`]).
    name: String,
    fields: Vec<(String, ValueType)>,
    /// The environment its fields are read in: its own document's.
    scope: &'e dyn TypeEnv,
}

/// The record `alias` names, or why a fold cannot descend into it. `on_path`
/// holds the key of each record the fold is inside, so a record met again
/// holds itself.
fn grammar_record<'e>(
    alias: &str,
    env: &'e dyn TypeEnv,
    on_path: &[String],
) -> Result<GrammarRecord<'e>, GrammarError> {
    let key = env.record_key(alias);
    if on_path.contains(&key) {
        let mut cycle = on_path.to_vec();
        cycle.push(key);
        return Err(GrammarError::ContainsItself { cycle });
    }
    let fields = env
        .record_fields(alias)
        .ok_or_else(|| GrammarError::Unresolved {
            alias: alias.to_string(),
        })?;
    Ok(GrammarRecord {
        key,
        name: env.record_name(alias),
        fields,
        scope: env.record_scope(alias).unwrap_or(env),
    })
}

/// The union `alias` names, with a case, or why a fold cannot descend into it
/// (docs/adr/0092, section 3.1): an alias no union goes by, a union of no
/// case, which was not read from its document, and a union met again inside
/// itself. `on_path` holds the key of each record and union the fold is
/// inside.
fn grammar_union<'e>(
    alias: &str,
    env: &'e dyn TypeEnv,
    on_path: &[String],
) -> Result<&'e ScopedUnion, GrammarError> {
    let unresolved = || GrammarError::Unresolved {
        alias: alias.to_string(),
    };
    let union = env.union_type(alias).ok_or_else(unresolved)?;
    if union.cases.is_empty() {
        return Err(unresolved());
    }
    tag_closed(union)?;
    let key = union.key(alias);
    if on_path.contains(&key) {
        let mut cycle = on_path.to_vec();
        cycle.push(key);
        return Err(GrammarError::ContainsItself { cycle });
    }
    Ok(union)
}

/// The keys a fold of the union `union`, as the whole of a schema, starts
/// inside: the union's own, so a case that holds the union again holds
/// itself; or the refusal of a union of no case and of an open tag, as
/// [`grammar_union`] refuses them.
fn whole_union(union: &ScopedUnion) -> Result<Vec<String>, GrammarError> {
    if union.cases.is_empty() {
        return Err(GrammarError::Unresolved {
            alias: union.name.clone(),
        });
    }
    tag_closed(union)?;
    Ok(vec![union.key(&union.name)])
}

/// The refusal of a union whose tag is a value of an open enum, as an enum
/// value's grammar refuses one ([`GrammarError::OpenEnum`]): a number no
/// variant names would be a value with no case, which the import refuses
/// first (`crate::forge::union_check`).
fn tag_closed(union: &ScopedUnion) -> Result<(), GrammarError> {
    match union.scope.enum_type(&union.tag_enum) {
        Some(tag) if !tag.strict => Err(GrammarError::OpenEnum {
            alias: union.tag_enum.clone(),
        }),
        _ => Ok(()),
    }
}

/// What `fold` makes of each case of `union`, in its tag enum's declaration
/// order: `fold` is given the case, the fields of the record it holds (none
/// for an empty case) and the scope they are read in, the union's own
/// document's for the record's alias and the record's own for its fields,
/// with the record's key on `on_path` while it runs.
fn fold_cases<T, F>(
    union: &ScopedUnion,
    on_path: &mut Vec<String>,
    mut fold: F,
) -> Result<Vec<T>, GrammarError>
where
    F: FnMut(
        &ScopedCase,
        &[(String, ValueType)],
        &dyn TypeEnv,
        &mut Vec<String>,
    ) -> Result<T, GrammarError>,
{
    let scope: &dyn TypeEnv = &union.scope;
    let empty: &[(String, ValueType)] = &[];
    let mut folded = Vec::with_capacity(union.cases.len());
    for case in &union.cases {
        folded.push(match &case.record {
            None => fold(case, empty, scope, on_path)?,
            Some(alias) => {
                let record = grammar_record(alias, scope, on_path)?;
                on_path.push(record.key);
                let one = fold(case, &record.fields, record.scope, on_path)?;
                on_path.pop();
                one
            }
        });
    }
    Ok(folded)
}

/// The enum `reference` names, closed and with a variant, or why a grammar
/// cannot spell a value of it.
fn closed_enum<'e>(
    reference: &crate::forge::model::EnumRef,
    env: &'e dyn TypeEnv,
) -> Result<&'e ScopedEnum, GrammarError> {
    let alias = reference.alias.as_str();
    let unresolved = || GrammarError::Unresolved {
        alias: alias.to_string(),
    };
    let enumeration = env.enum_type(alias).ok_or_else(unresolved)?;
    if !enumeration.strict {
        return Err(GrammarError::OpenEnum {
            alias: alias.to_string(),
        });
    }
    // A closed enum with no variant holds no value: it was not read from its
    // document, which declares at least one.
    if enumeration.variants.is_empty() {
        return Err(unresolved());
    }
    Ok(enumeration)
}

/// The least and the greatest value of a fixed-width integer type.
fn integer_bounds(t: &SceType) -> (i128, i128) {
    t.int_value_range()
        .expect("a fixed-width integer type has a range")
}

/// `text` as a JSON string, as every writer of SCE spells it (ARCHITECTURE.md,
/// "JSON Text"): `"` and `\` escaped, the five short escapes, every other
/// control character as `\u00xx` in lowercase hex, everything else as it is.
fn json_quoted(text: &str) -> String {
    serde_json::to_string(text).expect("a text is a JSON string")
}

/// One alternative of the decimal spelling of a range of whole numbers: the
/// digits `prefix`, one digit from `first` to `last`, then from `free.0` to
/// `free.1` digits of any value.
#[derive(Debug, Clone, PartialEq, Eq)]
struct DigitRun {
    prefix: String,
    first: u8,
    last: u8,
    free: (usize, usize),
}

/// The decimal spellings, with no leading zero, of exactly the numbers from 0
/// (from 1 when `zero` is false) to `hi`, by the standard decomposition of a
/// range into digit-prefix alternatives: `0`; every number with fewer digits
/// than `hi`; then, for each digit of `hi`, the numbers that agree with `hi`
/// before it and are below it there, the last digit up to `hi`'s own.
fn digit_runs(zero: bool, hi: u128) -> Vec<DigitRun> {
    let text = hi.to_string();
    let digits: Vec<u8> = text.bytes().map(|b| b - b'0').collect();
    let n = digits.len();
    let mut runs = Vec::new();
    if zero {
        runs.push(DigitRun {
            prefix: String::new(),
            first: 0,
            last: 0,
            free: (0, 0),
        });
    }
    if n >= 2 {
        runs.push(DigitRun {
            prefix: String::new(),
            first: 1,
            last: 9,
            free: (0, n - 2),
        });
    }
    for (at, &digit) in digits.iter().enumerate() {
        let first = u8::from(at == 0);
        let last = if at + 1 == n {
            digit
        } else {
            match digit.checked_sub(1) {
                Some(below) => below,
                None => continue,
            }
        };
        if first > last {
            continue;
        }
        let rest = n - 1 - at;
        runs.push(DigitRun {
            prefix: text[..at].to_string(),
            first,
            last,
            free: (rest, rest),
        });
    }
    runs
}

/// From `from` to `to` digits of any value, as GBNF and a regular expression
/// both spell the repetition; `None` for none.
fn free_digits((from, to): (usize, usize)) -> Option<String> {
    match (from, to) {
        (0, 0) => None,
        (1, 1) => Some("[0-9]".to_string()),
        (from, to) if from == to => Some(format!("[0-9]{{{from}}}")),
        (from, to) => Some(format!("[0-9]{{{from},{to}}}")),
    }
}

/// A digit run as GBNF: a literal of its fixed digits, then its classes.
fn gbnf_run(run: &DigitRun) -> String {
    let mut literal = run.prefix.clone();
    if run.first == run.last {
        literal.push(char::from(b'0' + run.first));
    }
    let mut parts = Vec::new();
    if !literal.is_empty() {
        parts.push(format!("\"{literal}\""));
    }
    if run.first != run.last {
        parts.push(format!("[{}-{}]", run.first, run.last));
    }
    parts.extend(free_digits(run.free));
    parts.join(" ")
}

/// A digit run as a regular expression.
fn regex_run(run: &DigitRun) -> String {
    let mut out = run.prefix.clone();
    if run.first == run.last {
        out.push(char::from(b'0' + run.first));
    } else {
        out.push_str(&format!("[{}-{}]", run.first, run.last));
    }
    out.extend(free_digits(run.free));
    out
}

/// The GBNF alternatives of exactly the integers `lo..=hi`, `lo` zero or
/// below and `hi` zero or above: `-` before the magnitude of a negative one.
fn gbnf_range(lo: i128, hi: i128) -> String {
    let positive: Vec<String> = digit_runs(true, hi.unsigned_abs())
        .iter()
        .map(gbnf_run)
        .collect();
    if lo < 0 {
        let negative: Vec<String> = digit_runs(false, lo.unsigned_abs())
            .iter()
            .map(gbnf_run)
            .collect();
        format!(
            "\"-\" ( {} ) | {}",
            negative.join(" | "),
            positive.join(" | ")
        )
    } else {
        positive.join(" | ")
    }
}

/// The digits before the point of every value of `decimal` whose magnitude is
/// one or more, with no leading zero: one digit run, since they are as many as
/// the type has. `None` where it has none.
fn decimal_whole(decimal: DecimalType) -> Option<DigitRun> {
    let digits = usize::from(decimal.precision() - decimal.scale());
    Some(DigitRun {
        prefix: String::new(),
        first: 1,
        last: 9,
        free: (0, digits.checked_sub(1)?),
    })
}

/// The `scale` digits after the point of every value but zero whose integer
/// part is zero, one digit run for each position of the first digit that is not
/// zero, the last position first (docs/adr/0162, D9).
fn decimal_fractions(scale: usize) -> impl Iterator<Item = DigitRun> {
    (0..scale).map(move |after| DigitRun {
        prefix: "0".repeat(scale - 1 - after),
        first: 1,
        last: 9,
        free: (after, after),
    })
}

/// The GBNF alternatives of exactly the canonical texts of `decimal`
/// (docs/adr/0162, D9): zero at its one spelling, which has no sign, then,
/// each after an optional `-`, the values below one and the values of one or
/// more.
fn gbnf_decimal(decimal: DecimalType) -> String {
    let scale = usize::from(decimal.scale());
    let whole = decimal_whole(decimal).map(|run| format!("\"-\"? {}", gbnf_run(&run)));
    let mut alternatives = Vec::new();
    if scale == 0 {
        alternatives.push("\"0\"".to_string());
        alternatives.extend(whole);
    } else {
        let fractions: Vec<String> = decimal_fractions(scale).map(|run| gbnf_run(&run)).collect();
        alternatives.push(format!("\"0.{}\"", "0".repeat(scale)));
        alternatives.push(format!("\"-\"? \"0.\" ( {} )", fractions.join(" | ")));
        let fraction = free_digits((scale, scale)).unwrap_or_default();
        alternatives.extend(whole.map(|whole| format!("{whole} \".\" {fraction}")));
    }
    alternatives.join(" | ")
}

/// The regular expression (ECMA-262, anchored) of exactly the canonical texts
/// of `decimal`, by the same decomposition as [`gbnf_decimal`].
fn regex_decimal(decimal: DecimalType) -> String {
    let scale = usize::from(decimal.scale());
    let whole = decimal_whole(decimal).map(|run| format!("-?{}", regex_run(&run)));
    let mut alternatives = Vec::new();
    if scale == 0 {
        alternatives.push("0".to_string());
        alternatives.extend(whole);
    } else {
        let fractions: Vec<String> = decimal_fractions(scale)
            .map(|run| regex_run(&run))
            .collect();
        alternatives.push(format!("0\\.{}", "0".repeat(scale)));
        alternatives.push(format!("-?0\\.({})", fractions.join("|")));
        let fraction = free_digits((scale, scale)).unwrap_or_default();
        alternatives.extend(whole.map(|whole| format!("{whole}\\.{fraction}")));
    }
    format!("^({})$", alternatives.join("|"))
}

/// The regular expression (ECMA-262, anchored) of exactly the integers
/// `lo..=hi`, by the same decomposition as [`gbnf_range`].
fn regex_range(lo: i128, hi: i128) -> String {
    let mut alternatives = Vec::new();
    if lo < 0 {
        let negative: Vec<String> = digit_runs(false, lo.unsigned_abs())
            .iter()
            .map(regex_run)
            .collect();
        alternatives.push(format!("-({})", negative.join("|")));
    }
    alternatives.extend(digit_runs(true, hi.unsigned_abs()).iter().map(regex_run));
    format!("^({})$", alternatives.join("|"))
}

/// A keyword of the subset of JSON Schema 2020-12 a payload schema is written
/// in (`schemas/sce-payload-schema.v1.schema.json`), declared in the one order
/// every schema object writes its keywords in, whatever order a fold puts them
/// in: what names the schema (`$schema`, `$id`, the source hash), what it says
/// of itself, the form of a value (`$ref`, `type`, `const`, `enum`, `anyOf`,
/// `oneOf`), its bounds, each annotation beside the keyword it qualifies, then
/// a record's keys and the definitions the schema gathered. It is the order of
/// the example of docs/adr/0087, section 1.1, item 4, and it makes the text of
/// a schema one text. `const` (a union case's tag) stands before `enum` and
/// `oneOf` (a union's cases) after `anyOf` (docs/adr/0092, section 3.1, item
/// 2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Keyword {
    Schema,
    Id,
    SourceHash,
    Description,
    Ref,
    Type,
    Const,
    Enum,
    AnyOf,
    OneOf,
    Minimum,
    Maximum,
    MaxLength,
    MaxBytes,
    MaxNodes,
    MaxDepth,
    MaxMembers,
    Pattern,
    Items,
    MinItems,
    MaxItems,
    Properties,
    Required,
    AdditionalProperties,
    Defs,
}

impl Keyword {
    /// The keyword as a schema spells it.
    pub fn name(self) -> &'static str {
        match self {
            Keyword::Schema => "$schema",
            Keyword::Id => "$id",
            Keyword::SourceHash => "x-sce-source-hash",
            Keyword::Description => "description",
            Keyword::Ref => "$ref",
            Keyword::Type => "type",
            Keyword::Const => "const",
            Keyword::Enum => "enum",
            Keyword::AnyOf => "anyOf",
            Keyword::OneOf => "oneOf",
            Keyword::Minimum => "minimum",
            Keyword::Maximum => "maximum",
            Keyword::MaxLength => "maxLength",
            Keyword::MaxBytes => "x-sce-max-bytes",
            Keyword::MaxNodes => "x-sce-max-nodes",
            Keyword::MaxDepth => "x-sce-max-depth",
            Keyword::MaxMembers => "x-sce-max-members",
            Keyword::Pattern => "pattern",
            Keyword::Items => "items",
            Keyword::MinItems => "minItems",
            Keyword::MaxItems => "maxItems",
            Keyword::Properties => "properties",
            Keyword::Required => "required",
            Keyword::AdditionalProperties => "additionalProperties",
            Keyword::Defs => "$defs",
        }
    }
}

/// What a payload schema holds under a keyword.
#[derive(Debug, Clone, PartialEq)]
pub enum SchemaNode {
    /// A value that holds no schema: a text, a number, a truth value, or a
    /// list of texts (`const`, `enum`, `required`).
    Value(serde_json::Value),
    /// One schema (`items`).
    Schema(SchemaObject),
    /// Schemas in order (`anyOf`, `oneOf`).
    Schemas(Vec<SchemaObject>),
    /// Schemas by name (`properties`, `$defs`), written in the order they
    /// were put in: a record's keys in the order its document declares them,
    /// a union case's tag before them.
    Named(Vec<(String, SchemaObject)>),
}

impl SchemaNode {
    /// `value`, a value that holds no schema.
    pub fn value(value: impl Into<serde_json::Value>) -> Self {
        Self::Value(value.into())
    }

    fn write(&self, out: &mut String) {
        match self {
            Self::Value(value) => out.push_str(&value.to_string()),
            Self::Schema(schema) => schema.write(out),
            Self::Schemas(schemas) => {
                out.push('[');
                for (at, schema) in schemas.iter().enumerate() {
                    if at > 0 {
                        out.push(',');
                    }
                    schema.write(out);
                }
                out.push(']');
            }
            Self::Named(members) => {
                out.push('{');
                for (at, (name, schema)) in members.iter().enumerate() {
                    if at > 0 {
                        out.push(',');
                    }
                    out.push_str(&json_quoted(name));
                    out.push(':');
                    schema.write(out);
                }
                out.push('}');
            }
        }
    }
}

/// A JSON Schema of the subset a payload schema is written in: an object of
/// keywords, held and written in the order of [`Keyword`].
///
/// JSON Schema calls the order of an object's members insignificant, and a
/// validator reads it so; a decoder held to a schema does not. llguidance,
/// XGrammar and Outlines write an object's properties in the order the schema
/// states them, so the order a schema is written in is the order a model held
/// to it answers in, and a record's keys are stated in the order its document
/// declares them (docs/adr/0087, section 1.1, item 2).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SchemaObject {
    keywords: std::collections::BTreeMap<Keyword, SchemaNode>,
}

impl SchemaObject {
    /// The schema whose `type` is `name`.
    pub fn typed(name: &str) -> Self {
        Self::default().with(Keyword::Type, SchemaNode::value(name))
    }

    /// This schema with `node` under `keyword`, in place of what it held there.
    pub fn with(mut self, keyword: Keyword, node: SchemaNode) -> Self {
        self.insert(keyword, node);
        self
    }

    /// Put `node` under `keyword`, in place of what the schema held there.
    pub fn insert(&mut self, keyword: Keyword, node: SchemaNode) {
        self.keywords.insert(keyword, node);
    }

    /// The schema as compact JSON text, ASCII (every other character
    /// escaped): its keywords in the order of [`Keyword`] at every depth, the
    /// members of `properties` and `$defs` in the order they were put in.
    pub fn text(&self) -> String {
        let mut out = String::new();
        self.write(&mut out);
        ascii_only(&out, EscapeForm::Json)
    }

    fn write(&self, out: &mut String) {
        out.push('{');
        for (at, (keyword, node)) in self.keywords.iter().enumerate() {
            if at > 0 {
                out.push(',');
            }
            out.push_str(&json_quoted(keyword.name()));
            out.push(':');
            node.write(out);
        }
        out.push('}');
    }
}

/// The definitions a JSON Schema of a type gathers as its fold walks it: each
/// record and each union the type holds, once, under its document's name.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SchemaDefs {
    /// Each definition by its name, with the key of the record or union it
    /// defines.
    defs: std::collections::BTreeMap<String, (String, SchemaObject)>,
}

impl SchemaDefs {
    /// What the schema holds under `$defs`, each definition by its name in
    /// ascending order, or `None` when the type holds no record.
    pub fn into_node(self) -> Option<SchemaNode> {
        if self.defs.is_empty() {
            return None;
        }
        Some(SchemaNode::Named(
            self.defs
                .into_iter()
                .map(|(name, (_, schema))| (name, schema))
                .collect(),
        ))
    }
}

/// The form a code point is escaped in: JSON's (`\uxxxx`, a UTF-16 pair past
/// U+FFFF; also the escape of an ECMA-262 regular expression) or GBNF's
/// (`\xhh` below U+0080, `\uxxxx`, then `\Uxxxxxxxx`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum EscapeForm {
    Json,
    Gbnf,
}

/// `c` as an escape of `form`, its hex in lowercase: the one spelling both
/// forms give a code point that is not ASCII, and the bounds of every class
/// they write, so the texts are ASCII whatever a document names.
fn escaped(c: char, form: EscapeForm) -> String {
    let n = u32::from(c);
    match form {
        EscapeForm::Gbnf if n < 0x80 => format!("\\x{n:02x}"),
        EscapeForm::Json | EscapeForm::Gbnf if n <= 0xffff => format!("\\u{n:04x}"),
        EscapeForm::Gbnf => format!("\\U{n:08x}"),
        EscapeForm::Json => {
            let mut units = [0u16; 2];
            c.encode_utf16(&mut units)
                .iter()
                .map(|unit| format!("\\u{unit:04x}"))
                .collect()
        }
    }
}

/// `text` with every character past ASCII escaped in `form`; `text` is a JSON
/// text or a GBNF grammar, where such a character stands only inside a string
/// or a literal, which reads the escape as the character.
fn ascii_only(text: &str, form: EscapeForm) -> String {
    text.chars()
        .map(|c| {
            if c.is_ascii() {
                c.to_string()
            } else {
                escaped(c, form)
            }
        })
        .collect()
}

/// The pattern of a byte string's text: every character one byte, U+0000 to
/// U+00FF (the Latin-1 text the wire spells, docs/adr/0086 section 3.1).
fn latin1_pattern() -> String {
    format!(
        "^[{}-{}]*$",
        escaped('\u{0}', EscapeForm::Json),
        escaped('\u{ff}', EscapeForm::Json)
    )
}

/// `name` as a reference token of a JSON Pointer (RFC 6901, section 3): `~`
/// written `~0`, `/` written `~1`.
fn pointer_token(name: &str) -> String {
    name.replace('~', "~0").replace('/', "~1")
}

/// `S(T)`: the JSON Schema (2020-12) of a value of `ty`, the records it holds
/// gathered in `defs` (docs/adr/0087, section 1.1).
///
/// - a number of at most 32 bits is an `integer` between its type's ends; a
///   64-bit one a `string` whose `pattern` is exactly its type's range;
/// - a real is a `number`, a `float32` between its largest finite values;
/// - a decimal is a `string` whose `pattern` is exactly its canonical texts
///   (docs/adr/0162, D9);
/// - a closed enum is the `enum` of its names; an open one has none;
/// - a text's `maxLength` counts characters and admits every text of its
///   bound in bytes, which `x-sce-max-bytes` states;
/// - a byte string's characters are each one byte;
/// - an optional value is `anyOf` its element and `null`, and its key stays
///   required;
/// - a record is a `$ref` to its definition, an object of every key, in the
///   order its document declares them, and no other;
/// - a union is a `$ref` to its definition, the `oneOf` of one object per
///   case ([`json_schema_union`]);
/// - a list is an `array` of at most its bound.
pub fn json_schema_of(
    ty: &ValueType,
    env: &dyn TypeEnv,
    defs: &mut SchemaDefs,
) -> Result<SchemaObject, GrammarError> {
    json_schema(ty, env, defs, &mut Vec::new())
}

/// `S` of a record of `fields`: an object of every key, each required, and no
/// other, the keys in the order of `fields`. What a payload's schema states at
/// its root and a record's definition states in `$defs`.
pub fn json_schema_object(
    fields: &[(String, ValueType)],
    env: &dyn TypeEnv,
    defs: &mut SchemaDefs,
) -> Result<SchemaObject, GrammarError> {
    json_object(None, fields, env, defs, &mut Vec::new())
}

/// `S` of a value of the union `union` as the whole of a schema: the `oneOf`
/// of one object per case, what a union document's unit states at its root
/// (docs/adr/0092, section 3.1, item 4), and the definition a type that holds
/// the union refers to. The records the cases' fields hold are gathered in
/// `defs`.
///
/// Each case is an object of its tag, a string `const` of its variant's name,
/// then the fields of the record it holds, written inline, every key required
/// and no other. The tag stands in each case's `required` and is a `const`
/// literal, and the literals differ, so a converter can prove the cases
/// disjoint: llguidance refuses a `oneOf` it cannot, and a `$ref` to the
/// record is never proven so (section 3.1, item 2).
pub fn json_schema_union(
    union: &ScopedUnion,
    defs: &mut SchemaDefs,
) -> Result<SchemaObject, GrammarError> {
    json_cases(union, defs, &mut whole_union(union)?)
}

/// An object of `fields`, each key required and no other, the keys in the
/// order of `fields`, after `lead` where it is given: a union case's tag,
/// which stands first in `properties` and in `required` (docs/adr/0092,
/// section 3.1, item 1).
fn json_object(
    lead: Option<(String, SchemaObject)>,
    fields: &[(String, ValueType)],
    env: &dyn TypeEnv,
    defs: &mut SchemaDefs,
    on_path: &mut Vec<String>,
) -> Result<SchemaObject, GrammarError> {
    let mut properties = Vec::with_capacity(fields.len() + 1);
    properties.extend(lead);
    for (id, field) in fields {
        properties.push((id.clone(), json_schema(field, env, defs, on_path)?));
    }
    // Every key, in the order the document declares them, as `properties`
    // states them: a decoder held to the schema writes the keys in this order
    // (docs/adr/0087, section 1.1, item 2).
    let required: Vec<&str> = properties.iter().map(|(id, _)| id.as_str()).collect();
    let required = SchemaNode::value(required);
    Ok(SchemaObject::typed("object")
        .with(Keyword::Properties, SchemaNode::Named(properties))
        .with(Keyword::Required, required)
        .with(Keyword::AdditionalProperties, SchemaNode::value(false)))
}

/// `{"oneOf":[...]}` of the cases of `union` ([`json_schema_union`]).
fn json_cases(
    union: &ScopedUnion,
    defs: &mut SchemaDefs,
    on_path: &mut Vec<String>,
) -> Result<SchemaObject, GrammarError> {
    let cases = fold_cases(union, on_path, |case, fields, scope, on_path| {
        let tag = SchemaObject::default().with(
            Keyword::Const,
            SchemaNode::value(case.variant.name.as_str()),
        );
        json_object(Some((union.tag.clone(), tag)), fields, scope, defs, on_path)
    })?;
    Ok(SchemaObject::default().with(Keyword::OneOf, SchemaNode::Schemas(cases)))
}

/// `{"$ref":"#/$defs/<name>"}`, the record or union `key` names defined in
/// `defs` under `name` by `define`, called with `key` on `on_path`, the first
/// time the fold meets it, and once: a type met twice is defined once. Two
/// documents under one name are refused, whichever is met first and also when
/// the one inside the other takes the name first.
fn defined<D>(
    defs: &mut SchemaDefs,
    name: String,
    key: String,
    on_path: &mut Vec<String>,
    define: D,
) -> Result<SchemaObject, GrammarError>
where
    D: FnOnce(&mut SchemaDefs, &mut Vec<String>) -> Result<SchemaObject, GrammarError>,
{
    match defs.defs.get(&name) {
        Some((known, _)) if *known == key => {}
        Some(_) => return Err(GrammarError::SharedName { name }),
        None => {
            on_path.push(key.clone());
            let object = define(defs, on_path)?;
            on_path.pop();
            if defs.defs.contains_key(&name) {
                return Err(GrammarError::SharedName { name });
            }
            defs.defs.insert(name.clone(), (key, object));
        }
    }
    let reference = format!("#/$defs/{}", pointer_token(&name));
    Ok(SchemaObject::default().with(Keyword::Ref, SchemaNode::value(reference)))
}

fn json_schema(
    ty: &ValueType,
    env: &dyn TypeEnv,
    defs: &mut SchemaDefs,
    on_path: &mut Vec<String>,
) -> Result<SchemaObject, GrammarError> {
    // docs/adr/0164, D4: inside an inductive document a member is named with
    // no bracket, a part of the value it stands in, and refers to its own
    // definition.
    if let ValueType::Record { alias } | ValueType::Union { alias } = ty {
        if let Some((group, at)) = env.inner_member(alias) {
            return json_member(group, at, defs, on_path);
        }
    }
    Ok(match ty {
        ValueType::Scalar(t) => json_scalar(t, env)?,
        // `maxLength` counts characters (draft-bhutton-json-schema-validation-01,
        // section 6.3.1): a text of at most B bytes has at most B of them, so it
        // admits every value and some longer, which the reader refuses.
        ValueType::Text { max } | ValueType::Regexp { max } => SchemaObject::typed("string")
            .with(Keyword::MaxLength, SchemaNode::value(max.max))
            .with(Keyword::MaxBytes, SchemaNode::value(max.max)),
        ValueType::Bytes { max } => SchemaObject::typed("string")
            .with(Keyword::MaxLength, SchemaNode::value(max.max))
            .with(Keyword::Pattern, SchemaNode::value(latin1_pattern())),
        // A writer writes the key of a value that is absent, as `null`.
        ValueType::Optional { elem } => {
            let element = json_schema(elem, env, defs, on_path)?;
            let null = SchemaObject::typed("null");
            SchemaObject::default().with(Keyword::AnyOf, SchemaNode::Schemas(vec![element, null]))
        }
        // A lower count is `minItems`, written only where one is stated
        // (docs/adr/0086, section 15.9): a list that states none is the schema
        // it always was.
        ValueType::List { elem, max } => {
            let element = json_schema(elem, env, defs, on_path)?;
            let mut array =
                SchemaObject::typed("array").with(Keyword::Items, SchemaNode::Schema(element));
            if max.min > 0 {
                array.insert(Keyword::MinItems, SchemaNode::value(max.min));
            }
            array.with(Keyword::MaxItems, SchemaNode::value(max.max))
        }
        ValueType::Record { alias } => {
            let GrammarRecord {
                key,
                name,
                fields,
                scope,
            } = grammar_record(alias, env, on_path)?;
            defined(defs, name, key, on_path, |defs, on_path| {
                json_object(None, &fields, scope, defs, on_path)
            })?
        }
        // docs/adr/0092, section 3.1: defined once, as a record is, under its
        // document's name.
        ValueType::Union { alias } => {
            let union = grammar_union(alias, env, on_path)?;
            defined(
                defs,
                union.name.clone(),
                union.key(alias),
                on_path,
                |defs, on_path| json_cases(union, defs, on_path),
            )?
        }
        ValueType::Map { .. } | ValueType::Set { .. } => {
            return Err(GrammarError::NoWireForm {
                place: ty.to_string(),
            })
        }
        ValueType::Decimal(decimal) => SchemaObject::typed("string")
            .with(Keyword::Pattern, SchemaNode::value(regex_decimal(*decimal))),
        // docs/adr/0164, D4: a `$ref` to the member's definition, and the use's
        // bounds beside it, which a reader enforces and a validator of JSON
        // Schema does not, as it does not a text's `x-sce-max-bytes`.
        ValueType::Inductive {
            alias,
            nodes,
            depth,
            ..
        } => {
            let member = env.member(alias).ok_or_else(|| GrammarError::Unresolved {
                alias: alias.to_string(),
            })?;
            let mut reference = json_member(&member.group, member.at, defs, on_path)?
                .with(Keyword::MaxNodes, SchemaNode::value(nodes.max));
            if let Some(depth) = depth {
                reference.insert(Keyword::MaxDepth, SchemaNode::value(depth.max));
            }
            reference
        }
        // docs/adr/0163, "Amendment (2026-12-25)", A5: any object, its three
        // bounds beside it, which a reader enforces and a validator does not.
        ValueType::JsonObject(object) => SchemaObject::typed("object")
            .with(Keyword::MaxBytes, SchemaNode::value(object.bytes.max))
            .with(Keyword::MaxDepth, SchemaNode::value(object.depth.max))
            .with(Keyword::MaxMembers, SchemaNode::value(object.members.max)),
        ValueType::Param { .. } => {
            return Err(GrammarError::Parameter {
                place: ty.to_string(),
            })
        }
    })
}

/// `{"$ref":"#/$defs/<document>~1<member>"}`, the member at `at` of `group`
/// defined in `defs` under its lineage (docs/adr/0164, D4), once. A member
/// met again inside its own definition is its `$ref` alone: the schema
/// recurses where the type does.
fn json_member(
    group: &ScopedGroup,
    at: usize,
    defs: &mut SchemaDefs,
    on_path: &mut Vec<String>,
) -> Result<SchemaObject, GrammarError> {
    let name = group.member_lineage(at);
    let key = group.member_key(at);
    if on_path.contains(&key) {
        let reference = format!("#/$defs/{}", pointer_token(&name));
        return Ok(SchemaObject::default().with(Keyword::Ref, SchemaNode::value(reference)));
    }
    defined(defs, name, key, on_path, |defs, on_path| {
        let env = MemberEnv { group };
        match &group.members[at].body {
            GroupBody::Record { fields } => json_object(None, fields, &env, defs, on_path),
            GroupBody::Union {
                tag,
                tag_enum,
                cases,
            } => json_member_cases(group, tag, tag_enum, cases, defs, on_path),
        }
    })
}

/// `{"oneOf":[...]}` of the cases of a union member of `group`, one object
/// per case as a union document's are ([`json_schema_union`]): its tag, a
/// `const` of its variant's name, then the fields of the record the case
/// holds, written inline, a record member's as an imported record's.
fn json_member_cases(
    group: &ScopedGroup,
    tag: &str,
    tag_enum: &str,
    cases: &[ScopedCase],
    defs: &mut SchemaDefs,
    on_path: &mut Vec<String>,
) -> Result<SchemaObject, GrammarError> {
    let unresolved = || GrammarError::Unresolved {
        alias: tag_enum.to_string(),
    };
    match group.scope.enum_type(tag_enum) {
        None => return Err(unresolved()),
        Some(enumeration) if !enumeration.strict => {
            return Err(GrammarError::OpenEnum {
                alias: tag_enum.to_string(),
            })
        }
        Some(_) => {}
    }
    if cases.is_empty() {
        return Err(unresolved());
    }
    let env = MemberEnv { group };
    let mut objects = Vec::with_capacity(cases.len());
    for case in cases {
        let lead = (
            tag.to_string(),
            SchemaObject::default().with(
                Keyword::Const,
                SchemaNode::value(case.variant.name.as_str()),
            ),
        );
        let object = match case.record.as_deref() {
            None => json_object(Some(lead), &[], &env, defs, on_path)?,
            Some(record) => match group.record_member(record) {
                Some(fields) => json_object(Some(lead), fields, &env, defs, on_path)?,
                None => {
                    let record = grammar_record(record, &group.scope, on_path)?;
                    on_path.push(record.key);
                    let object =
                        json_object(Some(lead), &record.fields, record.scope, defs, on_path);
                    on_path.pop();
                    object?
                }
            },
        };
        objects.push(object);
    }
    Ok(SchemaObject::default().with(Keyword::OneOf, SchemaNode::Schemas(objects)))
}

/// `S` of a scalar.
fn json_scalar(t: &SceType, env: &dyn TypeEnv) -> Result<SchemaObject, GrammarError> {
    Ok(match t {
        SceType::Uint8
        | SceType::Uint16
        | SceType::Uint32
        | SceType::Int8
        | SceType::Int16
        | SceType::Int32 => {
            let (lo, hi) = integer_bounds(t);
            let narrow = |n: i128| i64::try_from(n).expect("a 32-bit end fits 64 bits");
            SchemaObject::typed("integer")
                .with(Keyword::Minimum, SchemaNode::value(narrow(lo)))
                .with(Keyword::Maximum, SchemaNode::value(narrow(hi)))
        }
        // A 64-bit integer crosses as the quoted text of its digits
        // (docs/adr/0086, section 3.1).
        SceType::Uint64 | SceType::Int64 => {
            let (lo, hi) = integer_bounds(t);
            SchemaObject::typed("string")
                .with(Keyword::Pattern, SchemaNode::value(regex_range(lo, hi)))
        }
        SceType::Float32 => {
            let most = f64::from(f32::MAX);
            SchemaObject::typed("number")
                .with(Keyword::Minimum, SchemaNode::value(-most))
                .with(Keyword::Maximum, SchemaNode::value(most))
        }
        SceType::Float64 => SchemaObject::typed("number"),
        SceType::Bool => SchemaObject::typed("boolean"),
        SceType::Enum(reference) => {
            let names: Vec<&str> = closed_enum(reference, env)?
                .variants
                .iter()
                .map(|v| v.name.as_str())
                .collect();
            SchemaObject::default().with(Keyword::Enum, SchemaNode::value(names))
        }
        SceType::String | SceType::Bytes => {
            return Err(GrammarError::Unbounded {
                constructor: t.as_attr(),
            })
        }
    })
}

/// What `"` is in a GBNF literal.
const GBNF_QUOTE: &str = r#""\"""#;

/// The characters of a text, by the bytes each takes (docs/adr/0087, section
/// 1.1, item 3), as the writer spells them: `c1` a character of one byte
/// written raw (U+0001 to U+007F save `"` and `\`) or an escape, whose value is
/// one byte: `\"`, `\\`, the five short escapes, every other control character
/// `\u00xx` in lowercase hex, U+0000 left out; `c2` U+0080 to U+07FF; `c3`
/// U+0800 to U+FFFF without the surrogates; `c4` U+10000 to U+10FFFF.
fn gbnf_text_characters() -> [(&'static str, String); 4] {
    [
        (
            "c1",
            format!(
                "{} | {GBNF_ESCAPES} [1-7bef] | {GBNF_U001}",
                gbnf_class(&[(0x20, 0x21), (0x23, 0x5b), (0x5d, 0x7f)])
            ),
        ),
        ("c2", gbnf_class(&[(0x80, 0x7ff)])),
        ("c3", gbnf_class(&[(0x800, 0xd7ff), (0xe000, 0xffff)])),
        ("c4", gbnf_class(&[(0x1_0000, 0x10_ffff)])),
    ]
}

/// The escapes of the writer whose value is one byte: `\"`, `\\`, the five
/// short escapes, then `\u000` before the last digit of the controls up to
/// U+000F that have no short escape, which a class follows.
const GBNF_ESCAPES: &str = r#""\\" [\"\\bfnrt] | "\\u000""#;

/// The controls from U+0010 to U+001F, each `\u001` and a lowercase digit.
const GBNF_U001: &str = r#""\\u001" [0-9a-f]"#;

/// A GBNF class of the code point ranges `ranges`, each bound escaped.
fn gbnf_class(ranges: &[(u32, u32)]) -> String {
    let bound = |n: u32| escaped(char::from_u32(n).expect("a scalar value"), EscapeForm::Gbnf);
    let inside: String = ranges
        .iter()
        .map(|&(lo, hi)| format!("{}-{}", bound(lo), bound(hi)))
        .collect();
    format!("[{inside}]")
}

/// A character of a byte string's text, each one byte (U+0000 to U+00FF), as
/// the writer spells it: raw, or the escape a text's `c1` writes, U+0000
/// among them.
fn gbnf_byte() -> String {
    format!(
        "{} | {GBNF_ESCAPES} [0-7bef] | {GBNF_U001}",
        gbnf_class(&[(0x20, 0x21), (0x23, 0x5b), (0x5d, 0xff)])
    )
}

/// A number as RFC 8259 section 6 writes one.
const GBNF_NUMBER: &str = r#""-"? ( "0" | [1-9] [0-9]* ) ( "." [0-9]+ )? ( [eE] [-+]? [0-9]+ )?"#;

/// A GBNF literal of `text`, a JSON text: `"` and `\` escaped, a character
/// past ASCII escaped ([`escaped`]), and every other character as it is, a
/// JSON text holding no raw control character.
fn gbnf_literal(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    out.push('"');
    for c in text.chars() {
        if matches!(c, '"' | '\\') {
            out.push('\\');
        }
        if c.is_ascii() {
            out.push(c);
        } else {
            out.push_str(&escaped(c, EscapeForm::Gbnf));
        }
    }
    out.push('"');
    out
}

/// Whether `expression` is the name of a rule alone.
fn is_rule_name(expression: &str) -> bool {
    !expression.is_empty()
        && expression
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

/// The rules a GBNF grammar of a type gathers as its fold walks it
/// ([`gbnf_of`]): a rule for each record, each union and each list element,
/// the rule of each integer type, of each decimal type and of a number, and the
/// chains that count a text's bytes, a byte string's bytes and a list's
/// elements.
///
/// Every bound is a chain of rules, never a repetition `{0,N}`: llama.cpp's
/// parser makes a repetition past 2000 unbounded (`MAX_REPETITION_THRESHOLD`,
/// `src/llama-grammar.cpp:655` at acecd56032dd), so a chain is how a bound
/// holds there at any size, and it is the rules that parser writes for a
/// repetition. A repetition stands only in an integer's or a decimal's digits,
/// at most 37.
///
/// A rule's name is a word of lowercase letters, digits and `-`, the one
/// alphabet the parser reads in a name (`is_word_char`): a record's rule, a
/// union's and a list element's are numbered in the order the walk meets them.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct GbnfRules {
    /// Each rule the walk named, a record's, a union's or a list element's,
    /// in the order it named them.
    named: Vec<(String, String)>,
    /// The rule of each record, by its key ([`TypeEnv::record_key`]).
    records: std::collections::BTreeMap<String, String>,
    /// The rule of each union, by its key (docs/adr/0092, section 3.1).
    unions: std::collections::BTreeMap<String, String>,
    /// The rule of each list element's expression that is no rule alone.
    items: std::collections::BTreeMap<String, String>,
    /// The most elements after the first a list of each element rule holds.
    tails: std::collections::BTreeMap<String, u32>,
    /// The most elements after the first a list of each element rule must hold:
    /// its lower count less one, the longest (docs/adr/0086, section 15.10).
    leasts: std::collections::BTreeMap<String, u32>,
    /// The rule of each type the grammar holds whose values are spelled by
    /// their digits alone, an integer or a decimal, by the rule's name.
    digits: std::collections::BTreeMap<String, String>,
    /// Whether the grammar holds a real.
    number: bool,
    /// The largest bound of a text the grammar holds.
    text: Option<u32>,
    /// The largest bound of a byte string the grammar holds.
    bytes: Option<u32>,
}

/// `name ::= body` on a line of its own.
fn push_rule(out: &mut String, name: &str, body: &str) {
    out.push_str(name);
    out.push_str(" ::= ");
    out.push_str(body);
    out.push('\n');
}

/// The documents a grammar names a rule of its own for, each numbered apart.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DocumentRule {
    Record,
    Union,
}

impl GbnfRules {
    /// The rule of the record or union `key` names, its body written by
    /// `body`, called with `key` on `on_path`, the first time the walk meets
    /// it: a document met twice has one rule, named before its body is
    /// written so the rules stand in the order the walk meets them.
    fn document_rule<B>(
        &mut self,
        kind: DocumentRule,
        key: String,
        on_path: &mut Vec<String>,
        body: B,
    ) -> Result<String, GrammarError>
    where
        B: FnOnce(&mut Self, &mut Vec<String>) -> Result<String, GrammarError>,
    {
        let (table, prefix) = match kind {
            DocumentRule::Record => (&mut self.records, "record"),
            DocumentRule::Union => (&mut self.unions, "union"),
        };
        if let Some(rule) = table.get(&key) {
            return Ok(rule.clone());
        }
        let rule = format!("{prefix}-{}", table.len() + 1);
        table.insert(key.clone(), rule.clone());
        let slot = self.named.len();
        self.named.push((rule.clone(), String::new()));
        on_path.push(key);
        let written = body(self, on_path)?;
        on_path.pop();
        self.named[slot].1 = written;
        Ok(rule)
    }

    /// The rule of a list element `expression` is: itself when it is a rule's
    /// name, else a rule of its own, one for each distinct expression.
    fn item_rule(&mut self, expression: String) -> String {
        if is_rule_name(&expression) {
            return expression;
        }
        if let Some(rule) = self.items.get(&expression) {
            return rule.clone();
        }
        let rule = format!("item-{}", self.items.len() + 1);
        self.items.insert(expression.clone(), rule.clone());
        self.named.push((rule.clone(), expression));
        rule
    }

    /// The grammar whose `root` rule is `root`, one rule a line: `root`, each
    /// rule the walk named in the order it named it, the chain of each list's
    /// element, each integer's and decimal's rule, a number's, then the characters
    /// and the chain of the byte strings and of the texts.
    ///
    /// A text of at most `k` bytes is `tk ::= "" | c1 t(k-1) | c2 t(k-2) | c3
    /// t(k-3) | c4 t(k-4)`, the terms of a negative index left out: one chain,
    /// up to the largest bound, serves every text (docs/adr/0087, section 1.1,
    /// item 3). A byte string's is `bk ::= "" | byte b(k-1)`, and the elements
    /// after a list's first `X-tail-k ::= "" | "," X X-tail-(k-1)`; the elements
    /// a list must hold after its first, by its lower count, are
    /// `X-least-k ::= "," X X-least-(k-1)` down to `X-least-1 ::= "," X`.
    pub fn grammar(&self, root: &str) -> String {
        let mut out = String::new();
        push_rule(&mut out, "root", root);
        for (name, body) in &self.named {
            push_rule(&mut out, name, body);
        }
        for (item, most) in &self.leasts {
            push_rule(
                &mut out,
                &format!("{item}-least-1"),
                &format!("\",\" {item}"),
            );
            for k in 2..=*most {
                push_rule(
                    &mut out,
                    &format!("{item}-least-{k}"),
                    &format!("\",\" {item} {item}-least-{}", k - 1),
                );
            }
        }
        for (item, most) in &self.tails {
            push_rule(&mut out, &format!("{item}-tail-0"), "\"\"");
            for k in 1..=*most {
                push_rule(
                    &mut out,
                    &format!("{item}-tail-{k}"),
                    &format!("\"\" | \",\" {item} {item}-tail-{}", k - 1),
                );
            }
        }
        for (name, body) in &self.digits {
            push_rule(&mut out, name, body);
        }
        if self.number {
            push_rule(&mut out, "number", GBNF_NUMBER);
        }
        if let Some(most) = self.bytes {
            push_rule(&mut out, "byte", &gbnf_byte());
            push_rule(&mut out, "b0", "\"\"");
            for k in 1..=most {
                push_rule(
                    &mut out,
                    &format!("b{k}"),
                    &format!("\"\" | byte b{}", k - 1),
                );
            }
        }
        if let Some(most) = self.text {
            for (name, body) in gbnf_text_characters() {
                push_rule(&mut out, name, &body);
            }
            push_rule(&mut out, "t0", "\"\"");
            for k in 1..=most {
                let mut body = "\"\"".to_string();
                for width in 1..=k.min(4) {
                    body.push_str(&format!(" | c{width} t{}", k - width));
                }
                push_rule(&mut out, &format!("t{k}"), &body);
            }
        }
        out
    }
}

/// `G(T)`: the GBNF expression of a value of `ty`, the rules it names gathered
/// in `rules` (docs/adr/0087, section 1.1).
///
/// - a number of at most 32 bits is the decimal spelling of exactly its
///   type's range, by digit-prefix alternatives; a 64-bit one the same
///   between quotes;
/// - a real is RFC 8259's number: a `float32`'s magnitude is the one bound
///   the grammar does not hold, and the reader does;
/// - `bool` is `true` or `false`; a closed enum one quoted name of its own;
/// - a text and a byte string are quoted, their bytes counted exactly;
/// - an optional value is `null` or its element's;
/// - a record is its rule: `{`, each key in the order its document declares
///   them with its value, `,` between two, `}`;
/// - a union is its rule, one alternative per case ([`gbnf_union`]);
/// - a list is `[`, at least its lower count and at most its bound of its
///   element's, `,` between two, `]`.
pub fn gbnf_of(
    ty: &ValueType,
    env: &dyn TypeEnv,
    rules: &mut GbnfRules,
) -> Result<String, GrammarError> {
    gbnf(ty, env, rules, &mut Vec::new())
}

/// `G` of a record of `fields`: what a payload's `root` is and a record's rule
/// holds.
pub fn gbnf_object(
    fields: &[(String, ValueType)],
    env: &dyn TypeEnv,
    rules: &mut GbnfRules,
) -> Result<String, GrammarError> {
    gbnf_record(None, fields, env, rules, &mut Vec::new())
}

/// `G` of a value of the union `union` as the whole of a grammar: what a
/// union document's `root` is and a union's rule holds (docs/adr/0092,
/// section 3.1). One alternative per case, in its tag enum's declaration
/// order: `{`, the tag's key and the variant's quoted name, then each field of
/// the case's record in the order its document declares them with its value,
/// `,` between two, `}`; an empty case is its tag alone. Every alternative
/// begins with its tag, so the variant's name a decoder writes decides the
/// case, and every token after it is held to that case's fields.
pub fn gbnf_union(union: &ScopedUnion, rules: &mut GbnfRules) -> Result<String, GrammarError> {
    gbnf_cases(union, rules, &mut whole_union(union)?)
}

/// The alternation of the cases of `union` ([`gbnf_union`]).
fn gbnf_cases(
    union: &ScopedUnion,
    rules: &mut GbnfRules,
    on_path: &mut Vec<String>,
) -> Result<String, GrammarError> {
    let alternatives = fold_cases(union, on_path, |case, fields, scope, on_path| {
        let tag = format!(
            "{}:{}",
            json_quoted(&union.tag),
            json_quoted(&case.variant.name)
        );
        gbnf_record(Some(tag.as_str()), fields, scope, rules, on_path)
    })?;
    Ok(alternatives.join(" | "))
}

/// `{`, `lead` where it is given (a union case's tag and its value, as JSON
/// text), each key of `fields` with its value, `,` between two, `}`.
fn gbnf_record(
    lead: Option<&str>,
    fields: &[(String, ValueType)],
    env: &dyn TypeEnv,
    rules: &mut GbnfRules,
    on_path: &mut Vec<String>,
) -> Result<String, GrammarError> {
    // The keys in the order the record's document declares them, the order
    // the JSON Schema's `properties` states them in: a decoder held to either
    // form writes them so (docs/adr/0087, section 1.1, item 2). A case's tag
    // stands before them in both (docs/adr/0092, section 3.1, item 1).
    let mut parts = Vec::new();
    let mut literal = String::from("{");
    if let Some(lead) = lead {
        literal.push_str(lead);
    }
    for (at, (id, field)) in fields.iter().enumerate() {
        if at > 0 || lead.is_some() {
            literal.push(',');
        }
        literal.push_str(&json_quoted(id));
        literal.push(':');
        parts.push(gbnf_literal(&literal));
        literal.clear();
        parts.push(gbnf(field, env, rules, on_path)?);
    }
    literal.push('}');
    parts.push(gbnf_literal(&literal));
    Ok(parts.join(" "))
}

fn gbnf(
    ty: &ValueType,
    env: &dyn TypeEnv,
    rules: &mut GbnfRules,
    on_path: &mut Vec<String>,
) -> Result<String, GrammarError> {
    Ok(match ty {
        ValueType::Scalar(t) => gbnf_scalar(t, env, rules)?,
        ValueType::Text { max } | ValueType::Regexp { max } => {
            rules.text = rules.text.max(Some(max.max));
            format!("{GBNF_QUOTE} t{} {GBNF_QUOTE}", max.max)
        }
        ValueType::Bytes { max } => {
            rules.bytes = rules.bytes.max(Some(max.max));
            format!("{GBNF_QUOTE} b{} {GBNF_QUOTE}", max.max)
        }
        ValueType::Optional { elem } => {
            format!("( \"null\" | {} )", gbnf(elem, env, rules, on_path)?)
        }
        ValueType::List { elem, max } => match max.max.checked_sub(1) {
            // A list of at most no element is the empty list.
            None => "\"[]\"".to_string(),
            // A list that states no lower count may be empty.
            Some(more) if max.min == 0 => {
                let element = gbnf(elem, env, rules, on_path)?;
                let item = rules.item_rule(element);
                let most = rules.tails.entry(item.clone()).or_insert(0);
                *most = (*most).max(more);
                format!("\"[\" ( {item} {item}-tail-{more} )? \"]\"")
            }
            // A list of at least `min` elements writes its first, the
            // `min - 1` it must hold after it, then at most the rest of its
            // bound (docs/adr/0086, section 15.10): the empty list, and every
            // shorter one, is no sentence of it. A chain of no element is
            // left out.
            Some(more) => {
                let element = gbnf(elem, env, rules, on_path)?;
                let item = rules.item_rule(element);
                let required = max.min - 1;
                let optional = more.saturating_sub(required);
                let mut parts = vec!["\"[\"".to_string(), item.clone()];
                if required > 0 {
                    let most = rules.leasts.entry(item.clone()).or_insert(0);
                    *most = (*most).max(required);
                    parts.push(format!("{item}-least-{required}"));
                }
                if optional > 0 {
                    let most = rules.tails.entry(item.clone()).or_insert(0);
                    *most = (*most).max(optional);
                    parts.push(format!("{item}-tail-{optional}"));
                }
                parts.push("\"]\"".to_string());
                parts.join(" ")
            }
        },
        ValueType::Record { alias } => {
            let GrammarRecord {
                key, fields, scope, ..
            } = grammar_record(alias, env, on_path)?;
            rules.document_rule(DocumentRule::Record, key, on_path, |rules, on_path| {
                gbnf_record(None, &fields, scope, rules, on_path)
            })?
        }
        // docs/adr/0092, section 3.1: one rule per union document, one
        // alternative per case.
        ValueType::Union { alias } => {
            let union = grammar_union(alias, env, on_path)?;
            rules.document_rule(
                DocumentRule::Union,
                union.key(alias),
                on_path,
                |rules, on_path| gbnf_cases(union, rules, on_path),
            )?
        }
        ValueType::Map { .. } | ValueType::Set { .. } => {
            return Err(GrammarError::NoWireForm {
                place: ty.to_string(),
            })
        }
        // The quoted canonical text (docs/adr/0162, D9), one rule for each
        // type, as an integer's is.
        ValueType::Decimal(decimal) => {
            let name = format!("decimal-{}-{}", decimal.precision(), decimal.scale());
            rules.digits.entry(name.clone()).or_insert_with(|| {
                format!("{GBNF_QUOTE} ( {} ) {GBNF_QUOTE}", gbnf_decimal(*decimal))
            });
            name
        }
        ValueType::Inductive { .. } => {
            return Err(GrammarError::NoExactGrammar {
                place: ty.to_string(),
            })
        }
        ValueType::JsonObject(_) => {
            return Err(GrammarError::JsonObjectUncounted {
                place: ty.to_string(),
            })
        }
        ValueType::Param { .. } => {
            return Err(GrammarError::Parameter {
                place: ty.to_string(),
            })
        }
    })
}

/// `G` of a scalar.
fn gbnf_scalar(
    t: &SceType,
    env: &dyn TypeEnv,
    rules: &mut GbnfRules,
) -> Result<String, GrammarError> {
    Ok(match t {
        SceType::Uint8
        | SceType::Uint16
        | SceType::Uint32
        | SceType::Int8
        | SceType::Int16
        | SceType::Int32 => {
            let name = t.as_attr();
            let (lo, hi) = integer_bounds(t);
            rules
                .digits
                .entry(name.clone())
                .or_insert_with(|| gbnf_range(lo, hi));
            name
        }
        // The quoted text of its digits (docs/adr/0086, section 3.1).
        SceType::Uint64 | SceType::Int64 => {
            let name = t.as_attr();
            let (lo, hi) = integer_bounds(t);
            rules
                .digits
                .entry(name.clone())
                .or_insert_with(|| format!("{GBNF_QUOTE} ( {} ) {GBNF_QUOTE}", gbnf_range(lo, hi)));
            name
        }
        SceType::Float32 | SceType::Float64 => {
            rules.number = true;
            "number".to_string()
        }
        SceType::Bool => "( \"true\" | \"false\" )".to_string(),
        SceType::Enum(reference) => {
            let names: Vec<String> = closed_enum(reference, env)?
                .variants
                .iter()
                .map(|v| gbnf_literal(&json_quoted(&v.name)))
                .collect();
            format!("( {} )", names.join(" | "))
        }
        SceType::String | SceType::Bytes => {
            return Err(GrammarError::Unbounded {
                constructor: t.as_attr(),
            })
        }
    })
}

// ── The relation "fits" (docs/adr/0086, section 5.1) ────────────────────────

/// What "fits" needs from outside a type: whether two aliases name one record
/// type and one enum. A record type is its document, and two revisions of one
/// schema are one record (SCE_FORGE.md section 4.12, docs/adr/0044); an enum is
/// its document or a revision of it. A build answers from the documents its
/// aliases resolve to, each alias read in the document that writes it.
pub trait TypeIdentity {
    /// Whether the record `from` names (in the type of the value) is the
    /// record `to` names (in the type expected).
    fn same_record(&self, from: &str, to: &str) -> bool;
    /// Whether the enum `from` names is the enum `to` names.
    fn same_enum(&self, from: &str, to: &str) -> bool;
    /// Whether the union `from` names is the union `to` names: one document,
    /// or two revisions of one union (docs/adr/0092, section 6.1, item 7).
    fn same_union(&self, from: &str, to: &str) -> bool;
    /// Whether the member of an inductive document `from` names is the member
    /// `to` names: one member of one document (docs/adr/0164, D1).
    fn same_member(&self, from: &str, to: &str) -> bool;
}

/// Why a value of one type may not stand where another is expected: the
/// first place, outermost first, where the two differ.
///
/// `path` leads from the outermost type to that place, one `/*` for each list
/// element on the way (an optional is passed through, since a present value is
/// the value of its element): `""` for the types themselves, `/*/*` for the
/// elements of the elements. A map's entry is `/*` too, its key `/*/key` and
/// its value `/*/value`; a set's key is its element, `/*`. A caller puts the
/// name of the field or variable in front of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Misfit {
    pub path: String,
    /// The part of the value's type at `path`, as the grammar spells it.
    pub from: String,
    /// The part of the expected type at `path`.
    pub to: String,
    /// Why it does not fit.
    pub why: MisfitReason,
}

/// The reason a part of a type does not fit the part it stands for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MisfitReason {
    /// The two are of different constructors, or of different numbers.
    Constructor,
    /// The value's text, byte string or list may be longer than the place
    /// expected holds.
    Bound,
    /// The value's list may hold fewer elements than the lower count of the
    /// place expected (docs/adr/0086, section 15.6).
    LowerCount,
    /// The value may be absent and the place expected may not.
    MayBeAbsent,
    /// Two records, two enums or two unions, of different documents.
    Identity,
    /// The value's bound and the place's are of a generic's bound parameters,
    /// and their normal forms decide neither way (docs/adr/0192, D2).
    NotComparable,
    /// Two maps or two sets walked in two orders (docs/adr/0207, D1): a map is
    /// taken whole only into a place of its own order.
    Order,
    /// Two maps or two sets found by two lookups (docs/adr/0263, D1): a map is
    /// taken whole only into a place of its own lookup.
    Lookup,
    /// The place's bound is an open value (docs/adr/0206, D2), and the value's
    /// is neither that open value nor at most the least the open value's range
    /// admits, so the build does not prove the value fits on every open (D5).
    OpenUnproved,
}

impl Misfit {
    /// The sentence a refusal states, the field's or variable's name `name`
    /// in front of the path.
    pub fn sentence(&self, name: &str) -> String {
        let place = format!("{name}{}", self.path);
        match self.why {
            MisfitReason::Constructor => format!(
                "'{place}' is a {} where a {} is expected",
                self.from, self.to
            ),
            MisfitReason::Bound => format!(
                "'{place}' is a {}, which may hold more than the {} expected there",
                self.from, self.to
            ),
            MisfitReason::LowerCount => format!(
                "'{place}' is a {}, which may hold fewer than the {} expected there",
                self.from, self.to
            ),
            MisfitReason::MayBeAbsent => format!(
                "'{place}' is a {}, which may be absent where a {} is expected",
                self.from, self.to
            ),
            MisfitReason::Identity => format!(
                "'{place}' is a {}, of another document than the {} expected there",
                self.from, self.to
            ),
            MisfitReason::NotComparable => format!(
                "'{place}' is a {}, and the check of a generic decides its bound against the {} \
                 expected there only where their normal forms decide it (docs/adr/0192, D2)",
                self.from, self.to
            ),
            MisfitReason::Order => format!(
                "'{place}' is a {}, walked in another order than the {} expected there, and a \
                 map is taken whole only into a place of its own order (docs/adr/0207, D1)",
                self.from, self.to
            ),
            MisfitReason::Lookup => format!(
                "'{place}' is a {}, found by another lookup than the {} expected there, and a \
                 map is taken whole only into a place of its own lookup (docs/adr/0263, D1)",
                self.from, self.to
            ),
            MisfitReason::OpenUnproved => format!(
                "'{place}' is a {}, which the build does not prove holds at most the least the \
                 open value of the {} expected there admits",
                self.from, self.to
            ),
        }
    }
}

/// Whether a value of type `from` may stand where `to` is expected
/// (docs/adr/0086, section 5.1), or the first place where it may not.
///
/// - a number or `bool` fits only its own type, and an enum only its own
///   enum ([`TypeIdentity::same_enum`]);
/// - `string[a]` fits `string[b]`, and `bytes[a]` fits `bytes[b]`, when
///   `a <= b`;
/// - `regexp[a]` fits `regexp[b]` and `string[b]` when `a <= b`, and no
///   text fits `regexp[b]`, which only its check makes (docs/adr/0149, D3);
/// - `list<S>[a]` fits `list<T>[b]` when `S` fits `T` and `a <= b`;
/// - `map<K, S>[a]` fits `map<L, T>[b]` when `K` fits `L`, `S` fits `T` and
///   `a <= b`, and `set<K>[a]` fits `set<L>[b]` when `K` fits `L` and `a <= b`
///   (docs/adr/0108, D1);
/// - `optional<S>` fits `optional<T>` when `S` fits `T`, and `S` fits
///   `optional<T>` when `S` fits `T`;
/// - `record:R` fits `record:Q` when both are one record
///   ([`TypeIdentity::same_record`]);
/// - `union:U` fits `union:V` when both are one union
///   ([`TypeIdentity::same_union`], docs/adr/0092, section 6.1, item 7).
///
/// Every bound is the number the build holds, after its limit name and
/// `--limit` ([`WrittenType::resolve_limits`]), so the relation is the one a
/// build that moves a limit keeps. A value that fits is a value of the type
/// expected, whatever it holds, so a copy of it checks nothing at run time.
pub fn fits(from: &ValueType, to: &ValueType, identity: &dyn TypeIdentity) -> Result<(), Misfit> {
    fits_at(from, to, identity, "")
}

/// Whether a value of type `from` may be *sent* where `to` is expected
/// (docs/adr/0086, section 15.6): [`fits`], but for one thing the build cannot
/// prove of a list a statechart fills by appends, its own lower count. A
/// variable states no lower count (section 15.7), so a list variable sent to a
/// field that states one fits it in everything else and may still hold too
/// few; the send holds that count at run time, before it encodes, and refuses
/// the event with `error.execution` where the list is short (hybrid type
/// checking: what the build decides it decides, and the rest is checked where
/// the value crosses).
///
/// `Ok(None)` for a value that fits, which the send checks nothing of;
/// `Ok(Some(least))` for a list that fits but for its own lower count, which
/// the send holds to `least`, the field's; and the misfit otherwise. Only the
/// outermost list is left to the run-time check: a lower count inside an
/// element is one a value of the element's type proves or refuses, as any part
/// of a type that fits does, and a value that may be absent is refused as it
/// was.
pub fn fits_but_for_count(
    from: &ValueType,
    to: &ValueType,
    identity: &dyn TypeIdentity,
) -> Result<Option<u32>, Misfit> {
    match fits(from, to, identity) {
        Ok(()) => Ok(None),
        Err(misfit) => match count_left_to_send(from, to) {
            Some(least) if misfit.why == MisfitReason::LowerCount && misfit.path.is_empty() => {
                Ok(Some(least))
            }
            _ => Err(misfit),
        },
    }
}

/// The lower count a list of `from` is held to where it is sent into a place
/// of `to` that states more than it does: the place's own, read through an
/// optional place, since a list that is sent is present. `None` where `from`
/// is no list or `to` asks no more than it states. The lowering of a send asks
/// it of a param [`fits_but_for_count`] accepted, for the count it writes the
/// check of.
pub fn count_left_to_send(from: &ValueType, to: &ValueType) -> Option<u32> {
    let to = match to {
        ValueType::Optional { elem } => elem.as_ref(),
        other @ (ValueType::Scalar(_)
        | ValueType::Text { .. }
        | ValueType::Regexp { .. }
        | ValueType::Bytes { .. }
        | ValueType::Record { .. }
        | ValueType::Union { .. }
        | ValueType::List { .. }
        | ValueType::Map { .. }
        | ValueType::Set { .. }
        | ValueType::Decimal(_)
        | ValueType::Param { .. }
        | ValueType::JsonObject(_)
        | ValueType::Inductive { .. }) => other,
    };
    match (from, to) {
        (ValueType::List { max: held, .. }, ValueType::List { max: asked, .. })
            if held.min < asked.min =>
        {
            Some(asked.min)
        }
        _ => None,
    }
}

fn fits_at(
    from: &ValueType,
    to: &ValueType,
    identity: &dyn TypeIdentity,
    path: &str,
) -> Result<(), Misfit> {
    let misfit = |why: MisfitReason| Misfit {
        path: path.to_string(),
        from: from.to_string(),
        to: to.to_string(),
        why,
    };
    match (from, to) {
        (ValueType::Scalar(SceType::Enum(a)), ValueType::Scalar(SceType::Enum(b))) => {
            if identity.same_enum(&a.alias, &b.alias) {
                Ok(())
            } else {
                Err(misfit(MisfitReason::Identity))
            }
        }
        (ValueType::Scalar(a), ValueType::Scalar(b)) => {
            if a == b {
                Ok(())
            } else {
                Err(misfit(MisfitReason::Constructor))
            }
        }
        // docs/adr/0149, D3: a regular expression is a text, and fits a text's
        // place; a text fits a regular expression's place only through
        // `regexp(t)`, which checks it, so it is no fit here.
        (ValueType::Text { max: a } | ValueType::Regexp { max: a }, ValueType::Text { max: b })
        | (ValueType::Regexp { max: a }, ValueType::Regexp { max: b })
        | (ValueType::Bytes { max: a }, ValueType::Bytes { max: b }) => {
            if at_most(a, b) {
                Ok(())
            } else {
                Err(misfit(bound_misfit(a, b)))
            }
        }
        (ValueType::List { elem: s, max: a }, ValueType::List { elem: t, max: b }) => {
            fits_at(s, t, identity, &format!("{path}/*"))?;
            if !at_most(a, b) {
                Err(misfit(bound_misfit(a, b)))
            } else if a.min < b.min {
                Err(misfit(MisfitReason::LowerCount))
            } else {
                Ok(())
            }
        }
        (ValueType::Optional { elem: s }, ValueType::Optional { elem: t }) => {
            fits_at(s, t, identity, path)
        }
        (ValueType::Optional { .. }, _) => Err(misfit(MisfitReason::MayBeAbsent)),
        (_, ValueType::Optional { elem: t }) => fits_at(from, t, identity, path),
        (ValueType::Record { alias: r }, ValueType::Record { alias: q }) => {
            if identity.same_record(r, q) {
                Ok(())
            } else {
                Err(misfit(MisfitReason::Identity))
            }
        }
        // docs/adr/0166, D1: a type parameter is equal only to itself.
        (ValueType::Param { name: p }, ValueType::Param { name: q }) => {
            if p == q {
                Ok(())
            } else {
                Err(misfit(MisfitReason::Constructor))
            }
        }
        (ValueType::Union { alias: u }, ValueType::Union { alias: v }) => {
            if identity.same_union(u, v) {
                Ok(())
            } else {
                Err(misfit(MisfitReason::Identity))
            }
        }
        // docs/adr/0108, D1: as a list, its key and its value judged before
        // its bound. Two keys equal as values of the key's type are equal as
        // values of a type it fits, so a map that fits holds no key twice.
        //
        // docs/adr/0207, D1: the order is part of the type, and a map is taken
        // whole only into a place of its own order. Both orders are named by
        // the aliases of the one document whose places they are, since an
        // ordered map crosses into no other document's slot (D6; the
        // algorithm's step of that record's order of work).
        (
            ValueType::Map {
                key: k,
                value: s,
                max: a,
                order: o,
                lookup: x,
            },
            ValueType::Map {
                key: l,
                value: t,
                max: b,
                order: p,
                lookup: y,
            },
        ) => {
            fits_at(k, l, identity, &format!("{path}/*/key"))?;
            fits_at(s, t, identity, &format!("{path}/*/value"))?;
            if o != p {
                Err(misfit(MisfitReason::Order))
            } else if x != y {
                Err(misfit(MisfitReason::Lookup))
            } else if !at_most(a, b) {
                Err(misfit(bound_misfit(a, b)))
            } else {
                Ok(())
            }
        }
        (
            ValueType::Set {
                key: k,
                max: a,
                order: o,
                lookup: x,
            },
            ValueType::Set {
                key: l,
                max: b,
                order: p,
                lookup: y,
            },
        ) => {
            fits_at(k, l, identity, &format!("{path}/*"))?;
            if o != p {
                Err(misfit(MisfitReason::Order))
            } else if x != y {
                Err(misfit(MisfitReason::Lookup))
            } else if !at_most(a, b) {
                Err(misfit(bound_misfit(a, b)))
            } else {
                Ok(())
            }
        }
        // docs/adr/0162, D5: a decimal fits a place whose every value it is,
        // one of no fewer fraction digits and no fewer integer digits. One of
        // more fraction digits than the place is no value of it: it would be
        // rounded, which no store does unasked (D4).
        (ValueType::Decimal(a), ValueType::Decimal(b)) => {
            if a.scale() > b.scale() {
                Err(misfit(MisfitReason::Constructor))
            } else if a.precision() - a.scale() > b.precision() - b.scale() {
                Err(misfit(MisfitReason::Bound))
            } else {
                Ok(())
            }
        }
        // docs/adr/0164, D6: a tree of one member fits a place of it whose node
        // bound, and depth bound where the place states one, are at least its
        // own; a tree of no stated depth holds every depth its nodes allow.
        (
            ValueType::Inductive {
                sort: s,
                alias: u,
                nodes: a,
                depth: d,
            },
            ValueType::Inductive {
                sort: t,
                alias: v,
                nodes: b,
                depth: e,
            },
        ) => {
            if s != t || !identity.same_member(u, v) {
                return Err(misfit(MisfitReason::Identity));
            }
            let deeper = match (d, e) {
                (_, None) => false,
                (None, Some(_)) => true,
                (Some(d), Some(e)) => d.max > e.max,
            };
            if a.max > b.max || deeper {
                Err(misfit(MisfitReason::Bound))
            } else {
                Ok(())
            }
        }
        // docs/adr/0163, "Amendment (2026-12-25)", A1: a JSON object of no
        // schema fits a place whose three bounds are each at least its own.
        (ValueType::JsonObject(held), ValueType::JsonObject(place)) => {
            if held.fits(place) {
                Ok(())
            } else {
                Err(misfit(MisfitReason::Bound))
            }
        }
        (
            ValueType::Scalar(_)
            | ValueType::Text { .. }
            | ValueType::Regexp { .. }
            | ValueType::Bytes { .. }
            | ValueType::List { .. }
            | ValueType::Map { .. }
            | ValueType::Set { .. }
            | ValueType::Record { .. }
            | ValueType::Union { .. }
            | ValueType::Decimal(_)
            | ValueType::Param { .. }
            | ValueType::JsonObject(_)
            | ValueType::Inductive { .. },
            _,
        ) => Err(misfit(MisfitReason::Constructor)),
    }
}

/// Whether a value of at most `a` fits a place of at most `b`, at every
/// argument a bound parameter may take: each ranges from at least 1
/// (docs/adr/0166, D2), and a bound of parameters is decided by its normal
/// form alone ([`bound_order`]).
fn at_most(a: &Bound, b: &Bound) -> bool {
    bound_order(a, b, &|_| 1) == BoundOrder::Fits
}

/// Why a value of at most `a` does not fit a place of at most `b` where
/// [`at_most`] says it does not: it may hold more, or the normal forms of the
/// two bounds decide neither (docs/adr/0192, D2).
fn bound_misfit(a: &Bound, b: &Bound) -> MisfitReason {
    match bound_order(a, b, &|_| 1) {
        BoundOrder::NotComparable => MisfitReason::NotComparable,
        BoundOrder::OpenUnproved => MisfitReason::OpenUnproved,
        BoundOrder::Fits | BoundOrder::Past => MisfitReason::Bound,
    }
}

/// What the build decides of a value of at most `value` held to a place of at
/// most `place` (docs/adr/0192, D2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BoundOrder {
    /// The value fits at every argument.
    Fits,
    /// The value may be past the place at every argument: two numbers, the
    /// value's the greater, or a value whose least is past the place's number.
    Past,
    /// The normal forms decide neither: `bound-expr/not-comparable`.
    NotComparable,
    /// The place's bound is an open value and the value's is not proved at
    /// most the least it admits (docs/adr/0206, D5).
    OpenUnproved,
}

/// Whether a value of at most `value` fits a place of at most `place`, each
/// bound parameter at least what `least` gives it, as the check of a generic
/// decides it (docs/adr/0192, D2): it fits where the two normal forms are
/// equal, where the place's is the value's plus a natural, and where the value
/// is a number at most the place's least value, its value with every parameter
/// at its least, since a bound expression is non-decreasing in each parameter.
/// Two numbers are compared as numbers. Nothing else is decided.
///
/// A place whose bound is an open value (docs/adr/0206, D5 item 1) holds a
/// value of that same open value, and one whose most, a number or another open
/// value's build maximum, is at most the least the place's open value admits;
/// any other is not proved. A value whose bound is an open value stands in a
/// place of a number as its build maximum does, which its `max` holds.
pub fn bound_order(value: &Bound, place: &Bound, least: &dyn Fn(&str) -> u64) -> BoundOrder {
    if let Some(open) = &place.open {
        let same = value.open.as_ref().is_some_and(|own| own.name == open.name);
        return if same || (value.expr.is_none() && value.max <= open.least) {
            BoundOrder::Fits
        } else {
            BoundOrder::OpenUnproved
        };
    }
    match (&value.expr, &place.expr) {
        (None, None) if value.max <= place.max => BoundOrder::Fits,
        (None, None) => BoundOrder::Past,
        (None, Some(place)) if u64::from(value.max) <= place.least(least) => BoundOrder::Fits,
        (Some(value), None) if value.least(least) > u64::from(place.max) => BoundOrder::Past,
        (Some(value), Some(place))
            if value.same_products(place) && value.constant() <= place.constant() =>
        {
            BoundOrder::Fits
        }
        _ => BoundOrder::NotComparable,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::forge::model::EnumRef;
    use std::collections::{BTreeMap, BTreeSet};

    /// A bound attribute names its limit as a type's bracket does, and a bare
    /// number is left to its attribute's reader (docs/adr/0077, section 8).
    #[test]
    fn a_bound_attribute_names_its_limit_as_a_bracket_does() {
        assert_eq!(Bound::named_in_attribute("1024"), None);
        assert_eq!(
            Bound::named_in_attribute("payload_max=4100"),
            Some(Ok(Bound::named("payload_max", 4100)))
        );
        for malformed in [
            "frame=0",
            "=8",
            "1frame=8",
            "frame=",
            "frame=$N",
            "2..frame=8",
        ] {
            assert!(
                matches!(Bound::named_in_attribute(malformed), Some(Err(_))),
                "{malformed} is no named bound"
            );
        }
    }

    fn enum_ty(alias: &str) -> SceType {
        SceType::Enum(EnumRef {
            alias: alias.to_string(),
        })
    }

    fn scoped_enum(underlying: SceType, variants: &[(&str, i128)], strict: bool) -> ScopedEnum {
        ScopedEnum {
            identity: String::new(),
            name: "level".to_string(),
            variants: variants
                .iter()
                .map(|(name, value)| ScopedVariant {
                    name: name.to_string(),
                    value: *value,
                })
                .collect(),
            underlying,
            strict,
        }
    }

    /// An enum that holds only the numbers its variants declare.
    fn closed_enum(underlying: SceType, variants: &[(&str, i128)]) -> ScopedEnum {
        scoped_enum(underlying, variants, true)
    }

    /// docs/adr/0086, section 5.1: an enum is its document, as a record and a
    /// union are. Two of one document are one enum whatever names them; two
    /// of the same values from two documents are two; two read from no file
    /// are told by their names and values, and one read from a file and one
    /// from no file by their names. Turns red if `ScopedEnum::is` reads the
    /// values alone again, or `same_declaration` stops reading identities.
    #[test]
    fn an_enum_is_its_document_whatever_alias_names_it() {
        let of = |identity: &str| ScopedEnum {
            identity: identity.to_string(),
            ..closed_enum(SceType::Uint8, &[("low", 0), ("high", 1)])
        };
        assert!(of("/here/level.scxml").is(&of("/here/level.scxml")));
        assert!(!of("/here/level.scxml").is(&of("/there/level.scxml")));
        assert!(of("").is(&of("")));
        assert!(of("").is(&of("/here/level.scxml")));
        let renamed = ScopedEnum {
            name: "grade".to_string(),
            ..of("")
        };
        assert!(!of("").is(&renamed));
        assert!(!of("").is(&closed_enum(SceType::Uint8, &[("low", 0)])));
        assert!(same_declaration("/a.scxml", "a", "/a.scxml", "b"));
        assert!(!same_declaration("/a.scxml", "a", "/b.scxml", "a"));
        assert!(same_declaration("", "a", "/b.scxml", "a"));
    }

    /// An enum that holds every number of its underlying type
    /// (`sce:strict-variants="false"`).
    fn open_enum(underlying: SceType, variants: &[(&str, i128)]) -> ScopedEnum {
        scoped_enum(underlying, variants, false)
    }

    // ── The oracle: every written type up to depth 3 ──────────────────────

    /// One leaf of the enumeration: its text, and whether it takes a bound.
    const LEAVES: &[(&str, bool)] = &[
        ("uint8", false),
        ("int64", false),
        ("float64", false),
        ("bool", false),
        ("enum:Level", false),
        ("record:Item", false),
        ("string", true),
        ("bytes", true),
    ];

    /// Why the oracle says a written text is no type of the grammar.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum Refused {
        /// An optional directly inside an optional.
        NestedOptional,
        /// A map or a set whose key is a float, an optional, a list, a map or
        /// a set (docs/adr/0108, D1).
        NotAKey,
    }

    /// A written type of the enumeration, with what the oracle says of it:
    /// whether it is a type of the grammar at all (`well_formed`), the
    /// refusal it is read with when it is not (`refused`, the innermost
    /// first, as the reader reads), and whether every bound is stated.
    #[derive(Debug, Clone)]
    struct Case {
        text: String,
        well_formed: bool,
        refused: Option<Refused>,
        every_bound: bool,
        depth: usize,
        /// The text with every bracket removed from its outermost bounded
        /// type, and that bracket, when the type has one: the legacy spelling.
        outer: Option<(String, String)>,
    }

    /// Whether the written type `text` is a key by its constructor alone
    /// (docs/adr/0108, D1): every leaf of the enumeration but `float64`; no
    /// optional, list, map or set.
    fn key_by_constructor(text: &str) -> bool {
        !["float64", "optional<", "list<", "map<", "set<"]
            .iter()
            .any(|prefix| text.starts_with(prefix))
    }

    /// Every written type up to `depth` constructors deep, each text, byte
    /// string, list, map and set once with its bound and once without; a map
    /// once over a key of `uint8` and once over a value of `uint8`, so the
    /// type below stands in each place.
    fn cases(depth: usize) -> Vec<Case> {
        let mut out: Vec<Case> = Vec::new();
        for (leaf, bounded) in LEAVES {
            if *bounded {
                for (stated, bracket) in [(true, "[8]"), (false, "")] {
                    out.push(Case {
                        text: format!("{leaf}{bracket}"),
                        well_formed: true,
                        refused: None,
                        every_bound: stated,
                        depth: 1,
                        outer: Some((leaf.to_string(), bracket.to_string())),
                    });
                }
            } else {
                out.push(Case {
                    text: leaf.to_string(),
                    well_formed: true,
                    refused: None,
                    every_bound: true,
                    depth: 1,
                    outer: None,
                });
            }
        }
        let mut previous: Vec<Case> = out.clone();
        for d in 2..=depth {
            let mut next = Vec::new();
            for inner in &previous {
                let nested = inner.well_formed && inner.text.starts_with("optional<");
                next.push(Case {
                    text: format!("optional<{}>", inner.text),
                    well_formed: inner.well_formed && !nested,
                    refused: inner.refused.or(nested.then_some(Refused::NestedOptional)),
                    every_bound: inner.every_bound,
                    depth: d,
                    // An optional has no bound: an attribute bounds the type inside.
                    outer: inner.outer.clone(),
                });
                for (stated, bracket) in [(true, "[3]"), (false, "")] {
                    next.push(Case {
                        text: format!("list<{}>{bracket}", inner.text),
                        well_formed: inner.well_formed,
                        refused: inner.refused,
                        every_bound: inner.every_bound && stated,
                        depth: d,
                        outer: Some((format!("list<{}>", inner.text), bracket.to_string())),
                    });
                    // The type below as the value of a map, then as the key of
                    // a map and of a set, which refuse it unless it is a key.
                    let not_a_key = inner.well_formed && !key_by_constructor(&inner.text);
                    for bare in [
                        format!("map<uint8, {}>", inner.text),
                        format!("map<{}, uint8>", inner.text),
                        format!("set<{}>", inner.text),
                    ] {
                        let keyed = !bare.starts_with("map<uint8, ");
                        next.push(Case {
                            text: format!("{bare}{bracket}"),
                            well_formed: inner.well_formed && !(keyed && not_a_key),
                            refused: inner
                                .refused
                                .or((keyed && not_a_key).then_some(Refused::NotAKey)),
                            every_bound: inner.every_bound && stated,
                            depth: d,
                            outer: Some((bare, bracket.to_string())),
                        });
                    }
                }
            }
            out.extend(next.iter().cloned());
            previous = next;
        }
        out
    }

    #[test]
    fn the_enumeration_covers_every_constructor_at_every_depth() {
        let all = cases(3);
        for d in 1..=3 {
            let constructors: &[&str] = if d == 1 {
                &["string", "bytes", "record:", "enum:", "uint8", "bool"]
            } else {
                &[
                    "optional<",
                    "list<",
                    "map<",
                    "set<",
                    "string",
                    "bytes",
                    "record:",
                    "enum:",
                ]
            };
            for constructor in constructors {
                assert!(
                    all.iter()
                        .any(|c| c.depth == d && c.text.contains(constructor)),
                    "no case of depth {d} holds {constructor}"
                );
            }
        }
        // 10 written leaves, then 9 per type of the depth below: an optional,
        // and a list, a map over it as a value, a map over it as a key and a
        // set over it, each with a bracket and without.
        assert_eq!(all.iter().filter(|c| c.depth == 1).count(), 10);
        assert_eq!(all.iter().filter(|c| c.depth == 2).count(), 90);
        assert_eq!(all.iter().filter(|c| c.depth == 3).count(), 810);
        // Both refusals of the grammar are among them: a key that is no key
        // from the first depth a map stands at, an optional inside an optional
        // from the first it can (`optional<optional<T>>` is three deep).
        for (d, refused) in [
            (2, Refused::NotAKey),
            (3, Refused::NotAKey),
            (3, Refused::NestedOptional),
        ] {
            assert!(
                all.iter()
                    .any(|c| c.depth == d && c.refused == Some(refused)),
                "no case of depth {d} is refused as {refused:?}"
            );
        }
        for key in [
            "set<float64>",
            "map<optional<",
            "set<list<",
            "map<map<",
            "set<set<",
        ] {
            assert!(
                all.iter()
                    .any(|c| c.text.starts_with(key) && c.refused == Some(Refused::NotAKey)),
                "no case {key}… is refused as no key"
            );
        }
    }

    #[test]
    fn a_type_is_read_exactly_when_the_oracle_says_it_is_one() {
        for case in cases(3) {
            let read = WrittenType::read(&case.text);
            if !case.well_formed {
                let refused = match case.refused {
                    Some(Refused::NestedOptional) => {
                        matches!(read, Err(TypeRefusal::NestedOptional { .. }))
                    }
                    Some(Refused::NotAKey) => matches!(read, Err(TypeRefusal::NotAKey { .. })),
                    None => false,
                };
                assert!(refused, "{}: {:?}, read {read:?}", case.text, case.refused);
                continue;
            }
            assert_eq!(case.refused, None, "{}", case.text);
            let written = read.unwrap_or_else(|e| panic!("{}: {e:?}", case.text));
            assert_eq!(written.to_string(), case.text, "the printer is the inverse");
            assert_eq!(written.depth(), case.depth, "{}", case.text);
            match written.bounded() {
                Ok(ty) => {
                    assert!(case.every_bound, "{} has a bound left out", case.text);
                    assert_eq!(ty.to_string(), case.text);
                    assert_eq!(ty.written().to_string(), case.text);
                }
                Err(refusal) => {
                    assert!(!case.every_bound, "{}: {refusal:?}", case.text);
                    assert!(
                        matches!(refusal, TypeRefusal::Unbounded { .. }),
                        "{refusal:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn a_legacy_bound_is_the_bracket_on_the_outermost_bounded_type() {
        for case in cases(3).into_iter().filter(|c| c.well_formed) {
            let Some((bare, bracket)) = &case.outer else {
                // A type of no length: an attribute beside it bounds nothing.
                let written = WrittenType::read(&case.text).unwrap();
                assert_eq!(written.outer_bound(), None, "{}", case.text);
                assert!(
                    matches!(
                        written.with_outer_bound(Bound::of(5)),
                        Err(TypeRefusal::NothingToBound { .. })
                    ),
                    "{}",
                    case.text
                );
                continue;
            };
            let written = WrittenType::read(&case.text).unwrap();
            if bracket.is_empty() {
                // The legacy spelling: the attribute supplies the bracket.
                let legacy = written.with_outer_bound(Bound::of(5)).unwrap();
                let expected = case.text.replacen(bare.as_str(), &format!("{bare}[5]"), 1);
                assert_eq!(legacy.to_string(), expected, "{}", case.text);
            } else {
                // Both spellings: refused, even when the numbers agree.
                let agreeing = bracket
                    .trim_matches(|c| c == '[' || c == ']')
                    .parse()
                    .unwrap();
                assert!(
                    matches!(
                        written.with_outer_bound(Bound::of(agreeing)),
                        Err(TypeRefusal::BothForms { .. })
                    ),
                    "{}",
                    case.text
                );
            }
        }
    }

    #[test]
    fn the_legacy_and_the_bracket_spelling_read_as_one_type() {
        let bracket = WrittenType::read("optional<list<string[8]>[4]>").unwrap();
        let legacy = WrittenType::read("optional<list<string[8]>>")
            .unwrap()
            .with_outer_bound(Bound::of(4))
            .unwrap();
        assert_eq!(bracket, legacy);
        assert_eq!(
            legacy.bounded().unwrap().to_string(),
            "optional<list<string[8]>[4]>"
        );
    }

    #[test]
    fn the_outermost_unbounded_type_is_the_place_named() {
        let refusal = WrittenType::read("list<list<string>[4]>")
            .unwrap()
            .bounded();
        assert_eq!(
            refusal,
            Err(TypeRefusal::Unbounded {
                place: "list<list<string>[4]>".into()
            })
        );
        let refusal = WrittenType::read("list<list<string>[4]>[3]")
            .unwrap()
            .bounded();
        assert_eq!(
            refusal,
            Err(TypeRefusal::Unbounded {
                place: "string".into()
            })
        );
    }

    #[test]
    fn a_parameter_is_checked_below_its_outermost_bound_only() {
        let view = WrittenType::read("list<record:Item>").unwrap();
        assert_eq!(view.unbounded_inside(), None);
        let view = WrittenType::read("bytes").unwrap();
        assert_eq!(view.unbounded_inside(), None);
        let inner = WrittenType::read("list<string>").unwrap();
        assert_eq!(
            inner.unbounded_inside(),
            Some(TypeRefusal::Unbounded {
                place: "string".into()
            })
        );
        let through_optional = WrittenType::read("optional<list<bytes>>").unwrap();
        assert_eq!(
            through_optional.unbounded_inside(),
            Some(TypeRefusal::Unbounded {
                place: "bytes".into()
            })
        );
    }

    #[test]
    fn a_named_bound_is_read_and_resolved() {
        let written = WrittenType::read("list<string[merge_text=96]>[shared_parts=64]").unwrap();
        assert_eq!(
            written.to_string(),
            "list<string[merge_text=96]>[shared_parts=64]"
        );
        let resolved =
            written.resolve_limits(&mut |name, n| if name == "merge_text" { 12 } else { n });
        assert_eq!(
            resolved.to_string(),
            "list<string[merge_text=12]>[shared_parts=64]"
        );
        let ty = resolved.bounded().unwrap();
        let ValueType::List { elem, max } = ty else {
            panic!("a list");
        };
        assert_eq!(max, Bound::named("shared_parts", 64));
        assert_eq!(
            *elem,
            ValueType::Text {
                max: Bound::named("merge_text", 12)
            }
        );
    }

    #[test]
    fn whitespace_between_tokens_is_read_and_not_printed() {
        let written = WrittenType::read(" list < string [ 8 ] > [ 4 ] ").unwrap();
        assert_eq!(written.to_string(), "list<string[8]>[4]");
    }

    #[test]
    fn every_malformed_bound_is_refused_as_one() {
        for inside in [
            "0",
            "-1",
            "4294967296",
            "x",
            "",
            "=4",
            "1x=4",
            "n=0",
            "n=",
            "n=4=5",
            "0x10",
        ] {
            let text = format!("string[{inside}]");
            assert!(
                matches!(WrittenType::read(&text), Err(TypeRefusal::BadBound { .. })),
                "{text}: {:?}",
                WrittenType::read(&text)
            );
        }
        assert_eq!(
            WrittenType::read("string[4294967295]").unwrap(),
            WrittenType::Text {
                max: Some(Bound::of(u32::MAX))
            }
        );
    }

    #[test]
    fn a_bracket_on_a_type_of_no_length_is_refused() {
        for text in [
            "uint8[4]",
            "bool[1]",
            "enum:Level[2]",
            "optional<string[8]>[2]",
        ] {
            assert!(
                matches!(
                    WrittenType::read(text),
                    Err(TypeRefusal::BoundOnUnboundable { .. })
                ),
                "{text}: {:?}",
                WrittenType::read(text)
            );
        }
    }

    #[test]
    fn a_text_that_is_no_type_is_refused_by_what_it_lacks() {
        let unknown =
            |text: &str| matches!(WrittenType::read(text), Err(TypeRefusal::Unknown { .. }));
        let malformed =
            |text: &str| matches!(WrittenType::read(text), Err(TypeRefusal::Malformed { .. }));
        assert!(unknown("strin[8]"));
        assert!(unknown("list<int65>[3]"));
        assert!(unknown(""));
        assert!(unknown("enum:"));
        assert!(unknown("record:9x"));
        assert!(malformed("list<int64"));
        assert!(malformed("list int64"));
        assert!(malformed("optional int64"));
        assert!(malformed("string[8"));
        assert!(malformed("enum Level"));
        assert!(malformed("int64 int64"));
        assert!(malformed("list<int64>[3]>"));
    }

    /// A list states its lower count before `..` in its one bracket
    /// (docs/adr/0086, section 15.2), a named bound after it, at any depth; a
    /// lower count of zero is the list that states none, and is not printed.
    #[test]
    fn a_list_states_its_lower_count_beside_its_bound() {
        let read = |text: &str| WrittenType::read(text).unwrap().bounded().unwrap();
        let ValueType::List { max, .. } = read("list<uint8>[3..8]") else {
            panic!("a list");
        };
        assert_eq!(max, Bound::of(8).at_least(3));
        assert_eq!(read("list<uint8>[3..8]").to_string(), "list<uint8>[3..8]");
        assert_eq!(
            read("list<uint8>[ 3 .. 8 ]").to_string(),
            "list<uint8>[3..8]"
        );
        // `[M..M]`: exactly M.
        assert_eq!(read("list<uint8>[2..2]").to_string(), "list<uint8>[2..2]");
        assert_eq!(read("list<uint8>[0..8]"), read("list<uint8>[8]"));
        assert_eq!(read("list<uint8>[0..8]").to_string(), "list<uint8>[8]");
        assert_ne!(read("list<uint8>[1..8]"), read("list<uint8>[8]"));
        let ValueType::List { max, .. } = read("list<record:Op>[1..shared_parts=64]") else {
            panic!("a list");
        };
        assert_eq!(max, Bound::named("shared_parts", 64).at_least(1));
        assert_eq!(
            read("list<record:Op>[1..shared_parts=64]").to_string(),
            "list<record:Op>[1..shared_parts=64]"
        );
        assert_eq!(
            read("list<list<string[8]>[1..4]>[2..3]").to_string(),
            "list<list<string[8]>[1..4]>[2..3]"
        );
        // A limit name that holds `..` keeps the reading it had.
        assert_eq!(
            read("list<uint8>[a..b=4]"),
            ValueType::List {
                elem: Box::new(ValueType::Scalar(SceType::Uint8)),
                max: Bound::named("a..b", 4),
            }
        );
    }

    /// Each lower count that leaves no type, or that no reader reads in a
    /// bracket, is refused as what it breaks (docs/adr/0086, section 15.2).
    #[test]
    fn an_ill_formed_lower_count_is_refused_by_what_it_breaks() {
        for text in [
            "list<uint8>[4..3]",
            "list<uint8>[9..n=8]",
            "list<list<uint8>[3..2]>[4]",
        ] {
            assert!(
                matches!(
                    WrittenType::read(text),
                    Err(TypeRefusal::CountPastBound { .. })
                ),
                "{text}: {:?}",
                WrittenType::read(text)
            );
        }
        assert_eq!(
            WrittenType::read("list<uint8>[4..3]"),
            Err(TypeRefusal::CountPastBound {
                place: "list<uint8>[4..3]".into(),
                least: 4,
                most: 3,
            })
        );
        for inside in [
            "-1..3",
            "..3",
            "3..",
            "x..3",
            "3..0",
            "4294967296..4294967295",
            "1..2..3",
        ] {
            let text = format!("list<uint8>[{inside}]");
            assert!(
                matches!(WrittenType::read(&text), Err(TypeRefusal::BadBound { .. })),
                "{text}: {:?}",
                WrittenType::read(&text)
            );
        }
        for text in ["string[1..8]", "bytes[0..4]", "list<string[1..8]>[3]"] {
            assert!(
                matches!(
                    WrittenType::read(text),
                    Err(TypeRefusal::CountMisplaced {
                        why: CountPlace::Length,
                        ..
                    })
                ),
                "{text}: {:?}",
                WrittenType::read(text)
            );
        }
        assert!(matches!(
            WrittenType::read("uint8[1..2]"),
            Err(TypeRefusal::BoundOnUnboundable { .. })
        ));
    }

    /// A build that moves a named bound below the lower count leaves a type
    /// with no value, refused where every bound is required; the lower count
    /// itself no build moves (docs/adr/0086, section 15.2).
    #[test]
    fn a_limit_moved_below_the_lower_count_leaves_no_type() {
        let written = WrittenType::read("list<uint8>[3..n=8]").unwrap();
        let moved = written.clone().resolve_limits(&mut |_, _| 5);
        assert_eq!(moved.to_string(), "list<uint8>[3..n=5]");
        assert!(moved.bounded().is_ok());
        let below = written.resolve_limits(&mut |_, _| 2);
        assert_eq!(
            below.bounded(),
            Err(TypeRefusal::CountPastBound {
                place: "list<uint8>[3..n=2]".into(),
                least: 3,
                most: 2,
            })
        );
    }

    /// A place filled an element at a time finds the outermost lower count
    /// its own type states, at any depth (docs/adr/0086, section 15.7).
    #[test]
    fn a_lower_count_in_a_built_place_is_found_at_any_depth() {
        let found = |text: &str| WrittenType::read(text).unwrap().lower_count_inside();
        assert_eq!(found("list<uint8>[8]"), None);
        assert_eq!(found("list<uint8>[0..8]"), None);
        assert_eq!(found("optional<list<uint8>[8]>"), None);
        assert_eq!(
            found("list<uint8>[1..8]"),
            Some(TypeRefusal::CountMisplaced {
                place: "list<uint8>[1..8]".into(),
                why: CountPlace::Built,
            })
        );
        assert_eq!(
            found("optional<list<list<uint8>[2..3]>[4]>"),
            Some(TypeRefusal::CountMisplaced {
                place: "list<uint8>[2..3]".into(),
                why: CountPlace::Built,
            })
        );
        // A list with no bracket, a parameter's, states no lower count.
        assert_eq!(found("list<uint8>"), None);
    }

    /// The replacement a refusal of a misplaced lower count offers is the text
    /// as written with every lower count removed, nothing else moved
    /// (docs/adr/0086, section 15.13).
    #[test]
    fn a_lower_count_is_removed_from_the_spelling_it_stands_in() {
        assert_eq!(
            without_lower_counts("list&lt;uint8&gt;[1..3]"),
            "list&lt;uint8&gt;[3]"
        );
        assert_eq!(
            without_lower_counts("list<list<string[8]>[1..4]>[2..n=3]"),
            "list<list<string[8]>[4]>[n=3]"
        );
        assert_eq!(without_lower_counts("string[1..8]"), "string[8]");
        assert_eq!(without_lower_counts("list<uint8>[3]"), "list<uint8>[3]");
        // A limit name that holds `..` is no lower count.
        assert_eq!(
            without_lower_counts("list<uint8>[a..b=4]"),
            "list<uint8>[a..b=4]"
        );
        // What it gives is read as the type without its lower counts.
        assert_eq!(
            WrittenType::read(&without_lower_counts("list<list<uint8>[1..2]>[1..3]"))
                .unwrap()
                .lower_count_inside(),
            None
        );
    }

    #[test]
    fn the_aliases_a_type_names_are_found_at_every_depth() {
        let written = WrittenType::read("list<optional<list<record:Item>[2]>>[3]").unwrap();
        assert_eq!(written.record_aliases(), ["Item"]);
        let written = WrittenType::read("optional<list<enum:Level>[2]>").unwrap();
        assert_eq!(written.enum_aliases(), ["Level"]);
    }

    // ── The narrowing onto today's lowerings ──────────────────────────────

    #[test]
    fn an_entry_is_a_leaf_or_an_optional_leaf_and_names_any_composition() {
        let read = |t: &str| WrittenType::read(t).unwrap().bounded().unwrap();
        assert_eq!(
            read("string[8]").entry(),
            Ok((EntryType::Scalar(SceType::String), Some(&Bound::of(8))))
        );
        assert_eq!(
            read("optional<bytes[n=4]>").entry(),
            Ok((
                EntryType::Optional {
                    elem: SceType::Bytes
                },
                Some(&Bound::named("n", 4))
            ))
        );
        assert_eq!(
            read("enum:Level").entry(),
            Ok((EntryType::Scalar(enum_ty("Level")), None))
        );
        for (text, place, constructor) in [
            ("list<uint8>[2]", "list<uint8>[2]", "list"),
            ("record:Item", "record:Item", "record"),
            ("optional<list<uint8>[2]>", "list<uint8>[2]", "list"),
            ("optional<record:Item>", "record:Item", "record"),
        ] {
            assert_eq!(
                read(text).entry(),
                Err(Composition {
                    place: place.into(),
                    constructor: constructor.into()
                }),
                "{text}"
            );
        }
    }

    #[test]
    fn a_record_is_sized_by_the_enums_its_own_document_names() {
        let mut item_scope = TypeScope::default();
        item_scope.enums.insert(
            "Level".into(),
            closed_enum(SceType::Uint16, &[("low", 0), ("critical", 300)]),
        );
        // The document that holds the record calls another enum `Level`.
        let mut outer = TypeScope::default();
        outer
            .enums
            .insert("Level".into(), closed_enum(SceType::Uint16, &[("a", 0)]));
        outer.records.insert(
            "Item".into(),
            ScopedRecord {
                identity: "item.scxml".into(),
                name: "item".into(),
                fields: vec![("level".into(), ValueType::Scalar(enum_ty("Level")))],
                scope: item_scope,
                added: Default::default(),
                lineage: Default::default(),
                blobs: Default::default(),
            },
        );
        let item = ValueType::Record {
            alias: "Item".into(),
        };
        // `{"level":"critical"}`: the braces, the quoted key and its colon, and
        // the longest name of the record's own enum, quoted.
        assert_eq!(json_max_len(&item, &outer), Ok(2 + (2 + 5 + 1) + (2 + 8)));
        // The map's head, the key, and `critical`'s number 300 with its head.
        assert_eq!(cbor_max_len(&item, &outer), Ok(1 + (1 + 5) + 3));
        assert_eq!(contains_itself("Item", &outer), None);
    }

    #[test]
    fn an_optional_is_found_at_every_depth() {
        let read = |t: &str| WrittenType::read(t).unwrap().bounded().unwrap();
        assert!(read("optional<int64>").holds_optional());
        assert!(read("list<optional<uint16>>[2]").holds_optional());
        assert!(read("list<list<optional<bool>>[2]>[2]").holds_optional());
        assert!(!read("list<list<uint8>[2]>[2]").holds_optional());
        assert!(!read("record:Item").holds_optional());
    }

    #[test]
    fn a_type_crosses_the_ast_in_one_shape_its_bounds_inside_it() {
        let read = |t: &str| WrittenType::read(t).unwrap().bounded().unwrap();
        let json = |t: &str| serde_json::to_value(read(t)).unwrap();
        assert_eq!(json("int64"), serde_json::json!("int64"));
        assert_eq!(json("string[n=8]"), serde_json::json!({"string": 8}));
        assert_eq!(json("bytes[4]"), serde_json::json!({"bytes": 4}));
        assert_eq!(
            json("optional<int64>"),
            serde_json::json!({"optional": "int64"})
        );
        assert_eq!(json("record:Item"), serde_json::json!({"record": "Item"}));
        assert_eq!(
            json("list<list<string[8]>[4]>[3]"),
            serde_json::json!({"list": {"list": {"string": 8}, "max": 4}, "max": 3})
        );
        // A lower count stands beside the bound, and one of zero is not
        // written (docs/adr/0086, section 15.3).
        assert_eq!(
            json("list<list<uint8>[1..4]>[2..n=3]"),
            serde_json::json!({"list": {"list": "uint8", "max": 4, "min": 1}, "max": 3, "min": 2})
        );
        assert_eq!(
            json("list<uint8>[0..3]"),
            serde_json::json!({"list": "uint8", "max": 3})
        );
    }

    #[test]
    fn a_slot_holds_what_its_lowerings_hold_and_names_any_composition() {
        // The oracle, from the text the enumeration built: every leaf is held;
        // a list of a fixed-width number, `bool` or a record is held; an
        // optional over any leaf is held; anything else is a composition named
        // by its element. A map and a set are held by no slot yet, named by
        // themselves (docs/adr/0108, D10).
        let held_list_elements = ["uint8", "int64", "float64", "bool", "record:Item"];
        let expected = |text: &str| -> Result<(), String> {
            if text.starts_with("map<") || text.starts_with("set<") {
                return Err(text.to_string());
            }
            if let Some(inner) = text
                .strip_prefix("optional<")
                .and_then(|t| t.strip_suffix('>'))
            {
                let leaf = LEAVES
                    .iter()
                    .any(|(leaf, _)| inner == *leaf || inner.strip_prefix(leaf) == Some("[8]"));
                return if leaf { Ok(()) } else { Err(inner.to_string()) };
            }
            if let Some(rest) = text.strip_prefix("list<") {
                let inner = rest
                    .trim_end_matches("[3]")
                    .strip_suffix('>')
                    .expect("a list's element is closed");
                return if held_list_elements.contains(&inner) {
                    Ok(())
                } else {
                    Err(inner.to_string())
                };
            }
            Ok(())
        };
        let mut held = 0;
        let mut refused = 0;
        for case in cases(3).into_iter().filter(|c| c.well_formed) {
            let ty = WrittenType::read(&case.text).unwrap();
            let view = ty.slot_view().map(|_| ()).map_err(|c| c.place);
            assert_eq!(view, expected(&case.text), "{}", case.text);
            if view.is_ok() {
                held += 1;
                assert_eq!(WrittenType::from_attr(&case.text), Some(ty.clone()));
            } else {
                refused += 1;
                assert_eq!(WrittenType::from_attr(&case.text), None, "{}", case.text);
            }
        }
        assert!(held > 0 && refused > 0, "{held} held, {refused} refused");
    }

    #[test]
    fn the_outer_bound_of_a_slot_is_split_off_and_folds_back() {
        for case in cases(3).into_iter().filter(|c| c.well_formed) {
            let ty = WrittenType::read(&case.text).unwrap();
            let outer = ty.outer_bound().cloned().flatten();
            let (bare, bound) = ty.clone().split_outer_bound();
            assert_eq!(bound, outer, "{}", case.text);
            assert_eq!(ty.stated_outer_bound(), outer.as_ref(), "{}", case.text);
            assert_eq!(ty.without_outer_bound(), bare, "{}", case.text);
            assert_eq!(bare.outer_bound().cloned().flatten(), None, "{}", case.text);
            match bound {
                Some(bound) => assert_eq!(bare.with_outer_bound(bound), Ok(ty), "{}", case.text),
                None => assert_eq!(bare, ty, "{}", case.text),
            }
        }
    }

    #[test]
    fn a_scalar_is_one_type_and_reads_back_as_that_scalar() {
        let scalars = [
            SceType::Uint8,
            SceType::Uint64,
            SceType::Int32,
            SceType::Float64,
            SceType::Bool,
            SceType::String,
            SceType::Bytes,
            enum_ty("Level"),
        ];
        for t in scalars {
            let ty = WrittenType::of_scalar(t.clone());
            assert_eq!(ty.scalar(), Some(&t), "{t:?}");
            assert_eq!(
                matches!(ty, WrittenType::Scalar(_)),
                !matches!(t, SceType::String | SceType::Bytes),
                "a text or a byte string is never a Scalar: {t:?}"
            );
            assert_eq!(ty.is_append_buffer(), matches!(t, SceType::Bytes), "{t:?}");
            assert_eq!(ty.list_elem(), None);
            assert_eq!(ty.record_alias(), None);
            assert_eq!(ty.optional_elem(), None);
            assert_eq!(WrittenType::from_attr(&ty.as_attr()), Some(ty.clone()));
        }
        let list = WrittenType::read("list<record:Item>").unwrap();
        assert_eq!(
            list.list_elem().and_then(WrittenType::record_alias),
            Some("Item")
        );
        assert!(list.is_append_buffer());
        assert_eq!(list.scalar(), None);
        let optional = WrittenType::read("optional<string>").unwrap();
        assert_eq!(
            optional.optional_elem().and_then(WrittenType::scalar),
            Some(&SceType::String)
        );
        assert_eq!(optional.scalar(), None);
        assert_eq!(optional.record_alias(), None);
    }

    #[test]
    fn a_type_with_no_bound_crosses_the_ast_in_the_shape_it_had_before_bounds() {
        let json = |t: &str| serde_json::to_value(WrittenType::read(t).unwrap()).unwrap();
        assert_eq!(json("string"), serde_json::json!("string"));
        assert_eq!(json("bytes"), serde_json::json!("bytes"));
        assert_eq!(json("list<int64>"), serde_json::json!({"list": "int64"}));
        assert_eq!(
            json("optional<record:Item>"),
            serde_json::json!({"optional": {"record": "Item"}})
        );
        assert_eq!(json("string[8]"), serde_json::json!({"string": 8}));
        assert_eq!(
            json("list<uint8>[2]"),
            serde_json::json!({"list": "uint8", "max": 2})
        );
    }

    // ── The size calculus ─────────────────────────────────────────────────

    /// A table of records, enums and unions.
    #[derive(Default)]
    struct Table {
        records: BTreeMap<String, Vec<(String, ValueType)>>,
        enums: BTreeMap<String, ScopedEnum>,
        unions: BTreeMap<String, ScopedUnion>,
    }

    impl TypeEnv for Table {
        fn record_fields(&self, alias: &str) -> Option<Vec<(String, ValueType)>> {
            self.records.get(alias).cloned()
        }
        fn enum_type(&self, alias: &str) -> Option<&ScopedEnum> {
            self.enums.get(alias)
        }
        fn union_type(&self, alias: &str) -> Option<&ScopedUnion> {
            self.unions.get(alias)
        }
    }

    fn ty(text: &str) -> ValueType {
        WrittenType::read(text).unwrap().bounded().unwrap()
    }

    /// The tree's own batch item (docs/adr/0086, section 14.1).
    fn table() -> Table {
        let mut table = Table::default();
        table.enums.insert(
            "SignalLevel".into(),
            closed_enum(SceType::Uint8, &[("low", 0), ("medium", 1), ("high", 2)]),
        );
        // A closed enum whose longest number is a negative one, and an open
        // enum, which holds numbers no variant declares.
        table.enums.insert(
            "Reading".into(),
            closed_enum(SceType::Int8, &[("none", -25), ("some", 3)]),
        );
        table.enums.insert(
            "Code".into(),
            open_enum(SceType::Uint16, &[("ok", 0), ("busy", 1)]),
        );
        table.records.insert(
            "Item".into(),
            vec![
                ("id".into(), ty("uint32")),
                ("amount".into(), ty("int64")),
                ("label".into(), ty("string[8]")),
                ("level".into(), ty("enum:SignalLevel")),
                ("due".into(), ty("optional<int64>")),
                ("blob".into(), ty("bytes[4]")),
                ("tags".into(), ty("list<string[8]>[4]")),
            ],
        );
        table
    }

    /// Each row of `tests/fixtures/value_type_sizes.json`, the sizes written
    /// out by hand, is what the calculus answers.
    #[test]
    fn each_constructor_has_the_size_the_table_states() {
        let env = union_table();
        let path =
            std::path::Path::new(crate::PACKAGE_DIR).join("tests/fixtures/value_type_sizes.json");
        let table: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
        let sizes = table["sizes"].as_array().expect("the rows");
        assert!(!sizes.is_empty(), "no size to judge");
        for row in sizes {
            let text = row["type"].as_str().expect("a row names its type");
            let t = ty(text);
            assert_eq!(
                (
                    json_max_len(&t, &env).unwrap(),
                    cbor_max_len(&t, &env).unwrap()
                ),
                (
                    row["json"].as_u64().expect("J"),
                    row["cbor"].as_u64().expect("C")
                ),
                "{text}"
            );
        }
    }

    #[test]
    fn a_cbor_head_is_as_long_as_its_argument_needs() {
        for (n, len) in [
            (0, 1),
            (23, 1),
            (24, 2),
            (255, 2),
            (256, 3),
            (65_535, 3),
            (65_536, 5),
            (u64::from(u32::MAX), 5),
            (u64::from(u32::MAX) + 1, 9),
            (u64::MAX, 9),
        ] {
            assert_eq!(cbor_head_len(n), len, "{n}");
        }
    }

    #[test]
    fn an_integer_is_as_long_on_cbor_as_the_argument_of_its_head() {
        let u64_max = i128::from(u64::MAX);
        for (n, len) in [
            (0, Some(1)),
            (23, Some(1)),
            (24, Some(2)),
            (-1, Some(1)),
            // Below zero the argument is `-1 - n`: -24 is written as 23.
            (-24, Some(1)),
            (-25, Some(2)),
            (-256, Some(2)),
            (-257, Some(3)),
            (u64_max, Some(9)),
            (-u64_max - 1, Some(9)),
            (u64_max + 1, None),
            (-u64_max - 2, None),
        ] {
            assert_eq!(cbor_integer_len(n), len, "{n}");
        }
    }

    /// `C` of `enum:E`, `E` alone in its table.
    fn enum_cbor_len(enumeration: ScopedEnum) -> Result<u64, SizeError> {
        let mut env = Table::default();
        env.enums.insert("E".into(), enumeration);
        cbor_max_len(&ValueType::Scalar(enum_ty("E")), &env)
    }

    #[test]
    fn a_closed_enum_is_as_long_on_cbor_as_its_longest_declared_number() {
        let digits: [(&str, i128); 4] = [("a", 0), ("b", 1), ("c", 2), ("d", 3)];
        assert_eq!(enum_cbor_len(closed_enum(SceType::Uint8, &digits)), Ok(1));
        assert_eq!(
            enum_cbor_len(closed_enum(SceType::Uint8, &[("a", 0), ("b", 24)])),
            Ok(2)
        );
        // Three bytes, not the five of a uint32.
        assert_eq!(
            enum_cbor_len(closed_enum(SceType::Uint32, &[("a", 0), ("b", 256)])),
            Ok(3)
        );
        // Major type 1: -25 is written with the argument 24.
        assert_eq!(
            enum_cbor_len(closed_enum(SceType::Int8, &[("a", -25), ("b", 3)])),
            Ok(2)
        );
        assert_eq!(
            enum_cbor_len(closed_enum(SceType::Int8, &[("a", -24), ("b", 3)])),
            Ok(1)
        );
    }

    #[test]
    fn an_open_enum_is_as_long_on_cbor_as_its_underlying_type() {
        let small: &[(&str, i128)] = &[("a", 0), ("b", 1)];
        let large: &[(&str, i128)] = &[("a", 0), ("b", 200)];
        for variants in [small, large] {
            assert_eq!(
                enum_cbor_len(open_enum(SceType::Uint8, variants)),
                Ok(2),
                "{variants:?}"
            );
        }
        assert_eq!(enum_cbor_len(open_enum(SceType::Int32, &[("a", 0)])), Ok(5));
    }

    #[test]
    fn an_enum_whose_numbers_no_head_holds_has_no_cbor_size() {
        assert_eq!(
            enum_cbor_len(closed_enum(
                SceType::Uint64,
                &[("a", i128::from(u64::MAX) + 1)]
            )),
            Err(SizeError::Overflow)
        );
        let unresolved: Result<u64, SizeError> = Err(SizeError::Unresolved { alias: "E".into() });
        // A closed enum with no variant was not read from its document.
        assert_eq!(enum_cbor_len(closed_enum(SceType::Uint8, &[])), unresolved);
        // An enum whose numbers are an enum is not resolved, not recursed into.
        assert_eq!(
            enum_cbor_len(open_enum(enum_ty("E"), &[("a", 0)])),
            unresolved
        );
    }

    // An independent writer of the largest value of a type: each runtime's
    // writer spells a value so, and a size that is only an upper bound would
    // differ from its length (docs/adr/0086, section 2.3).

    fn maximal_json(t: &ValueType, env: &Table) -> String {
        match t {
            ValueType::Scalar(s) => match s {
                SceType::Uint8 => "255".into(),
                SceType::Uint16 => "65535".into(),
                SceType::Uint32 => "4294967295".into(),
                SceType::Int8 => "-128".into(),
                SceType::Int16 => "-32768".into(),
                SceType::Int32 => "-2147483648".into(),
                SceType::Uint64 => "\"18446744073709551615\"".into(),
                SceType::Int64 => "\"-9223372036854775808\"".into(),
                SceType::Float32 => small_band_text(f64::from(-f32::from_bits(0x35a5_b36d))),
                SceType::Float64 => small_band_text(-f64::from_bits(0x3eb4_b66d_c01e_c6fb)),
                SceType::Bool => "false".into(),
                SceType::Enum(r) => {
                    let variants = &env.enums[&r.alias].variants;
                    let longest = variants.iter().max_by_key(|v| v.name.len()).unwrap();
                    format!("\"{}\"", longest.name)
                }
                SceType::String | SceType::Bytes => unreachable!("never a scalar"),
            },
            ValueType::Text { max } | ValueType::Regexp { max } | ValueType::Bytes { max } => {
                format!("\"{}\"", "\\u0001".repeat(max.max as usize))
            }
            ValueType::Optional { elem } => {
                let present = maximal_json(elem, env);
                if present.len() >= 4 {
                    present
                } else {
                    "null".into()
                }
            }
            ValueType::List { elem, max } => {
                let one = maximal_json(elem, env);
                format!("[{}]", vec![one; max.max as usize].join(","))
            }
            ValueType::Record { alias } => {
                let members: Vec<String> = env.records[alias]
                    .iter()
                    .map(|(id, f)| format!("\"{id}\":{}", maximal_json(f, env)))
                    .collect();
                format!("{{{}}}", members.join(","))
            }
            // The longest of the cases, each the tag beside the case's fields
            // (docs/adr/0092, section 2.1). The cases' records here hold no
            // enum, so the table reads their fields as their own scope would.
            ValueType::Union { alias } => {
                let union = &env.unions[alias];
                union
                    .cases
                    .iter()
                    .map(|case| {
                        let mut members =
                            vec![format!("\"{}\":\"{}\"", union.tag, case.variant.name)];
                        if let Some(record) = &case.record {
                            members.extend(
                                union.scope.records[record]
                                    .fields
                                    .iter()
                                    .map(|(id, f)| format!("\"{id}\":{}", maximal_json(f, env))),
                            );
                        }
                        format!("{{{}}}", members.join(","))
                    })
                    .max_by_key(String::len)
                    .unwrap()
            }
            ValueType::Map { .. } | ValueType::Set { .. } => {
                unreachable!("{NO_MAP_WIRE_FORM}")
            }
            ValueType::Decimal(decimal) => maximal_decimal_text(*decimal),
            // One member whose text fills what `{"":""}` leaves.
            ValueType::JsonObject(object) => {
                format!("{{\"\":\"{}\"}}", "a".repeat(object.bytes.max as usize - 7))
            }
            ValueType::Inductive { .. } => unreachable!("{NO_MEMBER_IN_TABLE}"),
            ValueType::Param { .. } => unreachable!("{NO_PARAMETER_VALUE}"),
        }
    }

    /// Why the writers of a largest value below meet no member of an
    /// inductive document: the table holds none, and the size of one is
    /// refused as a type that holds itself (docs/adr/0164, D2).
    const NO_MEMBER_IN_TABLE: &str = "the table holds no member of an inductive document";

    /// Why the writers of a largest value below meet no map: a map has no
    /// wire form yet (docs/adr/0108, D7), and its size is refused by name
    /// (`a_map_has_no_wire_form_and_no_grammar`).
    const NO_MAP_WIRE_FORM: &str =
        "no type the sizes are held to holds a map, which has no wire form";

    /// Why the writers below meet no type parameter: its values are its
    /// instance's (docs/adr/0166, D5), and its size is refused by name.
    const NO_PARAMETER_VALUE: &str =
        "no type the sizes are held to holds a type parameter, whose values are its instance's";

    /// A negative double between -1e-5 and -1e-6 as ECMAScript's
    /// Number::toString spells it: `-0.00000` and then its shortest digits.
    fn small_band_text(x: f64) -> String {
        let scientific = format!("{:e}", -x);
        let (mantissa, exponent) = scientific.split_once('e').unwrap();
        assert_eq!(exponent, "-6", "{x} is in the band from 1e-6 to 1e-5");
        let digits: String = mantissa.chars().filter(char::is_ascii_digit).collect();
        assert_eq!(digits.len(), 17, "{x} needs seventeen digits");
        format!("-0.00000{digits}")
    }

    #[test]
    fn a_number_is_spelled_at_most_as_long_as_its_size() {
        // The longest spelling of each of ECMAScript's four notations, for a
        // negative value of at most seventeen digits (ARCHITECTURE.md, "JSON
        // Number Text"): a whole value below 1e21, a fraction above 1, a
        // fraction in the band from 1e-6 to 1, and `d.ddde-nnn`.
        let digits = 17;
        let whole = 1 + 21;
        let above_one = 1 + digits + 1;
        let small_band = 1 + "0.00000".len() + digits;
        let exponent_double = 1 + 1 + 1 + (digits - 1) + 2 + 3;
        let exponent_single = 1 + 1 + 1 + (digits - 1) + 2 + 2;
        let env = table();
        for (text, exponent) in [("float64", exponent_double), ("float32", exponent_single)] {
            let longest = [whole, above_one, small_band, exponent]
                .into_iter()
                .max()
                .unwrap();
            assert_eq!(
                json_max_len(&ty(text), &env).unwrap(),
                longest as u64,
                "{text}"
            );
        }
        assert_eq!(small_band, 25);
    }

    fn cbor_head(major: u8, n: u64) -> Vec<u8> {
        let m = major << 5;
        match n {
            0..=23 => vec![m | n as u8],
            24..=0xff => vec![m | 24, n as u8],
            0x100..=0xffff => {
                let mut v = vec![m | 25];
                v.extend((n as u16).to_be_bytes());
                v
            }
            0x1_0000..=0xffff_ffff => {
                let mut v = vec![m | 26];
                v.extend((n as u32).to_be_bytes());
                v
            }
            _ => {
                let mut v = vec![m | 27];
                v.extend(n.to_be_bytes());
                v
            }
        }
    }

    /// The canonical text of the decimal of least coefficient, `-(10^p - 1)` at
    /// scale `s`, as a JSON string (docs/adr/0162, D9): its sign, its integer
    /// digits or a lone `0`, and its point and fraction.
    fn maximal_decimal_text(decimal: DecimalType) -> String {
        let (p, s) = (
            usize::from(decimal.precision()),
            usize::from(decimal.scale()),
        );
        let integer = if p > s {
            "9".repeat(p - s)
        } else {
            "0".to_string()
        };
        let fraction = if s > 0 {
            format!(".{}", "9".repeat(s))
        } else {
            String::new()
        };
        format!("\"-{integer}{fraction}\"")
    }

    /// The decimal fraction of the decimal of least coefficient (docs/adr/0162,
    /// D8): tag 4, an array of two, the exponent `-s`, and the mantissa
    /// `-(10^p - 1)`, of major type 1 where its argument fits 64 bits and a
    /// negative bignum of no leading zero byte where it does not.
    fn maximal_decimal_cbor(decimal: DecimalType) -> Vec<u8> {
        let mut v = vec![0xc4, 0x82];
        v.extend(match decimal.scale() {
            0 => cbor_head(0, 0),
            s => cbor_head(1, u64::from(s) - 1),
        });
        let argument = 10u128.pow(u32::from(decimal.precision())) - 2;
        match u64::try_from(argument) {
            Ok(n) => v.extend(cbor_head(1, n)),
            Err(_) => {
                let bytes: Vec<u8> = argument
                    .to_be_bytes()
                    .into_iter()
                    .skip_while(|b| *b == 0)
                    .collect();
                v.push(0xc3);
                v.extend(cbor_head(2, bytes.len() as u64));
                v.extend(bytes);
            }
        }
        v
    }

    fn maximal_cbor(t: &ValueType, env: &Table) -> Vec<u8> {
        match t {
            ValueType::Scalar(s) => match s {
                SceType::Uint8 => cbor_head(0, 255),
                SceType::Uint16 => cbor_head(0, 65_535),
                SceType::Uint32 => cbor_head(0, u64::from(u32::MAX)),
                SceType::Uint64 => cbor_head(0, u64::MAX),
                SceType::Int8 => cbor_head(1, 127),
                SceType::Int16 => cbor_head(1, 32_767),
                SceType::Int32 => cbor_head(1, 2_147_483_647),
                SceType::Int64 => cbor_head(1, i64::MAX as u64),
                // A single no half holds; a double no single holds.
                SceType::Float32 => {
                    let mut v = vec![0xfa];
                    v.extend(0.1f32.to_be_bytes());
                    v
                }
                SceType::Float64 => {
                    let mut v = vec![0xfb];
                    v.extend(0.1f64.to_be_bytes());
                    v
                }
                SceType::Bool => vec![0xf4],
                SceType::Enum(r) => {
                    let enumeration = &env.enums[&r.alias];
                    if enumeration.strict {
                        // The declared number whose argument is greatest.
                        let (major, argument) = enumeration
                            .variants
                            .iter()
                            .map(|v| {
                                if v.value < 0 {
                                    (1u8, (-1 - v.value) as u64)
                                } else {
                                    (0u8, v.value as u64)
                                }
                            })
                            .max_by_key(|&(_, argument)| argument)
                            .unwrap();
                        cbor_head(major, argument)
                    } else {
                        maximal_cbor(&ValueType::Scalar(enumeration.underlying.clone()), env)
                    }
                }
                SceType::String | SceType::Bytes => unreachable!("never a scalar"),
            },
            ValueType::Text { max } | ValueType::Regexp { max } => {
                let mut v = cbor_head(3, u64::from(max.max));
                v.resize(v.len() + max.max as usize, b'a');
                v
            }
            ValueType::Bytes { max } => {
                let mut v = cbor_head(2, u64::from(max.max));
                v.resize(v.len() + max.max as usize, 0xff);
                v
            }
            ValueType::Optional { elem } => {
                let present = maximal_cbor(elem, env);
                if present.is_empty() {
                    vec![0xf6]
                } else {
                    present
                }
            }
            ValueType::List { elem, max } => {
                let mut v = cbor_head(4, u64::from(max.max));
                for _ in 0..max.max {
                    v.extend(maximal_cbor(elem, env));
                }
                v
            }
            ValueType::Record { alias } => {
                let fields = &env.records[alias];
                let mut v = cbor_head(5, fields.len() as u64);
                for (id, f) in fields {
                    v.extend(cbor_head(3, id.len() as u64));
                    v.extend(id.as_bytes());
                    v.extend(maximal_cbor(f, env));
                }
                v
            }
            // The longest of the cases, each a map of the tag, whose value is
            // the variant's declared number, and the case's fields
            // (docs/adr/0092, section 5.3).
            ValueType::Union { alias } => {
                let union = &env.unions[alias];
                union
                    .cases
                    .iter()
                    .map(|case| {
                        let fields: &[(String, ValueType)] = match &case.record {
                            Some(record) => &union.scope.records[record].fields,
                            None => &[],
                        };
                        let mut v = cbor_head(5, 1 + fields.len() as u64);
                        v.extend(cbor_head(3, union.tag.len() as u64));
                        v.extend(union.tag.as_bytes());
                        let number = case.variant.value;
                        v.extend(if number < 0 {
                            cbor_head(1, (-1 - number) as u64)
                        } else {
                            cbor_head(0, number as u64)
                        });
                        for (id, f) in fields {
                            v.extend(cbor_head(3, id.len() as u64));
                            v.extend(id.as_bytes());
                            v.extend(maximal_cbor(f, env));
                        }
                        v
                    })
                    .max_by_key(Vec::len)
                    .unwrap()
            }
            ValueType::Map { .. } | ValueType::Set { .. } => {
                unreachable!("{NO_MAP_WIRE_FORM}")
            }
            ValueType::Decimal(decimal) => maximal_decimal_cbor(*decimal),
            ValueType::JsonObject(_) => {
                let text = maximal_json(t, env);
                let mut v = cbor_head(3, text.len() as u64);
                v.extend(text.as_bytes());
                v
            }
            ValueType::Inductive { .. } => unreachable!("{NO_MEMBER_IN_TABLE}"),
            ValueType::Param { .. } => unreachable!("{NO_PARAMETER_VALUE}"),
        }
    }

    #[test]
    fn the_sizes_are_the_lengths_of_a_maximal_value() {
        let env = table();
        for text in [
            "uint8",
            "int16",
            "uint64",
            "float32",
            "float64",
            "bool",
            "enum:SignalLevel",
            "enum:Reading",
            "enum:Code",
            "list<enum:Code>[2]",
            "string[8]",
            "bytes[300]",
            "optional<int64>",
            "optional<bool>",
            "record:Item",
            "list<record:Item>[3]",
            "list<list<uint8>[2]>[2]",
            "list<enum:SignalLevel>[2]",
            "list<optional<uint16>>[2]",
            "optional<list<uint8>[2]>",
            "list<list<string[8]>[4]>[3]",
            "list<string[30]>[24]",
            // docs/adr/0162, D8 and D9: at the edges of the exponent's one-byte
            // head, of an integer mantissa and of 128 bits.
            "decimal(9, 2)",
            "decimal(1, 0)",
            "decimal(1, 1)",
            "decimal(24, 24)",
            "decimal(25, 25)",
            "decimal(19, 0)",
            "decimal(20, 0)",
            "decimal(38, 0)",
            "decimal(38, 38)",
            "optional<decimal(5, 3)>",
            "list<decimal(9, 2)>[2]",
            // docs/adr/0163, "Amendment (2026-12-25)", A9: at the edges of the
            // head of a text of 24 and of 256 bytes.
            "json_object[23, depth 1, members 1]",
            "json_object[24, depth 1, members 1]",
            "optional<json_object[256, depth 4, members 8]>",
        ] {
            let t = ty(text);
            assert_eq!(
                json_max_len(&t, &env).unwrap(),
                maximal_json(&t, &env).len() as u64,
                "J({text})"
            );
            assert_eq!(
                cbor_max_len(&t, &env).unwrap(),
                maximal_cbor(&t, &env).len() as u64,
                "C({text})"
            );
        }
    }

    #[test]
    fn a_payload_is_sized_as_the_record_of_its_fields() {
        let env = table();
        let fields = env.records["Item"].clone();
        assert_eq!(
            payload_json_max_len(&fields, &env).unwrap(),
            json_max_len(&ty("record:Item"), &env).unwrap()
        );
        assert_eq!(payload_json_max_len(&[], &env).unwrap(), 2);
    }

    #[test]
    fn a_record_that_holds_itself_has_no_size() {
        let mut env = table();
        env.records.insert(
            "Node".into(),
            vec![("next".into(), ty("list<record:Link>[2]"))],
        );
        env.records.insert(
            "Link".into(),
            vec![("to".into(), ty("optional<record:Node>"))],
        );
        assert_eq!(
            contains_itself("Node", &env),
            Some(vec!["Node".to_string(), "Link".into(), "Node".into()])
        );
        assert_eq!(
            json_max_len(&ty("record:Node"), &env),
            Err(SizeError::ContainsItself {
                cycle: vec!["Node".into(), "Link".into(), "Node".into()]
            })
        );
        assert_eq!(contains_itself("Item", &env), None);
    }

    /// `depth(T)` (docs/adr/0087, section 2.1, item 4): a record and a list
    /// each add a level, an optional value none, and a leaf is no container.
    #[test]
    fn a_container_is_as_deep_as_the_records_and_lists_on_the_way() {
        let mut env = table();
        env.records.insert(
            "Flat".into(),
            vec![
                ("id".into(), ty("uint32")),
                ("note".into(), ty("optional<string[8]>")),
            ],
        );
        env.records.insert(
            "Batch".into(),
            vec![
                ("items".into(), ty("list<record:Flat>[3]")),
                ("tags".into(), ty("optional<list<string[8]>[2]>")),
            ],
        );
        for (text, depth) in [
            ("uint8", 0),
            ("string[8]", 0),
            ("bytes[4]", 0),
            ("optional<int64>", 0),
            ("record:Flat", 1),
            ("optional<record:Flat>", 1),
            ("list<uint8>[2]", 1),
            ("list<list<uint8>[2]>[2]", 2),
            // `Item` holds a list of texts.
            ("record:Item", 2),
            ("record:Batch", 3),
        ] {
            assert_eq!(container_depth(&ty(text), &env), Ok(depth), "depth({text})");
            // A value of no map is saved as it is carried.
            assert_eq!(saved_depth(&ty(text), &env), Ok(depth), "saved({text})");
        }
        env.records.insert(
            "Node".into(),
            vec![("next".into(), ty("optional<record:Node>"))],
        );
        assert!(matches!(
            container_depth(&ty("record:Node"), &env),
            Err(SizeError::ContainsItself { .. })
        ));
    }

    /// The longest pointer to a place a value declares (docs/adr/0087, section
    /// 2.4): each record's longest id, each list's largest index, `~` and `/`
    /// escaped, the first of two of one length.
    #[test]
    fn the_longest_pointer_is_the_longest_path_a_value_declares() {
        let mut env = table();
        env.records.insert(
            "Batch".into(),
            vec![
                ("items".into(), ty("list<record:Item>[12]")),
                ("a~b/c".into(), ty("uint8")),
            ],
        );
        env.records.insert(
            "Flat".into(),
            vec![("ab".into(), ty("uint8")), ("cd".into(), ty("bool"))],
        );
        let longest = |text: &str| longest_pointer(&ty(text), &env).unwrap();
        assert_eq!(longest("uint8"), (String::new(), 0));
        assert_eq!(longest("list<uint8>[1]"), ("/0".to_string(), 2));
        assert_eq!(longest("list<uint8>[10]"), ("/9".to_string(), 2));
        assert_eq!(longest("record:Flat"), ("/ab".to_string(), 3));
        assert_eq!(longest("record:Item"), ("/amount".to_string(), 7));
        // `/items/11/amount` (16) is longer than `/a~0b~1c` (8).
        assert_eq!(
            longest("record:Batch"),
            ("/items/11/amount".to_string(), 16)
        );
        env.records
            .insert("Odd".into(), vec![("a~b/c".into(), ty("uint8"))]);
        assert_eq!(
            longest_pointer(&ty("record:Odd"), &env).unwrap(),
            ("/a~0b~1c".to_string(), 8)
        );
    }

    #[test]
    fn an_alias_no_table_resolves_has_no_size() {
        let env = table();
        assert_eq!(
            json_max_len(&ty("record:Nope"), &env),
            Err(SizeError::Unresolved {
                alias: "Nope".into()
            })
        );
        assert_eq!(
            cbor_max_len(&ty("enum:Nope"), &env),
            Err(SizeError::Unresolved {
                alias: "Nope".into()
            })
        );
    }

    #[test]
    fn a_size_past_64_bits_is_refused_not_wrapped() {
        let env = table();
        let huge = ty("list<list<list<string[4294967295]>[4294967295]>[4294967295]>[4294967295]");
        assert_eq!(json_max_len(&huge, &env), Err(SizeError::Overflow));
        assert_eq!(cbor_max_len(&huge, &env), Err(SizeError::Overflow));
    }

    // ── "fits", held to the values each type holds ────────────────────────

    /// The documents behind the aliases: `R` and `R2` are two revisions of one
    /// schema and `Q` another schema; `E` and `E2` one enum and `F` another;
    /// `U` and `U2` one union and `V` another.
    struct Documents;

    fn document_of(alias: &str) -> &str {
        alias.trim_end_matches('2')
    }

    impl TypeIdentity for Documents {
        fn same_record(&self, from: &str, to: &str) -> bool {
            document_of(from) == document_of(to)
        }
        fn same_enum(&self, from: &str, to: &str) -> bool {
            document_of(from) == document_of(to)
        }
        fn same_union(&self, from: &str, to: &str) -> bool {
            document_of(from) == document_of(to)
        }
        fn same_member(&self, from: &str, to: &str) -> bool {
            document_of(from) == document_of(to)
        }
    }

    /// Every value of `t`, each spelled once, independent of the relation: a
    /// number or `bool` is one value standing for every value of its type, a
    /// record or an enum one value of its document, a text or a byte string one
    /// value per length, an absent optional `null` beside the values of its
    /// element (the wire spells a present one as its element), and a list every
    /// sequence of values of its element from its lower count up to its bound.
    fn values_of(t: &ValueType) -> BTreeSet<String> {
        match t {
            ValueType::Scalar(SceType::Enum(r)) => {
                [format!("enum:{}", document_of(&r.alias))].into()
            }
            ValueType::Decimal(decimal) => [decimal.to_string()].into(),
            ValueType::Scalar(s) => [s.as_attr()].into(),
            ValueType::Record { alias } => [format!("record:{}", document_of(alias))].into(),
            ValueType::Union { alias } => [format!("union:{}", document_of(alias))].into(),
            ValueType::Text { max } | ValueType::Regexp { max } => {
                (0..=max.max).map(|n| format!("s{n}")).collect()
            }
            ValueType::Bytes { max } => (0..=max.max).map(|n| format!("b{n}")).collect(),
            ValueType::Optional { elem } => {
                let mut out = values_of(elem);
                out.insert("null".into());
                out
            }
            ValueType::List { elem, max } => {
                let elems: Vec<String> = values_of(elem).into_iter().collect();
                let mut sequences: Vec<Vec<String>> = vec![Vec::new()];
                let mut out: BTreeSet<String> = BTreeSet::new();
                if max.min == 0 {
                    out.insert("[]".to_string());
                }
                for length in 1..=max.max {
                    sequences = sequences
                        .iter()
                        .flat_map(|seq| {
                            elems.iter().map(move |e| {
                                let mut longer = seq.clone();
                                longer.push(e.clone());
                                longer
                            })
                        })
                        .collect();
                    if length >= max.min {
                        out.extend(sequences.iter().map(|seq| format!("[{}]", seq.join(","))));
                    }
                }
                out
            }
            ValueType::Map {
                key, value, max, ..
            } => {
                let values: Vec<String> = values_of(value).into_iter().collect();
                keyed_values("map", &values_of(key), Some(values.as_slice()), max.max)
            }
            ValueType::Set { key, max, .. } => keyed_values("set", &values_of(key), None, max.max),
            // One value for each count of bytes, of levels and of members.
            ValueType::JsonObject(object) => (2..=object.bytes.max)
                .flat_map(|bytes| (1..=object.depth.max).map(move |depth| (bytes, depth)))
                .flat_map(|(bytes, depth)| {
                    (0..=object.members.max)
                        .map(move |members| format!("j{bytes}/{depth}/{members}"))
                })
                .collect(),
            ValueType::Inductive { .. } => {
                unreachable!(
                    "the types \"fits\" is held to here hold no member of an inductive document"
                )
            }
            ValueType::Param { .. } => unreachable!("{NO_PARAMETER_VALUE}"),
        }
    }

    /// Every map (or set, where no `values` are given) of at most `most`
    /// entries over `keys`, no key twice, its entries in the order they were
    /// put (docs/adr/0108, D2): `map{k:v,…}`, `set{k,…}`. Two orders of the
    /// same entries are two values, as the order is observable.
    fn keyed_values(
        name: &str,
        keys: &BTreeSet<String>,
        values: Option<&[String]>,
        most: u32,
    ) -> BTreeSet<String> {
        let mut out: BTreeSet<String> = [format!("{name}{{}}")].into();
        let mut entries: Vec<Vec<(&String, String)>> = vec![Vec::new()];
        for _ in 1..=most {
            let mut longer = Vec::new();
            for held in &entries {
                for key in keys {
                    if held.iter().any(|(k, _)| *k == key) {
                        continue;
                    }
                    let spelled: Vec<String> = match values {
                        Some(values) => values.iter().map(|v| format!("{key}:{v}")).collect(),
                        None => vec![key.clone()],
                    };
                    for entry in spelled {
                        let mut next = held.clone();
                        next.push((key, entry));
                        longer.push(next);
                    }
                }
            }
            out.extend(longer.iter().map(|held| {
                let spelled: Vec<&str> = held.iter().map(|(_, entry)| entry.as_str()).collect();
                format!("{name}{{{}}}", spelled.join(","))
            }));
            entries = longer;
        }
        out
    }

    /// Every type up to three constructors deep over leaves that tell each rule
    /// apart: two bounds of each text and byte string and list, two revisions of
    /// a record and an enum beside another of each, and numbers of two widths;
    /// and beside them every map and set over a key with more values than its
    /// bound (a text or a byte string, so the bound tells two of them apart)
    /// and a value of the leaves, at two bounds (docs/adr/0108, D1). A map is
    /// not nested further: its values would be too many to enumerate.
    fn fit_universe() -> Vec<String> {
        let leaves = [
            "uint8",
            "int64",
            "bool",
            "enum:E",
            "enum:E2",
            "enum:F",
            "record:R",
            "record:R2",
            "record:Q",
            "string[1]",
            "string[2]",
            "bytes[1]",
            "bytes[2]",
        ];
        let mut all: Vec<String> = leaves.iter().map(|l| l.to_string()).collect();
        let mut previous = all.clone();
        for _ in 2..=3 {
            let mut next = Vec::new();
            for inner in &previous {
                if !inner.starts_with("optional<") {
                    next.push(format!("optional<{inner}>"));
                }
                next.push(format!("list<{inner}>[1]"));
                next.push(format!("list<{inner}>[2]"));
            }
            all.extend(next.iter().cloned());
            previous = next;
        }
        let keys = ["string[1]", "string[2]", "bytes[1]"];
        let values = [
            "uint8",
            "int64",
            "enum:E",
            "enum:F",
            "record:R",
            "record:R2",
            "string[1]",
            "string[2]",
        ];
        for bound in ["[1]", "[2]"] {
            for key in keys {
                for value in values {
                    all.push(format!("map<{key}, {value}>{bound}"));
                }
                all.push(format!("set<{key}>{bound}"));
            }
        }
        all
    }

    #[test]
    fn a_type_fits_another_exactly_when_its_values_are_values_of_the_other() {
        let universe: Vec<(String, ValueType)> = fit_universe()
            .into_iter()
            .map(|text| {
                let t = ty(&text);
                (text, t)
            })
            .collect();
        let values: Vec<BTreeSet<String>> = universe.iter().map(|(_, t)| values_of(t)).collect();
        let mut reasons = BTreeSet::new();
        let (mut fitting, mut misfitting) = (0usize, 0usize);
        for (i, (from_text, from)) in universe.iter().enumerate() {
            for (j, (to_text, to)) in universe.iter().enumerate() {
                let oracle = values[i].is_subset(&values[j]);
                match fits(from, to, &Documents) {
                    Ok(()) => {
                        assert!(
                            oracle,
                            "{from_text} fits {to_text}, and a value of it is none of the other's"
                        );
                        fitting += 1;
                    }
                    Err(misfit) => {
                        assert!(!oracle, "{from_text} does not fit {to_text} ({misfit:?}), and every value of it is one of the other's");
                        reasons.insert(format!("{:?}", misfit.why));
                        misfitting += 1;
                    }
                }
            }
        }
        // The leaves, two depths of optionals and lists over them, then 3 keys
        // at 2 bounds of 8 maps and a set (docs/adr/0108, D1).
        assert_eq!(universe.len(), 13 + 39 + 104 + 2 * 3 * (8 + 1));
        assert!(fitting > universe.len(), "{fitting} pairs fit");
        assert!(misfitting > fitting, "{misfitting} pairs do not fit");
        assert_eq!(
            reasons.into_iter().collect::<Vec<_>>(),
            ["Bound", "Constructor", "Identity", "MayBeAbsent"]
        );
    }

    /// docs/adr/0149, D3: `regexp[N]` is read, printed and written as its own
    /// constructor; a value of it fits a text's place, and a text fits no
    /// regular expression's place, which only its check makes.
    #[test]
    fn a_run_time_regexp_is_a_type_of_its_own_that_fits_a_text_and_no_text_fits_it() {
        let written = WrittenType::read("regexp[8]").unwrap();
        assert_eq!(
            written,
            TypeOf::Regexp {
                max: Some(Bound::of(8))
            }
        );
        assert_eq!(written.to_string(), "regexp[8]");
        assert_eq!(written.constructor(), "regexp");
        assert_eq!(
            serde_json::to_value(&written).unwrap(),
            serde_json::json!({"regexp": 8})
        );
        assert_eq!(
            serde_json::to_value(WrittenType::read("regexp").unwrap()).unwrap(),
            serde_json::json!("regexp")
        );
        let pattern = ty("regexp[8]");
        assert_eq!(pattern, ValueType::Regexp { max: Bound::of(8) });
        assert_eq!(pattern.written().to_string(), "regexp[8]");
        assert!(fits(&pattern, &ty("string[8]"), &Documents).is_ok());
        assert!(fits(&pattern, &ty("regexp[16]"), &Documents).is_ok());
        assert_eq!(
            fits(&ty("regexp[16]"), &pattern, &Documents)
                .unwrap_err()
                .why,
            MisfitReason::Bound
        );
        assert_eq!(
            fits(&ty("string[8]"), &pattern, &Documents)
                .unwrap_err()
                .why,
            MisfitReason::Constructor
        );
        // No leaf view reads it, which checks no text: it is refused by name,
        // naming the decision that lands it. A variable and an algorithm's
        // slot hold it whole.
        for text in ["regexp[8]", "optional<regexp[8]>"] {
            let refused = ty(text).entry().unwrap_err();
            assert_eq!(
                (refused.place.as_str(), refused.constructor.as_str()),
                ("regexp[8]", "regexp"),
                "{text}"
            );
            assert_eq!(refused.landing(), Some(REGEXP_LANDING), "{text}");
            let written = WrittenType::read(text).unwrap();
            assert!(written.is_regexp(), "{text}");
            assert_eq!(written.variable_view(false, false), Ok(&written), "{text}");
            assert_eq!(written.algorithm_view(), Ok(&written), "{text}");
            assert_eq!(written.parameter_view(), Ok(&written), "{text}");
        }
        // An element of a list, a key and a value of a map are written by
        // statements that hold no regular expression to its check, so none
        // holds one, in any position.
        for text in [
            "list<regexp[8]>[2]",
            "map<uint8, regexp[8]>[2]",
            "map<regexp[8], uint8>[2]",
            "set<regexp[8]>[2]",
        ] {
            let written = WrittenType::read(text).unwrap();
            assert!(!written.is_regexp(), "{text}");
            for refused in [
                written.variable_view(true, true).unwrap_err(),
                written.algorithm_view().unwrap_err(),
                written.parameter_view().unwrap_err(),
            ] {
                assert!(
                    matches!(refused.constructor.as_str(), "regexp" | "map" | "set"),
                    "{text}: {}",
                    refused.constructor
                );
            }
        }
    }

    #[test]
    fn a_misfit_names_the_first_place_by_its_path() {
        let refused = |from: &str, to: &str| fits(&ty(from), &ty(to), &Documents).unwrap_err();
        let at = refused("list<list<string[9]>[4]>[3]", "list<list<string[8]>[4]>[3]");
        assert_eq!(
            (at.path.as_str(), at.from.as_str(), at.to.as_str(), at.why),
            ("/*/*", "string[9]", "string[8]", MisfitReason::Bound)
        );
        assert_eq!(
            at.sentence("items"),
            "'items/*/*' is a string[9], which may hold more than the string[8] expected there"
        );
        // The elements are judged before the bound of the list that holds them.
        let at = refused("list<optional<uint16>>[2]", "list<uint16>[1]");
        assert_eq!(
            (at.path.as_str(), at.why),
            ("/*", MisfitReason::MayBeAbsent)
        );
        let at = refused("list<uint8>[3]", "list<uint8>[2]");
        assert_eq!((at.path.as_str(), at.why), ("", MisfitReason::Bound));
        // An optional is passed through: its present value is its element's.
        let at = refused("optional<list<record:Q>[2]>", "optional<list<record:R>[2]>");
        assert_eq!(
            (at.path.as_str(), at.from.as_str(), at.why),
            ("/*", "record:Q", MisfitReason::Identity)
        );
        assert_eq!(
            fits(
                &ty("list<record:R2>[2]"),
                &ty("optional<list<record:R>[3]>"),
                &Documents
            ),
            Ok(())
        );
    }

    /// A list's lower count is part of the relation (docs/adr/0086, section
    /// 15.6): over lists that state one and lists that do not, a type fits
    /// another exactly when every value of it is a value of the other, and a
    /// list that may hold fewer than the place's lower count is refused as
    /// that.
    #[test]
    fn a_lower_count_fits_a_place_that_needs_no_more() {
        let mut universe: Vec<String> = Vec::new();
        for leaf in ["uint8", "bool"] {
            for bracket in ["[1]", "[2]", "[1..1]", "[1..2]", "[2..2]", "[0..2]"] {
                universe.push(format!("list<{leaf}>{bracket}"));
                universe.push(format!("optional<list<{leaf}>{bracket}>"));
            }
        }
        universe.push("list<list<uint8>[1..2]>[2]".into());
        universe.push("list<list<uint8>[2]>[2]".into());
        let mut reasons = BTreeSet::new();
        for from_text in &universe {
            for to_text in &universe {
                let (from, to) = (ty(from_text), ty(to_text));
                let oracle = values_of(&from).is_subset(&values_of(&to));
                match fits(&from, &to, &Documents) {
                    Ok(()) => assert!(oracle, "{from_text} fits {to_text}"),
                    Err(misfit) => {
                        assert!(!oracle, "{from_text} does not fit {to_text}: {misfit:?}");
                        reasons.insert(format!("{:?}", misfit.why));
                    }
                }
            }
        }
        assert!(reasons.contains("LowerCount"), "{reasons:?}");
        let refused = |from: &str, to: &str| fits(&ty(from), &ty(to), &Documents).unwrap_err();
        let at = refused("list<uint8>[3]", "list<uint8>[1..3]");
        assert_eq!((at.path.as_str(), at.why), ("", MisfitReason::LowerCount));
        assert_eq!(
            at.sentence("items"),
            "'items' is a list<uint8>[3], which may hold fewer than the list<uint8>[1..3] \
             expected there"
        );
        let at = refused("list<list<uint8>[2]>[2]", "list<list<uint8>[1..2]>[2]");
        assert_eq!((at.path.as_str(), at.why), ("/*", MisfitReason::LowerCount));
        assert_eq!(
            fits(
                &ty("list<uint8>[2..3]"),
                &ty("list<uint8>[1..4]"),
                &Documents
            ),
            Ok(())
        );
    }

    /// A list a statechart fills by appends is sent where its own lower count
    /// is the one thing the build does not prove (docs/adr/0086, section 15.6):
    /// the send is accepted with the field's lower count left to hold at run
    /// time, through an optional field too; every other misfit, a lower count
    /// inside an element among them, is refused as `fits` refuses it.
    #[test]
    fn a_send_leaves_only_the_outermost_lower_count_to_run_time() {
        let send = |from: &str, to: &str| fits_but_for_count(&ty(from), &ty(to), &Documents);
        assert_eq!(send("list<uint8>[3]", "list<uint8>[3]"), Ok(None));
        assert_eq!(send("list<uint8>[2..3]", "list<uint8>[1..3]"), Ok(None));
        assert_eq!(send("list<uint8>[3]", "list<uint8>[1..3]"), Ok(Some(1)));
        assert_eq!(send("list<uint8>[1..3]", "list<uint8>[2..3]"), Ok(Some(2)));
        assert_eq!(
            send("list<uint8>[3]", "optional<list<uint8>[2..3]>"),
            Ok(Some(2))
        );
        let refused = |from: &str, to: &str| send(from, to).unwrap_err();
        assert_eq!(
            refused("list<uint8>[4]", "list<uint8>[1..3]").why,
            MisfitReason::Bound
        );
        let deeper = refused("list<list<uint8>[2]>[2]", "list<list<uint8>[1..2]>[2]");
        assert_eq!(
            (deeper.path.as_str(), deeper.why),
            ("/*", MisfitReason::LowerCount)
        );
        assert_eq!(
            refused("optional<list<uint8>[3]>", "optional<list<uint8>[1..3]>").why,
            MisfitReason::LowerCount
        );
        assert_eq!(
            refused("list<bool>[3]", "list<uint8>[1..3]").why,
            MisfitReason::Constructor
        );
    }

    #[test]
    fn an_escaped_text_is_as_long_as_json_spells_it() {
        assert_eq!(json_escaped_len("id"), 2);
        assert_eq!(json_escaped_len("a\"b"), 4);
        assert_eq!(json_escaped_len("\n"), 2);
        assert_eq!(json_escaped_len("\u{1}"), 6);
        assert_eq!(json_escaped_len("\u{e9}"), 2);
    }

    // ── The grammar of a value (docs/adr/0087, section 1) ────────────────

    /// The environment the grammar's goldens read: a closed enum `Kind`, an
    /// open enum `Code`, a closed enum with no variant, the record `Item`
    /// (document `item`) whose enum `Mood` only its own document names, a
    /// record of another document also named `item`, and a record that holds
    /// itself.
    fn grammar_scope() -> TypeScope {
        let mut item_scope = TypeScope::default();
        item_scope.enums.insert(
            "Mood".into(),
            closed_enum(SceType::Uint8, &[("calm", 0), ("tense", 1)]),
        );
        let mut scope = TypeScope::default();
        scope.enums.insert(
            "Kind".into(),
            closed_enum(SceType::Uint8, &[("meeting", 0), ("task", 1)]),
        );
        scope
            .enums
            .insert("Code".into(), open_enum(SceType::Uint8, &[("ok", 0)]));
        scope
            .enums
            .insert("Empty".into(), closed_enum(SceType::Uint8, &[]));
        scope.records.insert(
            "Item".into(),
            ScopedRecord {
                identity: "here/item.scxml".into(),
                name: "item".into(),
                fields: vec![("mood".into(), ty("enum:Mood")), ("id".into(), ty("uint8"))],
                scope: item_scope,
                added: Default::default(),
                lineage: Default::default(),
                blobs: Default::default(),
            },
        );
        scope.records.insert(
            "Other".into(),
            ScopedRecord {
                identity: "there/item.scxml".into(),
                name: "item".into(),
                fields: vec![("x".into(), ty("bool"))],
                scope: TypeScope::default(),
                added: Default::default(),
                lineage: Default::default(),
                blobs: Default::default(),
            },
        );
        let mut loop_scope = TypeScope::default();
        let looping = ScopedRecord {
            identity: "loop.scxml".into(),
            name: "loop".into(),
            fields: vec![("next".into(), ty("optional<record:Loop>"))],
            scope: TypeScope::default(),
            added: Default::default(),
            lineage: Default::default(),
            blobs: Default::default(),
        };
        loop_scope.records.insert("Loop".into(), looping.clone());
        scope.records.insert(
            "Loop".into(),
            ScopedRecord {
                scope: loop_scope,
                ..looping
            },
        );
        scope
    }

    /// `text`, a schema's text, read back as JSON.
    fn read_json(text: &str) -> serde_json::Value {
        serde_json::from_str(text).unwrap_or_else(|e| panic!("not JSON ({e}): {text}"))
    }

    /// The text of what a schema holds under `$defs`.
    fn defs_text(defs: SchemaNode) -> String {
        let text = SchemaObject::default().with(Keyword::Defs, defs).text();
        let inner = text
            .strip_prefix("{\"$defs\":")
            .and_then(|t| t.strip_suffix('}'));
        inner.expect("one keyword").to_string()
    }

    /// `S` of `ty` in [`grammar_scope`], read back from its text, and the
    /// `$defs` it gathered.
    fn schema_of(
        ty: &ValueType,
    ) -> Result<(serde_json::Value, Option<serde_json::Value>), GrammarError> {
        let mut defs = SchemaDefs::default();
        let schema = json_schema_of(ty, &grammar_scope(), &mut defs)?;
        let gathered = defs.into_node().map(|d| read_json(&defs_text(d)));
        Ok((read_json(&schema.text()), gathered))
    }

    /// `S` of `ty` in [`grammar_scope`] as it is written.
    fn schema_text(text: &str) -> String {
        let mut defs = SchemaDefs::default();
        json_schema_of(&ty(text), &grammar_scope(), &mut defs)
            .expect("a grammar")
            .text()
    }

    /// The whole GBNF grammar whose root is `G` of `ty` in [`grammar_scope`].
    fn grammar_of(ty: &ValueType) -> Result<String, GrammarError> {
        let mut rules = GbnfRules::default();
        let root = gbnf_of(ty, &grammar_scope(), &mut rules)?;
        Ok(rules.grammar(&root))
    }

    fn json_of(text: &str) -> serde_json::Value {
        let (schema, defs) = schema_of(&ty(text)).expect("a grammar");
        assert_eq!(defs, None, "{text} holds no record");
        schema
    }

    fn gbnf_text(text: &str) -> String {
        grammar_of(&ty(text)).expect("a grammar")
    }

    /// The rule of `uint8`: 0, 1 to 99, 100 to 199, 200 to 249, 250 to 255.
    const UINT8_RULE: &str =
        r#"uint8 ::= "0" | [1-9] [0-9]{0,1} | "1" [0-9]{2} | "2" [0-4] [0-9] | "25" [0-5]"#;

    /// The characters of a text and the chain of a text of at most five bytes.
    const TEXT_TO_FIVE: &str = concat!(
        "c1 ::= [\\x20-\\x21\\x23-\\x5b\\x5d-\\x7f] | \"\\\\\" [\\\"\\\\bfnrt] | \"\\\\u000\" \
         [1-7bef] | \"\\\\u001\" [0-9a-f]\n",
        "c2 ::= [\\u0080-\\u07ff]\n",
        "c3 ::= [\\u0800-\\ud7ff\\ue000-\\uffff]\n",
        "c4 ::= [\\U00010000-\\U0010ffff]\n",
        "t0 ::= \"\"\n",
        "t1 ::= \"\" | c1 t0\n",
        "t2 ::= \"\" | c1 t1 | c2 t0\n",
        "t3 ::= \"\" | c1 t2 | c2 t1 | c3 t0\n",
        "t4 ::= \"\" | c1 t3 | c2 t2 | c3 t1 | c4 t0\n",
        "t5 ::= \"\" | c1 t4 | c2 t3 | c3 t2 | c4 t1\n",
    );
    #[test]
    fn a_number_of_at_most_32_bits_is_an_integer_between_its_ends() {
        for (text, lo, hi) in [
            ("uint8", 0i64, 255i64),
            ("uint16", 0, 65_535),
            ("uint32", 0, 4_294_967_295),
            ("int8", -128, 127),
            ("int16", -32_768, 32_767),
            ("int32", -2_147_483_648, 2_147_483_647),
        ] {
            assert_eq!(
                json_of(text),
                serde_json::json!({"type": "integer", "minimum": lo, "maximum": hi}),
                "{text}"
            );
        }
        // Its keywords in the one order every schema writes them in.
        assert_eq!(
            schema_text("int8"),
            "{\"type\":\"integer\",\"minimum\":-128,\"maximum\":127}"
        );
        assert_eq!(
            gbnf_text("uint8"),
            format!("root ::= uint8\n{UINT8_RULE}\n")
        );
        assert_eq!(
            gbnf_text("int8"),
            "root ::= int8\nint8 ::= \"-\" ( [1-9] [0-9]{0,1} | \"1\" [0-1] [0-9] | \"12\" [0-8] ) \
             | \"0\" | [1-9] [0-9]{0,1} | \"1\" [0-1] [0-9] | \"12\" [0-7]\n"
        );
        // The decomposition docs/adr/0087 section 1.1 writes out.
        assert_eq!(
            gbnf_text("uint16"),
            "root ::= uint16\nuint16 ::= \"0\" | [1-9] [0-9]{0,3} | [1-5] [0-9]{4} | \"6\" [0-4] \
             [0-9]{3} | \"65\" [0-4] [0-9]{2} | \"655\" [0-2] [0-9] | \"6553\" [0-5]\n"
        );
    }

    #[test]
    fn a_64_bit_integer_is_the_quoted_text_of_its_digits() {
        for text in ["uint64", "int64"] {
            let schema = json_of(text);
            assert_eq!(schema["type"], "string", "{text}");
            let pattern = schema["pattern"].as_str().expect("a pattern");
            assert_eq!(schema.as_object().map(|o| o.len()), Some(2), "{schema}");
            assert!(
                pattern.starts_with("^(") && pattern.ends_with(")$"),
                "{pattern}"
            );
            assert!(
                schema_text(text).starts_with("{\"type\":\"string\",\"pattern\":\"^("),
                "{text}"
            );
            let grammar = gbnf_text(text);
            assert!(
                grammar.starts_with(&format!("root ::= {text}\n{text} ::= \"\\\"\" ( ")),
                "{grammar}"
            );
            assert!(grammar.ends_with(" ) \"\\\"\"\n"), "{grammar}");
        }
        assert!(json_of("uint64")["pattern"]
            .as_str()
            .unwrap()
            .ends_with("|1844674407370955161[0-5])$"));
        assert!(json_of("int64")["pattern"]
            .as_str()
            .unwrap()
            .starts_with("^(-([1-9][0-9]{0,17}|[1-8][0-9]{18}|"));
    }

    /// The decomposition of a range spells exactly the integers in it, checked
    /// by a regular-expression engine that is not the generator, on every
    /// integer near each end and each power of ten.
    #[test]
    fn a_range_spells_exactly_the_integers_in_it() {
        for t in [
            SceType::Uint8,
            SceType::Uint16,
            SceType::Uint32,
            SceType::Uint64,
            SceType::Int8,
            SceType::Int16,
            SceType::Int32,
            SceType::Int64,
        ] {
            let (lo, hi) = integer_bounds(&t);
            let pattern = regex::Regex::new(&regex_range(lo, hi)).expect("a regular expression");
            let mut probes: Vec<i128> = vec![lo - 1, lo, lo + 1, -1, 0, 1, hi - 1, hi, hi + 1];
            let mut power: i128 = 1;
            while power <= hi.saturating_mul(10) && power < i128::MAX / 10 {
                for n in [power - 1, power, power + 1] {
                    probes.extend([n, -n]);
                }
                power *= 10;
            }
            for n in probes {
                assert_eq!(
                    pattern.is_match(&n.to_string()),
                    (lo..=hi).contains(&n),
                    "{} and {n}",
                    t.as_attr()
                );
            }
            for unwritten in ["", "-", "-0", "00", "01", "+1", " 1", "1 ", "1.0"] {
                assert!(
                    !pattern.is_match(unwritten),
                    "{} admits {unwritten:?}",
                    t.as_attr()
                );
            }
        }
        // Every value of the narrowest types, and one past each end.
        for t in [SceType::Uint8, SceType::Int8] {
            let (lo, hi) = integer_bounds(&t);
            let pattern = regex::Regex::new(&regex_range(lo, hi)).unwrap();
            for n in lo - 1000..=hi + 1000 {
                assert_eq!(pattern.is_match(&n.to_string()), (lo..=hi).contains(&n));
            }
        }
    }

    /// docs/adr/0162, D9: the two forms of a decimal's text, the pattern as the
    /// record writes it, and the types whose text has no integer digit but the
    /// zero, one digit and no point.
    #[test]
    fn a_decimals_forms_are_its_canonical_texts() {
        for (text, pattern, rule) in [
            (
                "decimal(9, 2)",
                r"^(0\.00|-?0\.(0[1-9]|[1-9][0-9])|-?[1-9][0-9]{0,6}\.[0-9]{2})$",
                r#"decimal-9-2 ::= "\"" ( "0.00" | "-"? "0." ( "0" [1-9] | [1-9] [0-9] ) | "-"? [1-9] [0-9]{0,6} "." [0-9]{2} ) "\"""#,
            ),
            (
                "decimal(2, 2)",
                r"^(0\.00|-?0\.(0[1-9]|[1-9][0-9]))$",
                r#"decimal-2-2 ::= "\"" ( "0.00" | "-"? "0." ( "0" [1-9] | [1-9] [0-9] ) ) "\"""#,
            ),
            (
                "decimal(2, 1)",
                r"^(0\.0|-?0\.([1-9])|-?[1-9]\.[0-9])$",
                r#"decimal-2-1 ::= "\"" ( "0.0" | "-"? "0." ( [1-9] ) | "-"? [1-9] "." [0-9] ) "\"""#,
            ),
            (
                "decimal(3, 0)",
                r"^(0|-?[1-9][0-9]{0,2})$",
                r#"decimal-3-0 ::= "\"" ( "0" | "-"? [1-9] [0-9]{0,2} ) "\"""#,
            ),
        ] {
            assert_eq!(
                json_of(text),
                serde_json::json!({"type": "string", "pattern": pattern}),
                "{text}"
            );
            let name = rule.split_once(' ').expect("a rule has a name").0;
            assert_eq!(
                gbnf_text(text),
                format!("root ::= {name}\n{rule}\n"),
                "{text}"
            );
        }
    }

    /// The pattern admits exactly the canonical texts of the type, checked by a
    /// regular-expression engine that is not the generator: on every coefficient
    /// of a small type and some past each end, at the powers of ten and the ends
    /// of every type, and on every text of at most five characters a number is
    /// spelled with.
    #[test]
    fn a_decimals_pattern_admits_exactly_its_canonical_texts() {
        let pattern = |decimal: DecimalType| {
            regex::Regex::new(&regex_decimal(decimal)).expect("a regular expression")
        };
        let written = |coefficient: i128, scale: u8| {
            crate::forge::expr::decimal::number_text(coefficient, u32::from(scale))
        };
        for (precision, scale) in [(1, 0), (1, 1), (3, 0), (3, 1), (3, 2), (3, 3)] {
            let decimal = DecimalType::new(precision, scale).expect("a type");
            let admits = pattern(decimal);
            let largest = i128::try_from(decimal.largest_coefficient()).expect("38 digits");
            for coefficient in -largest - 20..=largest + 20 {
                assert_eq!(
                    admits.is_match(&written(coefficient, scale)),
                    coefficient.abs() <= largest,
                    "{decimal} and {coefficient}"
                );
            }
        }
        for precision in 1..=DecimalType::MAX_PRECISION {
            for scale in 0..=precision {
                let decimal = DecimalType::new(precision, scale).expect("a type");
                let admits = pattern(decimal);
                let largest = i128::try_from(decimal.largest_coefficient()).expect("38 digits");
                let mut power = 1;
                while power <= largest {
                    for coefficient in [power - 1, power, -power] {
                        assert!(
                            admits.is_match(&written(coefficient, scale)),
                            "{decimal} and {coefficient}"
                        );
                    }
                    power *= 10;
                }
                for (coefficient, held) in [
                    (largest, true),
                    (-largest, true),
                    (largest + 1, false),
                    (-largest - 1, false),
                ] {
                    assert_eq!(
                        admits.is_match(&written(coefficient, scale)),
                        held,
                        "{decimal} and {coefficient}"
                    );
                }
            }
        }
        // Every text of at most five of these characters, against the texts the
        // type's values are written as: no other spelling is admitted.
        let decimal = DecimalType::new(3, 2).expect("a type");
        let admits = pattern(decimal);
        let canonical: std::collections::BTreeSet<String> = (-999..=999)
            .map(|coefficient| written(coefficient, 2))
            .collect();
        let mut texts = vec![String::new()];
        let mut longest = texts.clone();
        for _ in 0..5 {
            longest = longest
                .iter()
                .flat_map(|text| "-+.0159e ".chars().map(move |c| format!("{text}{c}")))
                .collect();
            texts.extend(longest.iter().cloned());
        }
        for text in texts {
            assert_eq!(
                admits.is_match(&text),
                canonical.contains(&text),
                "{text:?}"
            );
        }
    }

    #[test]
    fn a_real_a_truth_value_and_an_enum_have_their_spelling() {
        let most = f64::from(f32::MAX);
        assert_eq!(
            json_of("float32"),
            serde_json::json!({"type": "number", "minimum": -most, "maximum": most})
        );
        let single = schema_text("float32");
        assert!(
            single.starts_with("{\"type\":\"number\",\"minimum\":-")
                && single.contains(",\"maximum\":"),
            "{single}"
        );
        assert_eq!(json_of("float64"), serde_json::json!({"type": "number"}));
        let number = "number ::= \"-\"? ( \"0\" | [1-9] [0-9]* ) ( \".\" [0-9]+ )? ( [eE] [-+]? \
                      [0-9]+ )?\n";
        for text in ["float32", "float64"] {
            assert_eq!(gbnf_text(text), format!("root ::= number\n{number}"));
        }
        assert_eq!(json_of("bool"), serde_json::json!({"type": "boolean"}));
        assert_eq!(gbnf_text("bool"), "root ::= ( \"true\" | \"false\" )\n");
        assert_eq!(
            json_of("enum:Kind"),
            serde_json::json!({"enum": ["meeting", "task"]})
        );
        assert_eq!(
            gbnf_text("enum:Kind"),
            "root ::= ( \"\\\"meeting\\\"\" | \"\\\"task\\\"\" )\n"
        );
    }

    #[test]
    fn a_text_counts_its_bound_in_bytes() {
        assert_eq!(
            json_of("string[16]"),
            serde_json::json!({"type": "string", "maxLength": 16, "x-sce-max-bytes": 16})
        );
        // The annotation stands beside the keyword it qualifies.
        assert_eq!(
            schema_text("string[16]"),
            "{\"type\":\"string\",\"maxLength\":16,\"x-sce-max-bytes\":16}"
        );
        assert_eq!(
            gbnf_text("string[5]"),
            format!("root ::= \"\\\"\" t5 \"\\\"\"\n{TEXT_TO_FIVE}")
        );
        // Two texts share one chain, up to the larger bound.
        let mut rules = GbnfRules::default();
        let root = gbnf_object(
            &[("a".into(), ty("string[2]")), ("b".into(), ty("string[5]"))],
            &grammar_scope(),
            &mut rules,
        )
        .unwrap();
        assert_eq!(
            rules.grammar(&root),
            format!(
                "root ::= \"{{\\\"a\\\":\" \"\\\"\" t2 \"\\\"\" \",\\\"b\\\":\" \"\\\"\" t5 \
                 \"\\\"\" \"}}\"\n{TEXT_TO_FIVE}"
            )
        );
    }

    #[test]
    fn a_byte_string_is_a_text_of_one_byte_characters() {
        assert_eq!(
            json_of("bytes[4]"),
            serde_json::json!({"type": "string", "maxLength": 4, "pattern": "^[\\u0000-\\u00ff]*$"})
        );
        assert_eq!(
            schema_text("bytes[4]"),
            "{\"type\":\"string\",\"maxLength\":4,\"pattern\":\"^[\\\\u0000-\\\\u00ff]*$\"}"
        );
        assert_eq!(
            gbnf_text("bytes[3]"),
            "root ::= \"\\\"\" b3 \"\\\"\"\n\
             byte ::= [\\x20-\\x21\\x23-\\x5b\\x5d-\\u00ff] | \"\\\\\" [\\\"\\\\bfnrt] | \"\\\\u000\" \
             [0-7bef] | \"\\\\u001\" [0-9a-f]\n\
             b0 ::= \"\"\n\
             b1 ::= \"\" | byte b0\n\
             b2 ::= \"\" | byte b1\n\
             b3 ::= \"\" | byte b2\n"
        );
    }

    #[test]
    fn an_optional_value_is_null_or_its_element() {
        assert_eq!(
            json_of("optional<string[8]>"),
            serde_json::json!({"anyOf": [
                {"type": "string", "maxLength": 8, "x-sce-max-bytes": 8},
                {"type": "null"}
            ]})
        );
        assert_eq!(
            schema_text("optional<bool>"),
            "{\"anyOf\":[{\"type\":\"boolean\"},{\"type\":\"null\"}]}"
        );
        assert_eq!(
            gbnf_text("optional<bool>"),
            "root ::= ( \"null\" | ( \"true\" | \"false\" ) )\n"
        );
    }

    #[test]
    fn a_list_holds_at_most_its_bound() {
        assert_eq!(
            json_of("list<uint8>[3]"),
            serde_json::json!({
                "type": "array",
                "items": {"type": "integer", "minimum": 0, "maximum": 255},
                "maxItems": 3
            })
        );
        assert_eq!(
            schema_text("list<uint8>[3]"),
            "{\"type\":\"array\",\"items\":{\"type\":\"integer\",\"minimum\":0,\"maximum\":255},\
             \"maxItems\":3}"
        );
        assert_eq!(
            gbnf_text("list<uint8>[3]"),
            format!(
                "root ::= \"[\" ( uint8 uint8-tail-2 )? \"]\"\n\
                 uint8-tail-0 ::= \"\"\n\
                 uint8-tail-1 ::= \"\" | \",\" uint8 uint8-tail-0\n\
                 uint8-tail-2 ::= \"\" | \",\" uint8 uint8-tail-1\n\
                 {UINT8_RULE}\n"
            )
        );
        assert_eq!(
            gbnf_text("list<uint8>[1]"),
            format!("root ::= \"[\" ( uint8 uint8-tail-0 )? \"]\"\nuint8-tail-0 ::= \"\"\n{UINT8_RULE}\n")
        );
        // An element that is no rule alone is given one.
        assert_eq!(
            gbnf_text("list<bool>[2]"),
            "root ::= \"[\" ( item-1 item-1-tail-1 )? \"]\"\n\
             item-1 ::= ( \"true\" | \"false\" )\n\
             item-1-tail-0 ::= \"\"\n\
             item-1-tail-1 ::= \"\" | \",\" item-1 item-1-tail-0\n"
        );
        // Two lists of one element share one chain, up to the larger bound,
        // and one rule for the element.
        let mut rules = GbnfRules::default();
        let root = gbnf_object(
            &[
                ("a".into(), ty("list<bool>[2]")),
                ("b".into(), ty("list<bool>[3]")),
            ],
            &grammar_scope(),
            &mut rules,
        )
        .unwrap();
        assert_eq!(
            rules.grammar(&root),
            "root ::= \"{\\\"a\\\":\" \"[\" ( item-1 item-1-tail-1 )? \"]\" \",\\\"b\\\":\" \"[\" \
             ( item-1 item-1-tail-2 )? \"]\" \"}\"\n\
             item-1 ::= ( \"true\" | \"false\" )\n\
             item-1-tail-0 ::= \"\"\n\
             item-1-tail-1 ::= \"\" | \",\" item-1 item-1-tail-0\n\
             item-1-tail-2 ::= \"\" | \",\" item-1 item-1-tail-1\n"
        );
        // A list of at most no element, which no reader of a type builds, is
        // the empty list and names no rule of its element.
        let none = ValueType::List {
            elem: Box::new(ty("uint8")),
            max: Bound::of(0),
        };
        assert_eq!(grammar_of(&none), Ok("root ::= \"[]\"\n".to_string()));
    }

    /// A list's lower count is `minItems` in the JSON Schema and, in the GBNF
    /// grammar, the chain of the elements it must hold after its first, so no
    /// shorter list is a sentence of either (docs/adr/0086, sections 15.9 and
    /// 15.10).
    #[test]
    fn a_list_holds_at_least_its_lower_count() {
        assert_eq!(
            json_of("list<uint8>[2..3]"),
            serde_json::json!({
                "type": "array",
                "items": {"type": "integer", "minimum": 0, "maximum": 255},
                "minItems": 2,
                "maxItems": 3
            })
        );
        // `minItems` stands between `items` and `maxItems`, in the one order.
        assert_eq!(
            schema_text("list<uint8>[2..3]"),
            "{\"type\":\"array\",\"items\":{\"type\":\"integer\",\"minimum\":0,\"maximum\":255},\
             \"minItems\":2,\"maxItems\":3}"
        );
        // A lower count of zero writes none.
        assert_eq!(
            schema_text("list<uint8>[0..3]"),
            schema_text("list<uint8>[3]")
        );
        // At least two of at most four: the first, one it must hold, at most two
        // more.
        assert_eq!(
            gbnf_text("list<uint8>[2..4]"),
            format!(
                "root ::= \"[\" uint8 uint8-least-1 uint8-tail-2 \"]\"\n\
                 uint8-least-1 ::= \",\" uint8\n\
                 uint8-tail-0 ::= \"\"\n\
                 uint8-tail-1 ::= \"\" | \",\" uint8 uint8-tail-0\n\
                 uint8-tail-2 ::= \"\" | \",\" uint8 uint8-tail-1\n\
                 {UINT8_RULE}\n"
            )
        );
        // At least one: the first, then at most the rest; no chain it must hold.
        assert_eq!(
            gbnf_text("list<uint8>[1..3]"),
            format!(
                "root ::= \"[\" uint8 uint8-tail-2 \"]\"\n\
                 uint8-tail-0 ::= \"\"\n\
                 uint8-tail-1 ::= \"\" | \",\" uint8 uint8-tail-0\n\
                 uint8-tail-2 ::= \"\" | \",\" uint8 uint8-tail-1\n\
                 {UINT8_RULE}\n"
            )
        );
        // Exactly three: no chain it may hold.
        assert_eq!(
            gbnf_text("list<uint8>[3..3]"),
            format!(
                "root ::= \"[\" uint8 uint8-least-2 \"]\"\n\
                 uint8-least-1 ::= \",\" uint8\n\
                 uint8-least-2 ::= \",\" uint8 uint8-least-1\n\
                 {UINT8_RULE}\n"
            )
        );
        assert_eq!(
            gbnf_text("list<uint8>[1..1]"),
            format!("root ::= \"[\" uint8 \"]\"\n{UINT8_RULE}\n")
        );
        // A lower count of zero is the grammar it always was.
        assert_eq!(gbnf_text("list<uint8>[0..3]"), gbnf_text("list<uint8>[3]"));
        // An element that is no rule alone is given one, and the chains are
        // its rule's.
        assert_eq!(
            gbnf_text("list<bool>[2..2]"),
            "root ::= \"[\" item-1 item-1-least-1 \"]\"\n\
             item-1 ::= ( \"true\" | \"false\" )\n\
             item-1-least-1 ::= \",\" item-1\n"
        );
    }

    #[test]
    fn a_record_is_defined_once_with_every_key_and_no_other() {
        let (schema, defs) = schema_of(&ty("record:Item")).unwrap();
        assert_eq!(schema, serde_json::json!({"$ref": "#/$defs/item"}));
        // Its enum is read in the record's own document, and its keys stand in
        // the order that document declares them, `mood` before `id`, in the
        // definition and in the grammar.
        let item = "{\"type\":\"object\",\"properties\":{\"mood\":{\"enum\":[\"calm\",\"tense\"]},\
                    \"id\":{\"type\":\"integer\",\"minimum\":0,\"maximum\":255}},\
                    \"required\":[\"mood\",\"id\"],\"additionalProperties\":false}";
        assert_eq!(defs, Some(read_json(&format!("{{\"item\":{item}}}"))));
        let mut gathered = SchemaDefs::default();
        json_schema_of(&ty("record:Item"), &grammar_scope(), &mut gathered).unwrap();
        assert_eq!(
            gathered.into_node().map(defs_text),
            Some(format!("{{\"item\":{item}}}"))
        );
        assert_eq!(
            gbnf_text("record:Item"),
            format!(
                "root ::= record-1\n\
                 record-1 ::= \"{{\\\"mood\\\":\" ( \"\\\"calm\\\"\" | \"\\\"tense\\\"\" ) \
                 \",\\\"id\\\":\" uint8 \"}}\"\n\
                 {UINT8_RULE}\n"
            )
        );
        // Met twice, it is defined once; the keys of the record that holds it
        // stand in the order of its fields, `b` before `a`.
        let twice = [
            ("b".to_string(), ty("record:Item")),
            ("a".to_string(), ty("list<optional<record:Item>>[2]")),
        ];
        let mut defs = SchemaDefs::default();
        let object = json_schema_object(&twice, &grammar_scope(), &mut defs).unwrap();
        assert_eq!(
            object.text(),
            "{\"type\":\"object\",\"properties\":{\"b\":{\"$ref\":\"#/$defs/item\"},\
             \"a\":{\"type\":\"array\",\"items\":{\"anyOf\":[{\"$ref\":\"#/$defs/item\"},\
             {\"type\":\"null\"}]},\"maxItems\":2}},\"required\":[\"b\",\"a\"],\
             \"additionalProperties\":false}"
        );
        let Some(SchemaNode::Named(definitions)) = defs.into_node() else {
            panic!("the definitions of a type that holds a record");
        };
        assert_eq!(definitions.len(), 1, "one definition");
        let mut rules = GbnfRules::default();
        let root = gbnf_object(&twice, &grammar_scope(), &mut rules).unwrap();
        assert_eq!(
            rules.grammar(&root),
            format!(
                "root ::= \"{{\\\"b\\\":\" record-1 \",\\\"a\\\":\" \"[\" ( item-1 item-1-tail-1 )? \
                 \"]\" \"}}\"\n\
                 record-1 ::= \"{{\\\"mood\\\":\" ( \"\\\"calm\\\"\" | \"\\\"tense\\\"\" ) \
                 \",\\\"id\\\":\" uint8 \"}}\"\n\
                 item-1 ::= ( \"null\" | record-1 )\n\
                 item-1-tail-0 ::= \"\"\n\
                 item-1-tail-1 ::= \"\" | \",\" item-1 item-1-tail-0\n\
                 {UINT8_RULE}\n"
            )
        );
        // A record of no field is the empty object.
        let mut defs = SchemaDefs::default();
        assert_eq!(
            read_json(
                &json_schema_object(&[], &grammar_scope(), &mut defs)
                    .unwrap()
                    .text()
            ),
            serde_json::json!({
                "type": "object",
                "properties": {},
                "required": [],
                "additionalProperties": false
            })
        );
        let mut rules = GbnfRules::default();
        assert_eq!(
            gbnf_object(&[], &grammar_scope(), &mut rules),
            Ok("\"{}\"".to_string())
        );
    }

    #[test]
    fn a_type_with_no_grammar_is_refused_by_name() {
        let both = |ty: ValueType| -> (GrammarError, GrammarError) {
            (
                schema_of(&ty).expect_err("no JSON Schema"),
                grammar_of(&ty).expect_err("no GBNF grammar"),
            )
        };
        let open = GrammarError::OpenEnum {
            alias: "Code".into(),
        };
        assert_eq!(both(ty("enum:Code")), (open.clone(), open.clone()));
        assert_eq!(both(ty("list<enum:Code>[2]")), (open.clone(), open));
        for alias in ["Nope", "Empty"] {
            let unresolved = GrammarError::Unresolved {
                alias: alias.into(),
            };
            assert_eq!(
                both(ty(&format!("enum:{alias}"))),
                (unresolved.clone(), unresolved)
            );
        }
        let unresolved = GrammarError::Unresolved {
            alias: "Nope".into(),
        };
        assert_eq!(both(ty("record:Nope")), (unresolved.clone(), unresolved));
        let cycle = GrammarError::ContainsItself {
            cycle: vec!["loop.scxml".into(), "loop.scxml".into()],
        };
        assert_eq!(both(ty("record:Loop")), (cycle.clone(), cycle));
        let unbounded = GrammarError::Unbounded {
            constructor: "string".into(),
        };
        assert_eq!(
            both(ValueType::Scalar(SceType::String)),
            (unbounded.clone(), unbounded)
        );
        // Two records of different documents under one name: the schema's
        // `$defs` would name them alike, whichever is met first.
        let shared = GrammarError::SharedName {
            name: "item".into(),
        };
        for fields in [
            [
                ("a".to_string(), ty("record:Item")),
                ("b".to_string(), ty("record:Other")),
            ],
            [
                ("a".to_string(), ty("record:Other")),
                ("b".to_string(), ty("record:Item")),
            ],
        ] {
            let mut defs = SchemaDefs::default();
            assert_eq!(
                json_schema_object(&fields, &grammar_scope(), &mut defs),
                Err(shared.clone())
            );
        }
        // ... and when the one inside the other takes the name first.
        let mut wrapper_scope = TypeScope::default();
        wrapper_scope.records.insert(
            "Inner".into(),
            ScopedRecord {
                identity: "inner/item.scxml".into(),
                name: "item".into(),
                fields: vec![("x".into(), ty("bool"))],
                scope: TypeScope::default(),
                added: Default::default(),
                lineage: Default::default(),
                blobs: Default::default(),
            },
        );
        let mut outer = TypeScope::default();
        outer.records.insert(
            "Wrapper".into(),
            ScopedRecord {
                identity: "outer/item.scxml".into(),
                name: "item".into(),
                fields: vec![("inner".into(), ty("record:Inner"))],
                scope: wrapper_scope,
                added: Default::default(),
                lineage: Default::default(),
                blobs: Default::default(),
            },
        );
        let mut defs = SchemaDefs::default();
        assert_eq!(
            json_schema_of(&ty("record:Wrapper"), &outer, &mut defs),
            Err(shared)
        );
    }

    #[test]
    fn a_refusal_of_a_grammar_says_why() {
        for (refusal, sentence) in [
            (
                GrammarError::Unresolved {
                    alias: "Nope".into(),
                },
                "`Nope` names no record or enum the document imports",
            ),
            (
                GrammarError::ContainsItself {
                    cycle: vec!["Loop".into(), "Loop".into()],
                },
                "the record `Loop` holds itself (Loop -> Loop), and has no largest value",
            ),
            (
                GrammarError::Unbounded {
                    constructor: "bytes".into(),
                },
                "a `bytes` with no bound has no largest value, and no grammar",
            ),
            (
                GrammarError::OpenEnum {
                    alias: "Code".into(),
                },
                "the enum `Code` is open (`sce:strict-variants=\"false\"`): a value of it may be a \
                 number no name spells, and a grammar spells a value of an enum by its name",
            ),
            (
                GrammarError::SharedName {
                    name: "item".into(),
                },
                "two records or unions of different documents are named `item`, which the \
                 schema's `$defs` would name alike",
            ),
        ] {
            assert_eq!(refusal.to_string(), sentence);
        }
    }

    #[test]
    fn a_name_is_written_as_each_form_reads_it() {
        assert_eq!(pointer_token("a~b/c"), "a~0b~1c");
        assert_eq!(gbnf_literal(r#"{"a\b":"#), r#""{\"a\\b\":""#);
        assert_eq!(json_quoted("a\"\u{1}\u{7f}é"), "\"a\\\"\\u0001\u{7f}é\"");
        // A code point past ASCII is escaped, its hex in lowercase: GBNF past
        // U+FFFF in eight digits, JSON as a UTF-16 pair.
        assert_eq!(escaped('A', EscapeForm::Gbnf), "\\x41");
        assert_eq!(escaped('\u{0}', EscapeForm::Json), "\\u0000");
        assert_eq!(escaped('\u{e9}', EscapeForm::Gbnf), "\\u00e9");
        assert_eq!(escaped('\u{e9}', EscapeForm::Json), "\\u00e9");
        assert_eq!(escaped('\u{1f600}', EscapeForm::Gbnf), "\\U0001f600");
        assert_eq!(escaped('\u{1f600}', EscapeForm::Json), "\\ud83d\\ude00");
        assert_eq!(gbnf_literal("\"caf\u{e9}\""), "\"\\\"caf\\u00e9\\\"\"");
        assert_eq!(
            SchemaObject::default()
                .with(
                    Keyword::Enum,
                    SchemaNode::value(vec!["caf\u{e9}", "\u{1f600}"])
                )
                .text(),
            "{\"enum\":[\"caf\\u00e9\",\"\\ud83d\\ude00\"]}"
        );
        assert_eq!(latin1_pattern(), "^[\\u0000-\\u00ff]*$");
        assert!(is_rule_name("item-12"));
        assert!(!is_rule_name(""));
        assert!(!is_rule_name("( a )"));
    }

    // ── A union (docs/adr/0092) ───────────────────────────────────────────

    /// A record of `fields`, read in a scope of no import, as a case holds it.
    fn case_record(identity: &str, fields: &[(&str, &str)]) -> ScopedRecord {
        ScopedRecord {
            identity: identity.to_string(),
            name: identity.to_string(),
            fields: fields
                .iter()
                .map(|(id, written)| (id.to_string(), ty(written)))
                .collect(),
            scope: TypeScope::default(),
            added: Default::default(),
            lineage: Default::default(),
            blobs: Default::default(),
        }
    }

    /// A shape, in the manner of docs/adr/0092 section 12.1: a dot of no
    /// field, a circle and a disc that hold one record, a rect of two fields,
    /// and a label of a text and a list; its tag is written under `kind`.
    fn shape_union() -> ScopedUnion {
        let variants: &[(&str, i128)] = &[
            ("dot", 0),
            ("circle", 1),
            ("disc", 2),
            ("rect", 3),
            ("label", 4),
        ];
        let mut scope = TypeScope::default();
        scope
            .enums
            .insert("ShapeKind".into(), closed_enum(SceType::Uint8, variants));
        scope.records.insert(
            "Radius".into(),
            case_record("radius", &[("radius", "uint16")]),
        );
        scope.records.insert(
            "Rect".into(),
            case_record("rect", &[("width", "uint16"), ("height", "uint16")]),
        );
        scope.records.insert(
            "Label".into(),
            case_record(
                "label",
                &[("text", "string[4]"), ("points", "list<uint8>[3]")],
            ),
        );
        let record = |variant: &str| match variant {
            "circle" | "disc" => Some("Radius".to_string()),
            "rect" => Some("Rect".to_string()),
            "label" => Some("Label".to_string()),
            _ => None,
        };
        ScopedUnion {
            identity: "shape".into(),
            name: "shape".into(),
            tag: "kind".into(),
            tag_enum: "ShapeKind".into(),
            cases: variants
                .iter()
                .map(|(name, value)| ScopedCase {
                    variant: ScopedVariant {
                        name: name.to_string(),
                        value: *value,
                    },
                    record: record(name),
                })
                .collect(),
            scope,
        }
    }

    /// The batch item's table, and the shape under `Shape`.
    fn union_table() -> Table {
        let mut env = table();
        env.unions.insert("Shape".into(), shape_union());
        env
    }

    #[test]
    fn a_union_is_a_type_of_the_grammar_named_by_its_alias() {
        let written = WrittenType::read("list<optional<union:Shape>>[3]").unwrap();
        assert_eq!(written.to_string(), "list<optional<union:Shape>>[3]");
        assert_eq!(written.union_aliases(), ["Shape"]);
        assert!(written.record_aliases().is_empty());
        let union = WrittenType::read("union:Shape").unwrap();
        assert_eq!(union.constructor(), "union");
        assert_eq!(union.depth(), 1);
        assert_eq!(
            serde_json::to_value(&union).unwrap(),
            serde_json::json!({"union": "Shape"})
        );
        assert_eq!(
            union.clone().bounded().unwrap(),
            ValueType::Union {
                alias: "Shape".into()
            }
        );
        // A union states no bound of its own: an attribute beside it is refused
        // as beside a record, and so is a missing alias. A bracket after it is
        // the node bound of a use of a member of an inductive document
        // (docs/adr/0164, D3), refused where the document's imports are read
        // when the alias names a union document.
        assert_eq!(
            WrittenType::read("union:Shape[3]"),
            Ok(TypeOf::Inductive {
                sort: MemberSort::Union,
                alias: "Shape".into(),
                nodes: Box::new(Bound::of(3)),
                depth: None,
            })
        );
        assert!(matches!(
            union.clone().with_outer_bound(Bound::of(3)),
            Err(TypeRefusal::NothingToBound { .. })
        ));
        assert!(matches!(
            WrittenType::read("union"),
            Err(TypeRefusal::Malformed { .. })
        ));
        assert!(matches!(
            WrittenType::read("union:"),
            Err(TypeRefusal::Unknown { .. })
        ));
        // No slot holds one yet, at any depth, and none is one entry: each
        // refusal names the union by its constructor.
        assert_eq!(union.slot_view().unwrap_err().constructor, "union");
        assert_eq!(
            WrittenType::read("list<union:Shape>[2]")
                .unwrap()
                .slot_view()
                .unwrap_err()
                .place,
            "union:Shape"
        );
        assert_eq!(
            ty("optional<union:Shape>").entry().unwrap_err().constructor,
            "union"
        );
        assert!(union_unlowered("Shape").starts_with("`union:Shape`: "));
    }

    /// A statechart's variable holds `union:U` and `optional<union:U>` on a
    /// lowering that holds unions, and nothing more than a slot does on one
    /// that holds none; a list of unions is held by neither yet.
    #[test]
    fn a_variable_holds_a_union_only_where_its_lowering_holds_one() {
        let union = WrittenType::read("union:Shape").unwrap();
        let optional = WrittenType::read("optional<union:Shape>").unwrap();
        let listed = WrittenType::read("list<union:Shape>[2]").unwrap();
        assert!(union.variable_view(true, false).is_ok());
        assert!(optional.variable_view(true, false).is_ok());
        assert_eq!(
            union.variable_view(false, true).unwrap_err().constructor,
            "union"
        );
        assert_eq!(
            optional.variable_view(false, true).unwrap_err().constructor,
            "union"
        );
        assert_eq!(
            listed.variable_view(true, true).unwrap_err().place,
            "union:Shape"
        );
        assert!(WrittenType::read("uint8")
            .unwrap()
            .variable_view(false, false)
            .is_ok());
    }

    /// docs/adr/0086, section 7.3: a statechart's variable holds
    /// `list<string[N]>[M]` on a lowering that holds a list of texts, and
    /// nothing more than a slot does on one that holds none, which refuses it
    /// by its element. An algorithm's parameter holds one (docs/adr/0223, D6),
    /// its return and its local none, and no list of byte strings is held by
    /// any of them.
    #[test]
    fn a_variable_holds_a_list_of_texts_only_where_its_lowering_holds_one() {
        let texts = WrittenType::read("list<string[8]>[4]").unwrap();
        assert!(texts.is_list_of_texts());
        assert_eq!(texts.variable_view(false, true), Ok(&texts));
        assert_eq!(texts.variable_view(true, true), Ok(&texts));
        assert_eq!(
            texts.variable_view(true, false).unwrap_err().place,
            "string[8]"
        );
        assert_eq!(texts.slot_view().unwrap_err().place, "string[8]");
        assert_eq!(texts.algorithm_view().unwrap_err().place, "string[8]");
        assert_eq!(texts.parameter_view(), Ok(&texts));
        let bytes = WrittenType::read("list<bytes[8]>[4]").unwrap();
        assert!(!bytes.is_list_of_texts());
        assert_eq!(bytes.parameter_view().unwrap_err().place, "bytes[8]");
        assert_eq!(
            bytes.variable_view(true, true).unwrap_err().place,
            "bytes[8]"
        );
        for held in ["list<uint8>[4]", "string[8]", "optional<string[8]>"] {
            assert!(
                !WrittenType::read(held).unwrap().is_list_of_texts(),
                "{held}"
            );
        }
    }

    /// An algorithm's slot holds `union:U` whole (docs/adr/0092, Landing order
    /// step 5) and a list of them (docs/adr/0099, "Still open" item 2), and a
    /// union inside an optional value is still a composition no slot holds,
    /// refused by the union it stops at. A statechart's slot holds no list of
    /// unions.
    #[test]
    fn an_algorithm_slot_holds_a_union_whole_or_listed_and_no_optional_union() {
        let union = WrittenType::read("union:Shape").unwrap();
        assert!(union.algorithm_view().is_ok());
        assert_eq!(union.union_alias(), Some("Shape"));
        let optional = WrittenType::read("optional<union:Shape>").unwrap();
        assert_eq!(optional.algorithm_view().unwrap_err().place, "union:Shape");
        assert_eq!(optional.union_alias(), None);
        let listed = WrittenType::read("list<union:Shape>[2]").unwrap();
        assert!(listed.algorithm_view().is_ok());
        assert_eq!(listed.union_alias(), None);
        assert_eq!(listed.union_aliases(), vec!["Shape"]);
        assert_eq!(listed.slot_view().unwrap_err().place, "union:Shape");
        // Every type a slot holds, an algorithm's slot holds too.
        assert!(WrittenType::read("record:Item")
            .unwrap()
            .algorithm_view()
            .is_ok());
    }

    /// An algorithm's slot holds a list of the values of an enum, bounded or
    /// not; a statechart's variable holds none, and neither holds such a list
    /// inside another type.
    #[test]
    fn a_list_of_enum_values_is_held_by_an_algorithm_and_by_no_variable() {
        for text in ["list<enum:Level>", "list<enum:Level>[3]"] {
            let listed = WrittenType::read(text).unwrap();
            assert!(listed.algorithm_view().is_ok(), "{text}");
            assert_eq!(listed.list_enum_alias(), Some("Level"), "{text}");
            assert_eq!(
                WrittenType::algorithm_from_attr(text).as_ref(),
                Some(&listed),
                "{text}"
            );
            assert_eq!(listed.slot_view().unwrap_err().place, "enum:Level");
            for unions in [false, true] {
                for texts in [false, true] {
                    assert_eq!(
                        listed.variable_view(unions, texts).unwrap_err().place,
                        "enum:Level"
                    );
                }
            }
        }
        for text in [
            "optional<list<enum:Level>[3]>",
            "list<list<enum:Level>[3]>[3]",
            "map<uint8, list<enum:Level>[3]>[3]",
        ] {
            let nested = WrittenType::read(text).unwrap();
            assert!(nested.algorithm_view().is_err(), "{text}");
            assert_eq!(nested.list_enum_alias(), None, "{text}");
        }
        // The element every slot's list holds is not widened by it.
        let WrittenType::Scalar(level) = WrittenType::read("enum:Level").unwrap() else {
            panic!("an enum is a scalar");
        };
        assert!(!WrittenType::list_elem_admitted(&level));
    }

    #[test]
    fn a_union_is_as_large_as_its_largest_case_counted_with_its_own_variant() {
        let env = union_table();
        let shape = ty("union:Shape");
        // `{"kind":"label","text":"…","points":[255,255,255]}`, each byte of
        // the text at its worst escape.
        assert_eq!(json_max_len(&shape, &env), Ok(73));
        assert_eq!(cbor_max_len(&shape, &env), Ok(31));
        // Each case by its own variant's name and number (docs/adr/0092,
        // section 5.1): the disc is two bytes shorter than the circle on
        // JSON, and as long on CBOR.
        let union = &env.unions["Shape"];
        let per_case = |measure: Measure| -> Vec<u64> {
            union
                .cases
                .iter()
                .map(|case| {
                    bytes_at_build(&case_size(union, case, measure, &mut Vec::new()).unwrap())
                        .unwrap()
                })
                .collect()
        };
        assert_eq!(per_case(Measure::Json), [14, 32, 30, 44, 73]);
        assert_eq!(
            per_case(Measure::Cbor(UnionForm::TagBeside)),
            [7, 17, 17, 26, 31]
        );
        // As a CBOR codec writes a union (docs/adr/0101, section 4.1): one
        // entry keyed by the variant's name, so a longer name is a longer case,
        // and neither the tag's key nor its number is written. The dot is
        // `a1 63 64 6f 74 a0`.
        assert_eq!(
            per_case(Measure::Cbor(UnionForm::OneEntry)),
            [6, 19, 17, 26, 32]
        );
        assert_eq!(codec_cbor_max_len(&shape, &env), Ok(32));
        assert_eq!(
            codec_cbor_max_len(&ty("list<optional<union:Shape>>[2]"), &env),
            Ok(1 + 2 * 32)
        );
        // Tight: a maximal value is exactly as long, alone and inside a
        // composition.
        for text in [
            "union:Shape",
            "optional<union:Shape>",
            "list<union:Shape>[2]",
        ] {
            let t = ty(text);
            assert_eq!(
                json_max_len(&t, &env).unwrap(),
                maximal_json(&t, &env).len() as u64,
                "J({text})"
            );
            assert_eq!(
                cbor_max_len(&t, &env).unwrap(),
                maximal_cbor(&t, &env).len() as u64,
                "C({text})"
            );
        }
        assert_eq!(
            json_max_len(&ty("union:Nope"), &env),
            Err(SizeError::Unresolved {
                alias: "Nope".into()
            })
        );
    }

    /// The worked figures of docs/adr/0101 section 4.2 and the lengths of its
    /// vectors (section 2.8): `C` of a codec's value is the length of its
    /// largest encoding.
    #[test]
    fn a_codec_s_union_and_record_are_as_large_as_their_largest_encodings() {
        let mut env = table();
        env.records.insert(
            "Customer".into(),
            vec![
                ("full_name".into(), ty("string[24]")),
                ("vip".into(), ty("bool")),
            ],
        );
        let variants: &[(&str, i128)] = &[("card", 0), ("cash", 1), ("voucher", 2)];
        let mut cases = TypeScope::default();
        cases
            .enums
            .insert("Method".into(), closed_enum(SceType::Uint8, variants));
        cases.records.insert(
            "Card".into(),
            case_record("card", &[("last4", "string[4]"), ("amount", "uint32")]),
        );
        cases.records.insert(
            "Voucher".into(),
            case_record("voucher", &[("voucher_code", "bytes[4]")]),
        );
        env.unions.insert(
            "Payment".into(),
            ScopedUnion {
                identity: "payment".into(),
                name: "payment".into(),
                tag: "method".into(),
                tag_enum: "Method".into(),
                cases: variants
                    .iter()
                    .map(|(name, value)| ScopedCase {
                        variant: ScopedVariant {
                            name: name.to_string(),
                            value: *value,
                        },
                        record: match *name {
                            "card" => Some("Card".to_string()),
                            "voucher" => Some("Voucher".to_string()),
                            _ => None,
                        },
                    })
                    .collect(),
                scope: cases,
            },
        );
        let payment = ty("union:Payment");
        // `max(30, 7, 28)`, its `card` case; `cash` is `a1 64 63 61 73 68 a0`.
        assert_eq!(codec_cbor_max_len(&payment, &env), Ok(30));
        // The signed form still writes the tag's key and number beside the
        // fields: `card` is h(3) + 7 + 1 + 11 + 12.
        assert_eq!(cbor_max_len(&payment, &env), Ok(32));
        // `{full_name: "Ann", vip: true}` is twenty bytes; at its bound of 24
        // bytes the text takes 26 where "Ann" takes 4.
        assert_eq!(codec_cbor_max_len(&ty("record:Customer"), &env), Ok(42));
        // Every other row is the signed form's (docs/adr/0101, section 4.1).
        for text in [
            "record:Item",
            "list<optional<uint16>>[3]",
            "enum:Reading",
            "enum:Code",
        ] {
            assert_eq!(
                codec_cbor_max_len(&ty(text), &env),
                cbor_max_len(&ty(text), &env),
                "{text}"
            );
        }
    }

    #[test]
    fn a_union_is_one_level_and_its_longest_pointer_is_its_tag_or_a_field_of_a_case() {
        let env = union_table();
        // The label's list is a container inside the union's own level.
        assert_eq!(container_depth(&ty("union:Shape"), &env), Ok(2));
        assert_eq!(container_depth(&ty("list<union:Shape>[2]"), &env), Ok(3));
        assert_eq!(
            longest_pointer(&ty("union:Shape"), &env),
            Ok(("/points/2".to_string(), 9))
        );
        assert_eq!(
            longest_pointer(&ty("list<union:Shape>[2]"), &env),
            Ok(("/1/points/2".to_string(), 11))
        );
        // A tag longer than every field of every case is the longest place a
        // value declares, since a refusal of the tag points at it.
        let mut env = union_table();
        let mut flat = shape_union();
        flat.tag = "shape_category".into();
        flat.cases
            .retain(|case| case.record.as_deref() != Some("Label"));
        env.unions.insert("Flat".into(), flat);
        assert_eq!(
            longest_pointer(&ty("union:Flat"), &env),
            Ok(("/shape_category".to_string(), 15))
        );
        assert_eq!(container_depth(&ty("union:Flat"), &env), Ok(1));
    }

    #[test]
    fn a_union_that_holds_itself_through_a_case_has_no_size() {
        // `N` holds `union:U`, whose one case holds `N` again: each read in its
        // own document's scope, they are the same two documents.
        let mut inner = TypeScope::default();
        inner
            .enums
            .insert("K".into(), closed_enum(SceType::Uint8, &[("a", 0)]));
        inner
            .records
            .insert("N".into(), case_record("n", &[("id", "uint8")]));
        let looping = ScopedUnion {
            identity: "u".into(),
            name: "u".into(),
            tag: "k".into(),
            tag_enum: "K".into(),
            cases: vec![ScopedCase {
                variant: ScopedVariant {
                    name: "a".into(),
                    value: 0,
                },
                record: Some("N".into()),
            }],
            scope: inner,
        };
        let mut node_scope = TypeScope::default();
        node_scope.unions.insert("U".into(), looping);
        let mut env = TypeScope::default();
        env.records.insert(
            "N".into(),
            ScopedRecord {
                identity: "n".into(),
                name: "n".into(),
                fields: vec![("next".into(), ty("optional<union:U>"))],
                scope: node_scope,
                added: Default::default(),
                lineage: Default::default(),
                blobs: Default::default(),
            },
        );
        assert_eq!(
            contains_itself("N", &env),
            Some(vec!["N".to_string(), "N".into()])
        );
        assert_eq!(
            json_max_len(&ty("record:N"), &env),
            Err(SizeError::ContainsItself {
                cycle: vec!["n".into(), "u".into(), "n".into()]
            })
        );
    }

    #[test]
    fn a_union_fits_only_a_union_of_its_own_document() {
        assert_eq!(fits(&ty("union:U"), &ty("union:U2"), &Documents), Ok(()));
        assert_eq!(
            fits(&ty("union:U"), &ty("optional<union:U>"), &Documents),
            Ok(())
        );
        assert_eq!(
            fits(
                &ty("list<union:U2>[2]"),
                &ty("list<union:U>[3]"),
                &Documents
            ),
            Ok(())
        );
        let refused = |from: &str, to: &str| fits(&ty(from), &ty(to), &Documents).unwrap_err();
        assert_eq!(refused("union:U", "union:V").why, MisfitReason::Identity);
        assert_eq!(
            refused("union:U", "record:U").why,
            MisfitReason::Constructor
        );
        assert_eq!(
            refused("record:R", "union:U").why,
            MisfitReason::Constructor
        );
        assert_eq!(
            refused("optional<union:U>", "union:U").why,
            MisfitReason::MayBeAbsent
        );
        // Held to the values each type holds, as every other constructor is.
        let universe: Vec<ValueType> = [
            "union:U",
            "union:U2",
            "union:V",
            "record:U",
            "uint8",
            "optional<union:U>",
            "optional<union:V>",
            "list<union:U>[1]",
            "list<union:U2>[2]",
        ]
        .into_iter()
        .map(ty)
        .collect();
        for from in &universe {
            for to in &universe {
                let oracle = values_of(from).is_subset(&values_of(to));
                assert_eq!(
                    fits(from, to, &Documents).is_ok(),
                    oracle,
                    "{from} into {to}"
                );
            }
        }
    }

    /// The definition of the shape in `$defs`, as it is written: one object
    /// per case in the tag enum's order, the tag first and a string `const`,
    /// the case's fields inline after it (docs/adr/0092, section 3.1).
    const SHAPE_CASES: &str = concat!(
        r#"{"oneOf":["#,
        r#"{"type":"object","properties":{"kind":{"const":"dot"}},"#,
        r#""required":["kind"],"additionalProperties":false},"#,
        r#"{"type":"object","properties":{"kind":{"const":"circle"},"#,
        r#""radius":{"type":"integer","minimum":0,"maximum":65535}},"#,
        r#""required":["kind","radius"],"additionalProperties":false},"#,
        r#"{"type":"object","properties":{"kind":{"const":"disc"},"#,
        r#""radius":{"type":"integer","minimum":0,"maximum":65535}},"#,
        r#""required":["kind","radius"],"additionalProperties":false},"#,
        r#"{"type":"object","properties":{"kind":{"const":"rect"},"#,
        r#""width":{"type":"integer","minimum":0,"maximum":65535},"#,
        r#""height":{"type":"integer","minimum":0,"maximum":65535}},"#,
        r#""required":["kind","width","height"],"additionalProperties":false},"#,
        r#"{"type":"object","properties":{"kind":{"const":"label"},"#,
        r#""text":{"type":"string","maxLength":4,"x-sce-max-bytes":4},"#,
        r#""points":{"type":"array","items":{"type":"integer","minimum":0,"maximum":255},"#,
        r#""maxItems":3}},"#,
        r#""required":["kind","text","points"],"additionalProperties":false}"#,
        r#"]}"#,
    );

    /// The alternation of the shape's cases, as its rule and a union
    /// document's `root` hold it: each alternative begins with its tag.
    const SHAPE_ALTERNATIVES: &str = concat!(
        r#""{\"kind\":\"dot\"}""#,
        r#" | "{\"kind\":\"circle\",\"radius\":" uint16 "}""#,
        r#" | "{\"kind\":\"disc\",\"radius\":" uint16 "}""#,
        r#" | "{\"kind\":\"rect\",\"width\":" uint16 ",\"height\":" uint16 "}""#,
        r#" | "{\"kind\":\"label\",\"text\":" "\"" t4 "\"" ",\"points\":" "[" ( uint8 uint8-tail-2 )? "]" "}""#,
    );

    /// The rule of `uint16`.
    const UINT16_RULE: &str = concat!(
        r#"uint16 ::= "0" | [1-9] [0-9]{0,3} | [1-5] [0-9]{4} | "6" [0-4] [0-9]{3} | "#,
        r#""65" [0-4] [0-9]{2} | "655" [0-2] [0-9] | "6553" [0-5]"#,
    );

    #[test]
    fn a_union_is_defined_once_as_the_one_of_of_its_cases() {
        let env = union_table();
        let mut defs = SchemaDefs::default();
        let schema = json_schema_of(&ty("union:Shape"), &env, &mut defs).unwrap();
        assert_eq!(schema.text(), r##"{"$ref":"#/$defs/shape"}"##);
        assert_eq!(
            defs.into_node().map(defs_text),
            Some(format!("{{\"shape\":{SHAPE_CASES}}}"))
        );
        // Met twice, inside a list and an optional, it is defined once.
        let mut defs = SchemaDefs::default();
        let fields = [
            ("one".to_string(), ty("union:Shape")),
            ("many".to_string(), ty("list<optional<union:Shape>>[2]")),
        ];
        let object = json_schema_object(&fields, &env, &mut defs).unwrap();
        assert_eq!(
            object.text(),
            concat!(
                r##"{"type":"object","properties":{"one":{"$ref":"#/$defs/shape"},"##,
                r##""many":{"type":"array","items":{"anyOf":[{"$ref":"#/$defs/shape"},"##,
                r##"{"type":"null"}]},"maxItems":2}},"required":["one","many"],"##,
                r##""additionalProperties":false}"##,
            )
        );
        assert_eq!(
            defs.into_node().map(defs_text),
            Some(format!("{{\"shape\":{SHAPE_CASES}}}"))
        );
        // The whole of a union document's schema is the same `oneOf`, with no
        // definition of its own.
        let mut defs = SchemaDefs::default();
        assert_eq!(
            json_schema_union(&shape_union(), &mut defs).map(|s| s.text()),
            Ok(SHAPE_CASES.to_string())
        );
        assert_eq!(defs.into_node(), None);
    }

    /// docs/adr/0092, section 3.1, item 2: llguidance accepts a `oneOf` only
    /// where it proves the cases disjoint, which two objects are when a key
    /// both require holds different string `const` literals; a `$ref` is
    /// never proven so. Each case therefore requires the tag, holds it as a
    /// string `const` of its own, and writes its fields inline.
    #[test]
    fn every_case_requires_its_tag_and_holds_it_as_a_string_const() {
        let union = shape_union();
        let mut defs = SchemaDefs::default();
        let schema = read_json(&json_schema_union(&union, &mut defs).unwrap().text());
        let cases = schema["oneOf"].as_array().expect("a oneOf of the cases");
        assert_eq!(cases.len(), union.cases.len());
        let mut literals = BTreeSet::new();
        for (case, object) in union.cases.iter().zip(cases) {
            let name = &case.variant.name;
            let required = object["required"].as_array().expect("required keys");
            assert_eq!(required.first(), Some(&serde_json::json!("kind")), "{name}");
            let properties = object["properties"].as_object().expect("properties");
            assert_eq!(
                properties.get("kind"),
                Some(&serde_json::json!({ "const": name })),
                "{name}"
            );
            assert!(
                properties["kind"]["const"].is_string(),
                "{name}: the tag is a string literal"
            );
            assert!(literals.insert(name.clone()), "{name}: one literal a case");
            assert_eq!(object["additionalProperties"], false, "{name}");
            assert_eq!(object.get("$ref"), None, "{name}: written inline");
            for (key, value) in properties {
                assert!(
                    required.contains(&serde_json::json!(key)),
                    "{name}: `{key}` is required"
                );
                assert_eq!(value.get("$ref"), None, "{name}: `{key}` is no record");
            }
        }
    }

    #[test]
    fn a_union_is_one_rule_of_one_alternative_per_case_its_tag_first() {
        let env = union_table();
        let text_to_four = &TEXT_TO_FIVE[..TEXT_TO_FIVE.find("t5 ::=").unwrap()];
        let tail = concat!(
            "uint8-tail-0 ::= \"\"\n",
            "uint8-tail-1 ::= \"\" | \",\" uint8 uint8-tail-0\n",
            "uint8-tail-2 ::= \"\" | \",\" uint8 uint8-tail-1\n",
        );
        let mut rules = GbnfRules::default();
        let root = gbnf_of(&ty("union:Shape"), &env, &mut rules).unwrap();
        assert_eq!(
            rules.grammar(&root),
            format!(
                "root ::= union-1\nunion-1 ::= {SHAPE_ALTERNATIVES}\n{tail}{UINT16_RULE}\n\
                 {UINT8_RULE}\n{text_to_four}"
            )
        );
        // Met twice, it has one rule.
        let mut rules = GbnfRules::default();
        let root = gbnf_of(&ty("list<union:Shape>[2]"), &env, &mut rules).unwrap();
        let grammar = rules.grammar(&root);
        assert!(
            grammar.starts_with(&format!(
                "root ::= \"[\" ( union-1 union-1-tail-1 )? \"]\"\n\
                 union-1 ::= {SHAPE_ALTERNATIVES}\n"
            )),
            "{grammar}"
        );
        assert_eq!(grammar.matches("union-1 ::=").count(), 1, "{grammar}");
        // The whole of a union document's grammar is the same alternation, at
        // its root.
        let mut rules = GbnfRules::default();
        let root = gbnf_union(&shape_union(), &mut rules).unwrap();
        assert_eq!(root, SHAPE_ALTERNATIVES);
        assert!(rules
            .grammar(&root)
            .starts_with(&format!("root ::= {SHAPE_ALTERNATIVES}\n{tail}")));
    }

    #[test]
    fn a_union_with_no_grammar_is_refused_by_name() {
        let both = |ty: &ValueType, env: &dyn TypeEnv| -> (GrammarError, GrammarError) {
            (
                json_schema_of(ty, env, &mut SchemaDefs::default()).expect_err("no JSON Schema"),
                gbnf_of(ty, env, &mut GbnfRules::default()).expect_err("no GBNF grammar"),
            )
        };
        let mut env = union_table();
        // A union of no case was not read from its document.
        let hollow = ScopedUnion {
            cases: Vec::new(),
            ..shape_union()
        };
        env.unions.insert("Hollow".into(), hollow.clone());
        for alias in ["Nope", "Hollow"] {
            let unresolved = GrammarError::Unresolved {
                alias: alias.into(),
            };
            assert_eq!(
                both(&ty(&format!("optional<union:{alias}>")), &env),
                (unresolved.clone(), unresolved)
            );
        }
        let unresolved = GrammarError::Unresolved {
            alias: "shape".into(),
        };
        assert_eq!(
            json_schema_union(&hollow, &mut SchemaDefs::default()),
            Err(unresolved.clone())
        );
        assert_eq!(
            gbnf_union(&hollow, &mut GbnfRules::default()),
            Err(unresolved)
        );
        // A tag of an open enum: a number no variant names would be a value
        // of no case, and a grammar spells the tag by its variant's name.
        let mut open = shape_union();
        open.scope.enums.insert(
            "ShapeKind".into(),
            open_enum(
                SceType::Uint8,
                &[
                    ("dot", 0),
                    ("circle", 1),
                    ("disc", 2),
                    ("rect", 3),
                    ("label", 4),
                ],
            ),
        );
        env.unions.insert("Open".into(), open.clone());
        let refusal = GrammarError::OpenEnum {
            alias: "ShapeKind".into(),
        };
        assert_eq!(
            both(&ty("list<union:Open>[2]"), &env),
            (refusal.clone(), refusal.clone())
        );
        assert_eq!(
            json_schema_union(&open, &mut SchemaDefs::default()),
            Err(refusal.clone())
        );
        assert_eq!(gbnf_union(&open, &mut GbnfRules::default()), Err(refusal));
        // A case's record that holds the union again: `N` holds `union:U`,
        // whose one case holds `N`.
        let mut inner = TypeScope::default();
        inner
            .enums
            .insert("K".into(), closed_enum(SceType::Uint8, &[("a", 0)]));
        inner
            .records
            .insert("N".into(), case_record("n", &[("id", "uint8")]));
        let looping = ScopedUnion {
            identity: "u".into(),
            name: "u".into(),
            tag: "k".into(),
            tag_enum: "K".into(),
            cases: vec![ScopedCase {
                variant: ScopedVariant {
                    name: "a".into(),
                    value: 0,
                },
                record: Some("N".into()),
            }],
            scope: inner,
        };
        let mut node_scope = TypeScope::default();
        node_scope.unions.insert("U".into(), looping);
        let mut cyclic = TypeScope::default();
        cyclic.records.insert(
            "N".into(),
            ScopedRecord {
                identity: "n".into(),
                name: "n".into(),
                fields: vec![("next".into(), ty("optional<union:U>"))],
                scope: node_scope,
                added: Default::default(),
                lineage: Default::default(),
                blobs: Default::default(),
            },
        );
        let cycle = GrammarError::ContainsItself {
            cycle: vec!["n".into(), "u".into(), "n".into()],
        };
        assert_eq!(both(&ty("record:N"), &cyclic), (cycle.clone(), cycle));
        // A union and a record of another document under one name: the
        // schema's `$defs` would name them alike, whichever is met first.
        let mut shared = TypeScope::default();
        shared.unions.insert("Shape".into(), shape_union());
        shared.records.insert(
            "Other".into(),
            ScopedRecord {
                identity: "elsewhere/shape.scxml".into(),
                name: "shape".into(),
                fields: vec![("x".into(), ty("bool"))],
                scope: TypeScope::default(),
                added: Default::default(),
                lineage: Default::default(),
                blobs: Default::default(),
            },
        );
        for fields in [
            [
                ("a".to_string(), ty("union:Shape")),
                ("b".to_string(), ty("record:Other")),
            ],
            [
                ("a".to_string(), ty("record:Other")),
                ("b".to_string(), ty("union:Shape")),
            ],
        ] {
            assert_eq!(
                json_schema_object(&fields, &shared, &mut SchemaDefs::default()),
                Err(GrammarError::SharedName {
                    name: "shape".into()
                })
            );
        }
    }

    // ── A map and a set (docs/adr/0108) ───────────────────────────────────

    /// A map and a set read and print as the grammar spells them, their bound
    /// in their bracket, a named bound moved by a build, every bound inside
    /// them required, and their bracket stating the most entries alone
    /// (docs/adr/0108, D1).
    #[test]
    fn a_map_and_a_set_are_read_and_printed_with_their_bound() {
        let written = WrittenType::read("map<uint32, list<string[8]>[4]>[faces=16]").unwrap();
        assert_eq!(
            written.to_string(),
            "map<uint32, list<string[8]>[4]>[faces=16]"
        );
        assert_eq!(written.depth(), 3);
        assert_eq!(
            WrittenType::read(" map < uint32 ,bool > [ 4 ] ")
                .unwrap()
                .to_string(),
            "map<uint32, bool>[4]"
        );
        let resolved = written.resolve_limits(&mut |name, n| if name == "faces" { 2 } else { n });
        let ValueType::Map {
            key, value, max, ..
        } = resolved.bounded().unwrap()
        else {
            panic!("a map");
        };
        assert_eq!(*key, ValueType::Scalar(SceType::Uint32));
        assert_eq!(value.to_string(), "list<string[8]>[4]");
        assert_eq!(max, Bound::named("faces", 2));
        let set = WrittenType::read("set<record:Zid>[8]").unwrap();
        assert_eq!(set.to_string(), "set<record:Zid>[8]");
        assert_eq!(set.record_aliases(), ["Zid"]);
        assert_eq!(
            set.map_key().map(ToString::to_string).as_deref(),
            Some("record:Zid")
        );
        assert_eq!(set.keyed(), Some(&set));
        // Every bound inside is required, the outermost first.
        assert_eq!(
            WrittenType::read("map<uint8, bytes>[2]").unwrap().bounded(),
            Err(TypeRefusal::Unbounded {
                place: "bytes".into()
            })
        );
        assert_eq!(
            WrittenType::read("set<string[4]>").unwrap().bounded(),
            Err(TypeRefusal::Unbounded {
                place: "set<string[4]>".into()
            })
        );
        // The bracket counts the most entries alone.
        for text in [
            "map<uint8, bool>[1..4]",
            "set<uint8>[0..4]",
            "list<set<uint8>[2..3]>[2]",
        ] {
            assert!(
                matches!(
                    WrittenType::read(text),
                    Err(TypeRefusal::CountMisplaced {
                        why: CountPlace::Keyed,
                        ..
                    })
                ),
                "{text}: {:?}",
                WrittenType::read(text)
            );
        }
        // A map takes a key and a value, a set a key alone.
        let malformed =
            |text: &str| matches!(WrittenType::read(text), Err(TypeRefusal::Malformed { .. }));
        assert!(malformed("map<uint8>[2]"));
        assert!(malformed("map uint8"));
        assert!(malformed("set<uint8, bool>[2]"));
        assert!(malformed("map<uint8, bool"));
        assert_eq!(
            WrittenType::read("map<uint8, bol>[2]"),
            Err(TypeRefusal::Unknown {
                written: "bol".into()
            })
        );
        // A legacy attribute bounds the outermost map or set, as a list's does.
        assert_eq!(
            WrittenType::read("optional<set<uint8>>")
                .unwrap()
                .with_outer_bound(Bound::of(3))
                .unwrap()
                .to_string(),
            "optional<set<uint8>[3]>"
        );
        // It crosses the AST keyed by its constructor, its value and its bound
        // beside it, the bound left out where it is not written.
        let json = |t: &str| serde_json::to_value(WrittenType::read(t).unwrap()).unwrap();
        assert_eq!(
            json("map<uint32, list<uint8>[2]>[4]"),
            serde_json::json!({"map": "uint32", "value": {"list": "uint8", "max": 2}, "max": 4})
        );
        assert_eq!(
            json("set<string[8]>[n=4]"),
            serde_json::json!({"set": {"string": 8}, "max": 4})
        );
        assert_eq!(
            json("map<uint8, bool>"),
            serde_json::json!({"map": "uint8", "value": "bool"})
        );
        assert_eq!(json("set<uint8>"), serde_json::json!({"set": "uint8"}));
    }

    /// A map's or a set's type may name the order its keys are walked in,
    /// after its value or its key: the order is part of the type, printed,
    /// kept through the bound and the AST, and a misfit between two types
    /// that name different orders (docs/adr/0207, D1).
    #[test]
    fn a_map_names_the_order_its_keys_are_walked_in() {
        let map = WrittenType::read("map<uint32, bool, order:Before>[4]").unwrap();
        assert_eq!(map.to_string(), "map<uint32, bool, order:Before>[4]");
        assert_eq!(map.map_order(), Some(&MapOrder::By("Before".into())));
        assert_eq!(
            map.map_order().and_then(MapOrder::comparison),
            Some("Before")
        );
        let set = WrittenType::read("set<uint16, order:B>[n=8]").unwrap();
        assert_eq!(set.to_string(), "set<uint16, order:B>[n=8]");
        assert_eq!(
            set.clone().bounded().unwrap().to_string(),
            "set<uint16, order:B>[n=8]"
        );
        // The put order is the default, and is not printed.
        let put = WrittenType::read("set<uint16>[8]").unwrap();
        assert_eq!(put.map_order(), Some(&MapOrder::Put));
        assert_eq!(put.ordered_map(), None);
        assert!(put.ordered_maps().is_empty());
        // Every ordered map at any depth, the outermost first, with its key.
        let nested = WrittenType::read("map<uint8, set<uint16, order:B>[2], order:A>[4]").unwrap();
        let found: Vec<(&str, String)> = nested
            .ordered_maps()
            .iter()
            .map(|ordered| (ordered.comparison, ordered.key.to_string()))
            .collect();
        assert_eq!(
            found,
            [("A", "uint8".to_string()), ("B", "uint16".to_string())]
        );
        assert_eq!(nested.ordered_map(), Some(&nested));
        let inner = WrittenType::read("list<set<uint16, order:B>[2]>[3]").unwrap();
        assert_eq!(
            inner.ordered_map().map(ToString::to_string).as_deref(),
            Some("set<uint16, order:B>[2]")
        );
        // The order crosses the AST beside the bound.
        assert_eq!(
            serde_json::to_value(&set).unwrap(),
            serde_json::json!({"set": "uint16", "max": 8, "order": "B"})
        );
        // An order is `order:` and an alias, and nothing else after the value.
        for text in [
            "map<uint8, bool, order X>[2]",
            "map<uint8, bool, order:>[2]",
            "set<uint8, ordr:A>[2]",
            "set<uint8, order:9x>[2]",
            "map<uint8, bool, order:A, order:B>[2]",
        ] {
            assert!(
                matches!(WrittenType::read(text), Err(TypeRefusal::Malformed { .. })),
                "{text}: {:?}",
                WrittenType::read(text)
            );
        }
        // Two orders are two types: a map is taken whole only into a place of
        // its own order.
        let refused = |from: &str, to: &str| fits(&ty(from), &ty(to), &Documents).unwrap_err();
        let at = refused("set<uint8, order:A>[2]", "set<uint8>[2]");
        assert_eq!((at.path.as_str(), at.why), ("", MisfitReason::Order));
        let at = refused("map<uint8, bool>[2]", "map<uint8, bool, order:A>[2]");
        assert_eq!((at.path.as_str(), at.why), ("", MisfitReason::Order));
        let at = refused("set<uint8, order:A>[2]", "set<uint8, order:B>[2]");
        assert_eq!(at.why, MisfitReason::Order);
        assert!(fits(
            &ty("set<uint8, order:A>[2]"),
            &ty("set<uint8, order:A>[4]"),
            &Documents
        )
        .is_ok());
    }

    /// A key is a type whose equality is exact and whose every value is
    /// bounded (docs/adr/0108, D1): refused by its constructor where the type
    /// is read, and through the fields of a record where the record is read.
    #[test]
    fn a_map_key_is_a_type_with_exact_equality() {
        for key in [
            "uint8",
            "uint64",
            "int8",
            "int64",
            "bool",
            "enum:Level",
            "string[8]",
            "bytes[16]",
            "record:Zid",
        ] {
            for text in [format!("map<{key}, float64>[4]"), format!("set<{key}>[4]")] {
                assert!(
                    WrittenType::read(&text).is_ok(),
                    "{text}: {:?}",
                    WrittenType::read(&text)
                );
            }
        }
        for (key, why) in [
            ("float32", NotAKeyWhy::Float),
            ("float64", NotAKeyWhy::Float),
            ("optional<uint8>", NotAKeyWhy::MayBeAbsent),
            ("union:Shape", NotAKeyWhy::Union),
            ("list<uint8>[2]", NotAKeyWhy::Collection),
            ("map<uint8, uint8>[2]", NotAKeyWhy::Collection),
            ("set<uint8>[2]", NotAKeyWhy::Collection),
        ] {
            let text = format!("set<{key}>[4]");
            assert_eq!(
                WrittenType::read(&text),
                Err(TypeRefusal::NotAKey {
                    place: text.clone(),
                    key: key.to_string(),
                    why: why.clone(),
                })
            );
            let text = format!("list<map<{key}, uint8>[4]>[2]");
            assert_eq!(
                WrittenType::read(&text),
                Err(TypeRefusal::NotAKey {
                    place: format!("map<{key}, uint8>[4]"),
                    key: key.to_string(),
                    why,
                })
            );
        }
        // A map's value is any type.
        assert!(WrittenType::read("map<uint8, optional<float64>>[4]").is_ok());
        // The refusal names the key, the map and what makes the key none.
        let rule = WrittenType::read("map<float64, bool>[4]")
            .unwrap_err()
            .rule();
        assert!(
            rule.starts_with(
                "`float64` is no key of `map<float64, bool>[4]`: a float is no key: NaN"
            ),
            "{rule}"
        );
        assert!(rule.contains("(docs/adr/0108, D1)"), "{rule}");

        // A record key: each field a key, through every record a field names.
        let mut env = Table::default();
        let record = |fields: &[(&str, &str)]| -> Vec<(String, ValueType)> {
            fields
                .iter()
                .map(|(id, text)| (id.to_string(), ty(text)))
                .collect()
        };
        env.records.insert(
            "Zid".into(),
            record(&[("low", "uint64"), ("high", "uint64")]),
        );
        env.records.insert(
            "Chain".into(),
            record(&[
                ("zid", "record:Zid"),
                ("label", "string[8]"),
                ("on", "bool"),
            ]),
        );
        env.records.insert(
            "Ratio".into(),
            record(&[("id", "uint8"), ("ratio", "float64")]),
        );
        env.records.insert(
            "Deep".into(),
            record(&[("id", "uint8"), ("inner", "record:Maybe")]),
        );
        env.records
            .insert("Maybe".into(), record(&[("half", "optional<uint8>")]));
        env.records
            .insert("Tags".into(), record(&[("tags", "list<uint8>[2]")]));
        env.records.insert(
            "Node".into(),
            record(&[("id", "uint8"), ("next", "record:Node")]),
        );
        let judged = |text: &str| map_key_refusal(&ty(text), &env);
        assert_eq!(judged("map<record:Zid, string[8]>[4]"), None);
        assert_eq!(judged("set<record:Chain>[4]"), None);
        assert_eq!(
            judged("map<uint8, record:Ratio>[4]"),
            None,
            "a value is no key"
        );
        assert_eq!(
            judged("set<record:Ratio>[4]"),
            Some(TypeRefusal::NotAKey {
                place: "set<record:Ratio>[4]".into(),
                key: "record:Ratio".into(),
                why: NotAKeyWhy::Field {
                    field: "ratio".into(),
                    ty: "float64".into(),
                    why: Box::new(NotAKeyWhy::Float),
                },
            })
        );
        assert_eq!(
            judged("list<map<record:Deep, uint8>[2]>[2]"),
            Some(TypeRefusal::NotAKey {
                place: "map<record:Deep, uint8>[2]".into(),
                key: "record:Deep".into(),
                why: NotAKeyWhy::Field {
                    field: "inner.half".into(),
                    ty: "optional<uint8>".into(),
                    why: Box::new(NotAKeyWhy::MayBeAbsent),
                },
            })
        );
        let rule = judged("set<record:Tags>[2]")
            .map(|refusal| refusal.rule())
            .unwrap_or_default();
        assert!(
            rule.contains(
                "its field `tags` is a `list<uint8>[2]`, and every field of a record key is \
                 itself a key: a list, a map or a set is no key"
            ),
            "{rule}"
        );
        // A record that holds itself is no refusal here, and the walk ends.
        assert_eq!(judged("set<record:Node>[2]"), None);
        // A record no table resolves is its import's to refuse.
        assert_eq!(judged("set<record:Missing>[2]"), None);
        // The outermost map is judged first.
        let first = judged("map<record:Ratio, set<record:Deep>[2]>[2]");
        assert!(
            matches!(&first, Some(TypeRefusal::NotAKey { key, .. }) if key == "record:Ratio"),
            "{first:?}"
        );

        // A record key is judged by one rule at every depth a map is held
        // (docs/adr/0108, D13 item 3): the key of a map held at a key is a key
        // exactly where the same record keys a variable's map.
        env.records.insert(
            "QInfo".into(),
            record(&[("ratio", "float64"), ("tags", "list<uint8>[2]")]),
        );
        env.records.insert(
            "Hats".into(),
            record(&[("id", "uint8"), ("subs", "map<uint8, uint8>[2]")]),
        );
        env.records
            .insert("Worn".into(), record(&[("hat", "record:Hats")]));
        let judged = |text: &str| map_key_refusal(&ty(text), &env);
        assert_eq!(
            judged("map<string[64], map<record:Zid, record:QInfo>[2]>[4]"),
            None,
            "a record key held at a key, whatever the value it keys"
        );
        assert_eq!(judged("map<uint8, set<record:Chain>[2]>[4]"), None);
        assert_eq!(
            judged("map<string[64], map<record:Deep, uint8>[2]>[4]"),
            judged("map<record:Deep, uint8>[2]"),
            "an inner key is refused as the same key of a variable's map"
        );
        // ... and a record that holds a map or a set is no key, through every
        // record a field names, as one that holds a list is.
        assert_eq!(
            judged("map<uint8, set<record:Worn>[2]>[4]"),
            Some(TypeRefusal::NotAKey {
                place: "set<record:Worn>[2]".into(),
                key: "record:Worn".into(),
                why: NotAKeyWhy::Field {
                    field: "hat.subs".into(),
                    ty: "map<uint8, uint8>[2]".into(),
                    why: Box::new(NotAKeyWhy::Collection),
                },
            })
        );
    }

    /// A record holds a map or a set as a field (docs/adr/0108, D13 item 2):
    /// found by the field that holds it, through every record a field names,
    /// and told from one held inside another type of a field or under a
    /// union's case, where no record holds one. Its key is judged by the rule
    /// of every map (item 3), wherever the record that holds it is named.
    #[test]
    fn a_record_that_holds_a_map_is_found_by_the_field_that_holds_it() {
        let mut env = Table::default();
        let record = |fields: &[(&str, &str)]| -> Vec<(String, ValueType)> {
            fields
                .iter()
                .map(|(id, text)| (id.to_string(), ty(text)))
                .collect()
        };
        env.records.insert(
            "Hat".into(),
            record(&[("id", "uint32"), ("subs", "map<uint8, uint16>[2]")]),
        );
        env.records.insert(
            "Worn".into(),
            record(&[("at", "uint8"), ("hat", "record:Hat")]),
        );
        env.records
            .insert("Rack".into(), record(&[("hats", "list<record:Hat>[2]")]));
        env.records.insert(
            "Plain".into(),
            record(&[("id", "uint8"), ("tags", "list<uint8>[2]")]),
        );
        env.records.insert(
            "Ratio".into(),
            record(&[("id", "uint8"), ("ratio", "float64")]),
        );
        env.records.insert(
            "Odd".into(),
            record(&[("by", "map<record:Ratio, uint8>[2]")]),
        );
        env.records
            .insert("Loop".into(), record(&[("next", "record:Loop")]));
        // A union whose case holds a record its own document names `Hat`, a
        // record of a set where this table's `Hat` holds a map.
        let mut within = TypeScope::default();
        within.records.insert(
            "Hat".into(),
            ScopedRecord {
                fields: record(&[("id", "uint32"), ("subs", "set<uint8>[2]")]),
                ..ScopedRecord::default()
            },
        );
        let case = |name: &str, value: i128, record: Option<&str>| ScopedCase {
            variant: ScopedVariant {
                name: name.to_string(),
                value,
            },
            record: record.map(str::to_string),
        };
        env.unions.insert(
            "Wear".into(),
            ScopedUnion {
                cases: vec![case("none", 0, None), case("hat", 1, Some("Hat"))],
                scope: within,
                ..ScopedUnion::default()
            },
        );
        env.records
            .insert("Head".into(), record(&[("wear", "union:Wear")]));

        let held = |field: &str, place: &str, held: bool| {
            Some(HeldMap {
                field: field.into(),
                place: place.into(),
                held,
            })
        };
        let map = "map<uint8, uint16>[2]";
        assert_eq!(record_held_map("Hat", &env), held("subs", map, true));
        assert_eq!(record_held_map("Worn", &env), held("hat.subs", map, true));
        // Inside a list, no record holds it.
        assert_eq!(record_held_map("Rack", &env), held("hats.subs", map, false));
        assert_eq!(record_held_map("Plain", &env), None);
        assert_eq!(record_held_map("Loop", &env), None);
        assert_eq!(record_held_map("Nope", &env), None);
        assert_eq!(
            record_held_map("Hat", &env).map(|found| found.wire_place()),
            Some("subs: map<uint8, uint16>[2]".to_string())
        );
        // Under a union's case, read in the union's own scope, no record holds
        // it either.
        let set = "set<uint8>[2]";
        assert_eq!(union_held_map("Wear", &env), held("subs", set, false));
        assert_eq!(record_held_map("Head", &env), held("wear.subs", set, false));
        assert_eq!(union_held_map("Nope", &env), None);

        // What a wire position asks of its type: a record or a union it names
        // at any depth, the records first.
        let wire = |text: &str| wire_held_map(&ty(text), &env);
        assert_eq!(wire("list<record:Hat>[2]"), held("subs", map, true));
        assert_eq!(wire("list<union:Wear>[2]"), held("subs", set, false));
        assert_eq!(wire("list<record:Plain>[2]"), None);
        assert_eq!(wire("uint8"), None);

        // Where a record that holds a map stands: whole, and as the value of
        // a map at any depth of a map held at a key.
        for (text, stands) in [
            ("record:Hat", true),
            ("map<uint32, record:Hat>[2]", true),
            ("map<uint8, map<uint32, record:Hat>[2]>[2]", true),
            ("list<record:Hat>[2]", false),
            ("optional<record:Hat>", false),
            ("map<uint8, list<record:Hat>[2]>[2]", false),
            ("set<record:Hat>[2]", false),
            ("map<record:Hat, uint8>[2]", false),
            ("record:Worn", false),
        ] {
            assert_eq!(ty(text).holds_whole_or_at_a_key("Hat"), stands, "{text}");
        }

        // The key of a map a record holds is judged where the record is named
        // (item 3), by the rule of a variable's own map.
        let judged = |text: &str| map_key_refusal(&ty(text), &env);
        assert_eq!(judged("record:Hat"), None);
        assert_eq!(judged("map<uint32, record:Worn>[2]"), None);
        assert_eq!(judged("record:Loop"), None);
        let odd = judged("record:Odd");
        assert!(
            matches!(
                &odd,
                Some(TypeRefusal::NotAKey { place, key, .. })
                    if place == "map<record:Ratio, uint8>[2]" && key == "record:Ratio"
            ),
            "{odd:?}"
        );
        assert_eq!(judged("map<uint8, record:Odd>[2]"), odd);
        assert_eq!(judged("map<record:Ratio, uint8>[2]"), odd);
    }

    /// A map has no wire form yet (docs/adr/0108, D7): its sizes, its depth,
    /// its longest pointer and its grammars are refused naming it, inside a
    /// list, an optional or a record too, never answered with a number made up
    /// for it.
    #[test]
    fn a_map_has_no_wire_form_and_no_grammar() {
        let mut env = table();
        env.records.insert(
            "Holder".into(),
            vec![
                ("id".into(), ty("uint8")),
                ("faces".into(), ty("map<uint32, bool>[4]")),
            ],
        );
        for (text, place) in [
            ("map<uint32, bool>[4]", "map<uint32, bool>[4]"),
            ("set<string[8]>[2]", "set<string[8]>[2]"),
            ("list<set<uint8>[2]>[3]", "set<uint8>[2]"),
            ("optional<map<uint8, uint8>[1]>", "map<uint8, uint8>[1]"),
            ("record:Holder", "map<uint32, bool>[4]"),
        ] {
            let no_wire = SizeError::NoWireForm {
                place: place.into(),
            };
            let t = ty(text);
            assert_eq!(json_max_len(&t, &env), Err(no_wire.clone()), "{text}");
            assert_eq!(cbor_max_len(&t, &env), Err(no_wire.clone()), "{text}");
            assert_eq!(container_depth(&t, &env), Err(no_wire.clone()), "{text}");
            assert_eq!(longest_pointer(&t, &env), Err(no_wire), "{text}");
        }
        // ... but one in a saved state (D8): a map an array of the arrays of its
        // entries, a set an array of its keys.
        for (text, depth) in [
            ("map<uint32, bool>[4]", 2),
            ("map<uint32, list<uint8>[2]>[4]", 3),
            ("set<string[8]>[2]", 1),
            ("record:Holder", 3),
        ] {
            assert_eq!(saved_depth(&ty(text), &env), Ok(depth), "saved({text})");
        }
        assert_eq!(
            payload_json_max_len(&[("faces".into(), ty("set<uint8>[2]"))], &env),
            Err(SizeError::NoWireForm {
                place: "set<uint8>[2]".into()
            })
        );
        for (text, place) in [
            ("map<uint32, bool>[4]", "map<uint32, bool>[4]"),
            ("list<set<uint8>[2]>[3]", "set<uint8>[2]"),
        ] {
            let refused = GrammarError::NoWireForm {
                place: place.into(),
            };
            assert_eq!(
                schema_of(&ty(text)).map(|_| ()),
                Err(refused.clone()),
                "{text}"
            );
            assert_eq!(grammar_of(&ty(text)).map(|_| ()), Err(refused), "{text}");
        }
        // The refusal names the type and the record that decides its wire form.
        let why = SizeError::NoWireForm {
            place: "set<uint8>[2]".into(),
        }
        .to_string();
        assert!(
            why.starts_with(
                "`set<uint8>[2]` is a map or a set, which has no wire form yet (docs/adr/0108, \
                 D7)"
            ),
            "{why}"
        );
        assert_eq!(
            GrammarError::NoWireForm {
                place: "set<uint8>[2]".into()
            }
            .to_string(),
            why
        );
    }

    /// No slot of a statechart's lowering holds a map or a set through the one
    /// view of a slot, at any depth (docs/adr/0108, D10), and an algorithm's
    /// slot holds one whole and none inside another type (D5): each refusal
    /// names the type and the record that lands it.
    #[test]
    fn a_map_is_held_by_no_slot_yet_and_names_its_landing() {
        for (text, place, constructor) in [
            ("map<uint32, bool>[4]", "map<uint32, bool>[4]", "map"),
            ("set<uint8>", "set<uint8>", "set"),
            ("list<map<uint8, bool>[2]>[3]", "map<uint8, bool>[2]", "map"),
            ("optional<set<uint8>[2]>", "set<uint8>[2]", "set"),
        ] {
            let written = WrittenType::read(text).unwrap();
            let refused = Composition {
                place: place.into(),
                constructor: constructor.into(),
            };
            assert_eq!(written.slot_view(), Err(refused.clone()), "{text}");
            assert_eq!(
                written.variable_view(true, true),
                Err(refused.clone()),
                "{text}"
            );
            assert_eq!(WrittenType::from_attr(text), None, "{text}");
            // An algorithm's slot holds a map or a set whole (docs/adr/0108,
            // D5), and none inside another type.
            let whole = written.keyed().is_some_and(|map| *map == written);
            if whole {
                assert!(written.algorithm_view().is_ok(), "{text}");
                assert!(WrittenType::algorithm_from_attr(text).is_some(), "{text}");
            } else {
                assert_eq!(written.algorithm_view(), Err(refused.clone()), "{text}");
                assert_eq!(WrittenType::algorithm_from_attr(text), None, "{text}");
            }
            assert_eq!(
                written.keyed().map(ToString::to_string),
                Some(place.to_string())
            );
            assert_eq!(refused.landing(), Some(MAP_LANDING));
            let sentence = refused.sentence("<data id=\"faces\">", "a statechart's variable");
            assert!(
                sentence.ends_with("there yet (docs/adr/0108, D10)"),
                "{sentence}"
            );
        }
        // A composition of another constructor names no landing of its own.
        let list = Composition::of(&ty("list<list<uint8>[2]>[2]"));
        assert_eq!(list.landing(), None);
        assert!(list.sentence("e", "p").ends_with("its list there yet"));
        assert!(map_unlowered("set<uint8>[2]").contains("(docs/adr/0108, D10)"));
        assert!(record_map_unlowered("set<uint8>[2]").starts_with("`set<uint8>[2]`: "));
        let unread = map_value_unread("optional<uint8>", "map<uint8, optional<uint8>>[2]");
        assert!(
            unread.starts_with(
                "`optional<uint8>` as the value of `map<uint8, optional<uint8>>[2]`: a map's \
                 entry is read here when its value is a number"
            ),
            "{unread}"
        );
        assert!(
            unread.contains("(docs/adr/0108, D12)") && unread.ends_with("(docs/adr/0108, D10)"),
            "{unread}"
        );
        assert!(record_map_unlowered("set<uint8>[2]").ends_with("(docs/adr/0108, D13)"));
        assert_eq!(ty("list<uint8>[2]").keyed(), None);
    }

    /// A map fits as a list does, its key and its value judged before its
    /// bound, and a misfit names the key or the value by its path
    /// (docs/adr/0108, D1).
    #[test]
    fn a_misfit_inside_a_map_names_its_key_or_its_value() {
        let refused = |from: &str, to: &str| fits(&ty(from), &ty(to), &Documents).unwrap_err();
        let at = refused("map<string[4], uint8>[2]", "map<string[2], uint8>[2]");
        assert_eq!(
            (at.path.as_str(), at.from.as_str(), at.why),
            ("/*/key", "string[4]", MisfitReason::Bound)
        );
        let at = refused(
            "map<uint8, list<record:Q>[2]>[2]",
            "map<uint8, list<record:R>[2]>[2]",
        );
        assert_eq!(
            (at.path.as_str(), at.why),
            ("/*/value/*", MisfitReason::Identity)
        );
        let at = refused("set<uint8>[3]", "set<uint8>[2]");
        assert_eq!((at.path.as_str(), at.why), ("", MisfitReason::Bound));
        let at = refused("set<int8>[2]", "set<uint8>[2]");
        assert_eq!(
            (at.path.as_str(), at.why),
            ("/*", MisfitReason::Constructor)
        );
        assert_eq!(
            refused("set<uint8>[2]", "map<uint8, bool>[2]").why,
            MisfitReason::Constructor
        );
        assert_eq!(
            refused("list<uint8>[2]", "set<uint8>[2]").why,
            MisfitReason::Constructor
        );
        assert_eq!(
            fits(
                &ty("map<record:R2, string[1]>[1]"),
                &ty("optional<map<record:R, string[2]>[2]>"),
                &Documents
            ),
            Ok(())
        );
    }

    /// docs/adr/0166, D1 and D2: `$E` is a type parameter wherever a type is
    /// written, and `[$N]` a bound parameter wherever a bound is; each reads
    /// back as written, crosses the forge-AST by its spelling, and fits only
    /// itself.
    #[test]
    fn a_parameter_is_read_where_a_type_or_a_bound_is_written() {
        let read = |text: &str| WrittenType::read(text).unwrap();
        assert_eq!(
            read("$E"),
            WrittenType::Param {
                name: "E".to_string()
            }
        );
        let list = read("list<$E>[$N]");
        assert_eq!(list.type_params(), vec!["E"]);
        assert_eq!(list.bound_params(), vec!["N"]);
        assert_eq!(list.to_string(), "list<$E>[$N]");
        let counted = read("list<uint8>[2..$N]");
        assert_eq!(counted.to_string(), "list<uint8>[2..$N]");
        assert_eq!(counted.bound_params(), vec!["N"]);
        assert_eq!(read("map<$K, string[$N]>[8]").type_params(), vec!["K"]);
        assert_eq!(read("map<$K, string[$N]>[8]").bound_params(), vec!["N"]);
        assert_eq!(read("optional<$T>").type_params(), vec!["T"]);
        // A parameter is named as an alias is, and takes no bracket.
        assert!(matches!(
            WrittenType::read("$1"),
            Err(TypeRefusal::Unknown { .. })
        ));
        assert!(matches!(
            WrittenType::read("$E[4]"),
            Err(TypeRefusal::BoundOnUnboundable { .. })
        ));
        assert!(matches!(
            WrittenType::read("string[$9]"),
            Err(TypeRefusal::BadBound { .. })
        ));
        // A limit name keeps its reading: `$` is no character of one.
        assert_eq!(read("string[name=8]").bound_params(), Vec::<&str>::new());
        assert_eq!(
            serde_json::to_value(read("list<$E>[$N]").bounded().unwrap()).unwrap(),
            serde_json::json!({"list": {"param": "E"}, "max": "$N"})
        );
        let value = |text: &str| WrittenType::read(text).unwrap().bounded().unwrap();
        assert_eq!(fits(&value("$E"), &value("$E"), &Documents), Ok(()));
        assert_eq!(
            fits(&value("$E"), &value("$F"), &Documents).map_err(|at| at.why),
            Err(MisfitReason::Constructor)
        );
        assert_eq!(
            fits(&value("string[$N]"), &value("string[$N]"), &Documents),
            Ok(())
        );
        // A bound parameter is at least 1 in every instance: a number fits a
        // place of it only where it is at most 1, and every other pair that
        // names a parameter fits at some arguments and not at others, which
        // the forms leave undecided (docs/adr/0192, D2).
        assert_eq!(
            fits(&value("string[1]"), &value("string[$N]"), &Documents),
            Ok(())
        );
        assert_eq!(
            fits(&value("string[8]"), &value("string[$N]"), &Documents).map_err(|at| at.why),
            Err(MisfitReason::NotComparable)
        );
        assert_eq!(
            fits(&value("string[$N]"), &value("string[4096]"), &Documents).map_err(|at| at.why),
            Err(MisfitReason::NotComparable)
        );
        assert_eq!(
            fits(&value("string[$N]"), &value("string[$M]"), &Documents).map_err(|at| at.why),
            Err(MisfitReason::NotComparable)
        );
        // Its size and its grammar are its instance's.
        assert_eq!(
            json_max_len(&value("$E"), &TypeScope::default()),
            Err(SizeError::Parameter {
                place: "$E".to_string()
            })
        );
    }

    // ── The JSON binding (docs/adr/0185, D3) ────────────────────────────────

    fn site(text: &str, env: &dyn TypeEnv) -> JsonSite {
        json_binding(&ty(text), env).unwrap().root
    }

    fn field(name: &str, position: usize, site: JsonSite) -> JsonMember {
        JsonMember {
            name: name.into(),
            slot: JsonSlot::Field { position, site },
        }
    }

    fn tag(name: &str) -> JsonMember {
        JsonMember {
            name: name.into(),
            slot: JsonSlot::Tag,
        }
    }

    /// The names of `members`, in the order they stand.
    fn names(members: &[JsonMember]) -> Vec<&str> {
        members.iter().map(|member| member.name.as_str()).collect()
    }

    #[test]
    fn each_constructor_has_its_site_in_the_json_binding() {
        let env = table();
        for (text, expected) in [
            ("uint8", JsonSite::Number),
            ("uint16", JsonSite::Number),
            ("uint32", JsonSite::Number),
            ("int8", JsonSite::Number),
            ("int16", JsonSite::Number),
            ("int32", JsonSite::Number),
            ("uint64", JsonSite::Digits),
            ("int64", JsonSite::Digits),
            ("float32", JsonSite::Float32),
            ("float64", JsonSite::Float64),
            ("bool", JsonSite::Bool),
            ("string[8]", JsonSite::Text),
            ("bytes[4]", JsonSite::Bytes),
            (
                "enum:SignalLevel",
                JsonSite::Name {
                    alias: "SignalLevel".into(),
                },
            ),
            (
                "optional<int64>",
                JsonSite::Optional(Box::new(JsonSite::Digits)),
            ),
            (
                "list<bool>[3]",
                JsonSite::List {
                    elem: Box::new(JsonSite::Bool),
                    max: 3,
                },
            ),
            (
                "list<optional<float32>>[2]",
                JsonSite::List {
                    elem: Box::new(JsonSite::Optional(Box::new(JsonSite::Float32))),
                    max: 2,
                },
            ),
        ] {
            assert_eq!(site(text, &env), expected, "{text}");
        }
        let decimal = DecimalType::new(9, 2).unwrap();
        assert_eq!(
            json_binding(&ValueType::Decimal(decimal), &env).map(|binding| binding.root),
            Ok(JsonSite::Decimal(decimal))
        );
    }

    #[test]
    fn a_records_members_stand_in_the_order_of_the_bytes_of_their_names() {
        let mut env = table();
        let JsonSite::Record(item) = site("record:Item", &env) else {
            panic!("a record is bound as one");
        };
        assert_eq!((item.alias.as_str(), item.key.as_str()), ("Item", "Item"));
        // Each member keeps its field's declared position.
        assert_eq!(
            item.members,
            vec![
                field("amount", 1, JsonSite::Digits),
                field("blob", 5, JsonSite::Bytes),
                field("due", 4, JsonSite::Optional(Box::new(JsonSite::Digits))),
                field("id", 0, JsonSite::Number),
                field("label", 2, JsonSite::Text),
                field(
                    "level",
                    3,
                    JsonSite::Name {
                        alias: "SignalLevel".into()
                    }
                ),
                field(
                    "tags",
                    6,
                    JsonSite::List {
                        elem: Box::new(JsonSite::Text),
                        max: 4
                    }
                ),
            ]
        );
        // The order of bytes, not of letters: an upper-case letter before every
        // lower-case one, and a letter past ASCII after both.
        env.records.insert(
            "Odd".into(),
            vec![
                ("z".into(), ty("bool")),
                ("\u{e9}t\u{e9}".into(), ty("bool")),
                ("a".into(), ty("bool")),
                ("B".into(), ty("bool")),
            ],
        );
        let JsonSite::Record(odd) = site("record:Odd", &env) else {
            panic!("a record is bound as one");
        };
        assert_eq!(names(&odd.members), ["B", "a", "z", "\u{e9}t\u{e9}"]);
        let positions: Vec<usize> = odd
            .members
            .iter()
            .map(|member| match member.slot {
                JsonSlot::Field { position, .. } => position,
                JsonSlot::Tag => panic!("a record has no tag"),
            })
            .collect();
        assert_eq!(positions, [3, 2, 0, 1]);
    }

    #[test]
    fn a_unions_cases_hold_its_tag_among_their_members_in_print_order() {
        let env = union_table();
        let JsonSite::Union(shape) = site("union:Shape", &env) else {
            panic!("a union is bound as one");
        };
        assert_eq!(
            (shape.alias.as_str(), shape.key.as_str(), shape.tag.as_str()),
            ("Shape", "shape", "kind")
        );
        let radius = || vec![tag("kind"), field("radius", 0, JsonSite::Number)];
        assert_eq!(
            shape.cases,
            vec![
                JsonCase {
                    variant: "dot".into(),
                    record: None,
                    members: vec![tag("kind")],
                },
                JsonCase {
                    variant: "circle".into(),
                    record: Some("Radius".into()),
                    members: radius(),
                },
                JsonCase {
                    variant: "disc".into(),
                    record: Some("Radius".into()),
                    members: radius(),
                },
                JsonCase {
                    variant: "rect".into(),
                    record: Some("Rect".into()),
                    members: vec![
                        field("height", 1, JsonSite::Number),
                        tag("kind"),
                        field("width", 0, JsonSite::Number),
                    ],
                },
                JsonCase {
                    variant: "label".into(),
                    record: Some("Label".into()),
                    members: vec![
                        tag("kind"),
                        field(
                            "points",
                            1,
                            JsonSite::List {
                                elem: Box::new(JsonSite::Number),
                                max: 3,
                            },
                        ),
                        field("text", 0, JsonSite::Text),
                    ],
                },
            ]
        );
    }

    #[test]
    fn a_bindings_bound_is_the_largest_text_and_its_depth_the_deepest_container() {
        let env = union_table();
        for text in [
            "uint8",
            "float32",
            "string[8]",
            "optional<int64>",
            "list<list<uint8>[2]>[2]",
            "record:Item",
            "optional<record:Item>",
            "union:Shape",
            "list<union:Shape>[2]",
        ] {
            let t = ty(text);
            let binding = json_binding(&t, &env).unwrap();
            assert_eq!(binding.max_text, json_max_len(&t, &env).unwrap(), "{text}");
            assert_eq!(binding.depth, container_depth(&t, &env).unwrap(), "{text}");
        }
        // `[false,false,false]`: the brackets, three values and two commas.
        let flags = json_binding(&ty("list<bool>[3]"), &env).unwrap();
        assert_eq!((flags.max_text, flags.depth), (2 + 3 * 5 + 2, 1));
    }

    #[test]
    fn a_bindings_float_pointer_is_the_longest_place_of_a_float() {
        let mut env = union_table();
        env.records.insert(
            "Inner".into(),
            vec![
                ("x".into(), ty("float64")),
                ("label".into(), ty("string[4]")),
            ],
        );
        env.records.insert(
            "Probe".into(),
            vec![
                ("a".into(), ty("float32")),
                ("deeper".into(), ty("list<record:Inner>[12]")),
                ("count".into(), ty("uint8")),
            ],
        );
        env.records.insert(
            "Even".into(),
            vec![("b".into(), ty("float32")), ("a".into(), ty("float64"))],
        );
        env.records.insert(
            "Odd".into(),
            vec![("a~b/c".into(), ty("optional<float32>"))],
        );
        // A circle's radius is a float; a label's longer place holds none.
        let mut floating = shape_union();
        floating.scope.records.insert(
            "Radius".into(),
            case_record("radius", &[("radius", "float32")]),
        );
        env.unions.insert("Floating".into(), floating);
        let pointer = |t: &ValueType| json_binding(t, &env).unwrap().float_pointer;
        let written = |text: &str| pointer(&ty(text));
        assert_eq!(written("uint8"), None);
        assert_eq!(written("record:Item"), None);
        assert_eq!(written("union:Shape"), None);
        assert_eq!(written("float32"), Some(String::new()));
        assert_eq!(written("optional<float64>"), Some(String::new()));
        assert_eq!(written("list<float64>[10]"), Some("/9".to_string()));
        assert_eq!(written("record:Probe"), Some("/deeper/11/x".to_string()));
        assert_eq!(
            written("list<record:Probe>[2]"),
            Some("/1/deeper/11/x".to_string())
        );
        assert_eq!(written("union:Floating"), Some("/radius".to_string()));
        // Of two of one length, the first in print order.
        assert_eq!(written("record:Even"), Some("/a".to_string()));
        assert_eq!(written("record:Odd"), Some("/a~0b~1c".to_string()));
        // A list of no element holds no float.
        let empty = ValueType::List {
            elem: Box::new(ty("float32")),
            max: Bound::of(0),
        };
        assert_eq!(pointer(&empty), None);
    }

    #[test]
    fn a_type_with_no_size_or_a_walk_of_its_own_has_no_json_binding() {
        let env = table();
        let refusal = |t: &ValueType| json_binding(t, &env).unwrap_err();
        assert_eq!(
            refusal(&ty("record:Nope")),
            JsonBindingError::Size(SizeError::Unresolved {
                alias: "Nope".into()
            })
        );
        assert_eq!(
            refusal(&ty("enum:Nope")),
            JsonBindingError::Size(SizeError::Unresolved {
                alias: "Nope".into()
            })
        );
        let set = ValueType::Set {
            key: Box::new(ty("uint8")),
            max: Bound::of(2),
            order: MapOrder::Put,
            lookup: MapLookup::Hashed,
        };
        assert_eq!(
            refusal(&set),
            JsonBindingError::Size(SizeError::NoWireForm {
                place: set.to_string()
            })
        );
        let param = ValueType::Param { name: "E".into() };
        assert_eq!(
            refusal(&param),
            JsonBindingError::Size(SizeError::Parameter {
                place: param.to_string()
            })
        );
        let member = ValueType::Inductive {
            sort: MemberSort::Record,
            alias: "Tree".into(),
            nodes: Box::new(Bound::of(3)),
            depth: None,
        };
        let inductive = refusal(&member);
        assert_eq!(
            inductive,
            JsonBindingError::Inductive {
                place: member.to_string()
            }
        );
        assert_eq!(
            inductive.to_string(),
            inductive_unlowered(&member.to_string())
        );
        assert_eq!(
            JsonBindingError::from(SizeError::Overflow).to_string(),
            SizeError::Overflow.to_string()
        );
        let mut nodes = table();
        nodes.records.insert(
            "Node".into(),
            vec![("next".into(), ty("optional<record:Node>"))],
        );
        assert!(matches!(
            json_binding(&ty("record:Node"), &nodes),
            Err(JsonBindingError::Size(SizeError::ContainsItself { .. }))
        ));
    }

    /// docs/adr/0192, D2: two bounds of bound parameters are decided by their
    /// normal forms alone, each parameter at least what `least` gives it.
    #[test]
    fn a_bound_of_bound_parameters_is_decided_by_its_normal_form() {
        let bound = |text: &str| Bound::read(text).expect(text);
        let at_least = |least: u64| move |_: &str| least;
        let order =
            |value: &str, place: &str| bound_order(&bound(value), &bound(place), &at_least(1));
        // Equal normal forms, written two ways.
        assert_eq!(order("2 * $N + 1", "1 + $N * 2"), BoundOrder::Fits);
        // The place's is the value's plus a natural.
        assert_eq!(order("$N", "$N + 4"), BoundOrder::Fits);
        assert_eq!(order("$N + 4", "$N"), BoundOrder::NotComparable);
        // A number at most the place's least value fits; one past it is not
        // decided, since the place grows with its parameter.
        assert_eq!(order("3", "2 * $N + 1"), BoundOrder::Fits);
        assert_eq!(order("4", "2 * $N + 1"), BoundOrder::NotComparable);
        assert_eq!(
            bound_order(&bound("4"), &bound("2 * $N + 1"), &at_least(2)),
            BoundOrder::Fits
        );
        // An expression whose least is past a number is past it at every
        // argument.
        assert_eq!(order("2 * $N + 9", "10"), BoundOrder::Past);
        assert_eq!(order("$N", "10"), BoundOrder::NotComparable);
        // Two numbers are compared as numbers.
        assert_eq!(order("8", "9"), BoundOrder::Fits);
        assert_eq!(order("9", "8"), BoundOrder::Past);
        // Different products are not decided, whatever the arguments.
        assert_eq!(order("$N", "$M"), BoundOrder::NotComparable);
        assert_eq!(order("$N", "2 * $N"), BoundOrder::NotComparable);
        // A misfit that the forms do not decide says so.
        let from = ValueType::Bytes { max: bound("$M") };
        let to = ValueType::Bytes { max: bound("$N") };
        let misfit = fits(&from, &to, &Documents).expect_err("$M into $N");
        assert_eq!(misfit.why, MisfitReason::NotComparable);
    }

    /// docs/adr/0192, D2 and D4: a bound at its arguments is the argument for
    /// a parameter alone, the normal form of the substitution for an
    /// expression, and a number where every parameter is given one, refused
    /// where that number is no bound.
    #[test]
    fn a_bound_at_its_arguments_is_their_expression_or_its_value() {
        let bound = |text: &str| Bound::read(text).expect(text);
        let given = |name: &str| match name {
            "N" => Some(Bound::of(32)),
            "M" => Some(bound("2 * $K")),
            _ => None,
        };
        assert_eq!(bound("(4 * $N + 2) / 3").at(&given), Ok(Bound::of(43)));
        assert_eq!(bound("$M + 1").at(&given), Ok(bound("2 * $K + 1")));
        assert_eq!(bound("$N").at(&given), Ok(Bound::of(32)));
        assert_eq!(bound("$J + $N").at(&given), Ok(bound("$J + 32")));
        assert_eq!(bound("$N / 64").at(&given), Err(Some(0)));
        assert_eq!(bound("134217728 * $N").at(&given), Err(Some(4_294_967_296)));
        assert_eq!(bound("$N * 18446744073709551615").at(&given), Err(None));
        assert_eq!(bound("7").at(&given), Ok(Bound::of(7)));
    }

    /// docs/adr/0206, D2: a bound names an open value only where a
    /// statechart's own variable is read; every other reader refuses it by
    /// name, and a name that is no name is no bound.
    #[test]
    fn an_open_bound_is_read_only_where_a_statechart_variable_is() {
        assert!(matches!(
            WrittenType::read("bytes[@room]"),
            Err(TypeRefusal::OpenBoundMisplaced { .. })
        ));
        assert!(matches!(
            Bound::read("@room"),
            Err(TypeRefusal::OpenBoundMisplaced { .. })
        ));
        let table = WrittenType::read_admitting_open("map<uint32, bytes[@room]>[@instances]")
            .expect("a statechart variable's type names its open values");
        assert_eq!(table.to_string(), "map<uint32, bytes[@room]>[@instances]");
        assert_eq!(table.open_values_named(), vec!["instances", "room"]);
        assert!(WrittenType::read_admitting_open("list<uint8>[8]")
            .unwrap()
            .open_values_named()
            .is_empty());
        assert!(matches!(
            WrittenType::read_admitting_open("bytes[@9]"),
            Err(TypeRefusal::BadBound { .. })
        ));
    }

    /// docs/adr/0206, D2: binding gives each open bound its open value's
    /// least and build maximum; a name the statechart declares no open value
    /// of is answered by that name.
    #[test]
    fn binding_gives_an_open_bound_its_least_and_its_build_maximum() {
        let ranges = |name: &str| match name {
            "room" => Some((4, 64)),
            "instances" => Some((0, 256)),
            _ => None,
        };
        let table = WrittenType::read_admitting_open("map<uint32, bytes[@room]>[@instances]")
            .unwrap()
            .bind_open_values(&ranges)
            .expect("both are declared");
        let WrittenType::Map {
            value,
            max: Some(outer),
            ..
        } = &table
        else {
            panic!("a map: {table}");
        };
        assert_eq!(outer.max, 256);
        assert_eq!(
            outer.open,
            Some(OpenBound {
                name: "instances".to_string(),
                least: 0
            })
        );
        let WrittenType::Bytes { max: Some(room) } = value.as_ref() else {
            panic!("bytes: {value}");
        };
        assert_eq!(
            (room.max, room.open.as_ref().map(|o| o.least)),
            (64, Some(4))
        );
        assert_eq!(table.to_string(), "map<uint32, bytes[@room]>[@instances]");
        assert_eq!(
            WrittenType::read_admitting_open("list<bytes[@cell]>[8]")
                .unwrap()
                .bind_open_values(&ranges),
            Err("cell".to_string())
        );
    }

    /// docs/adr/0206, D5 items 1 and 4: a place of open bound holds a value of
    /// that open value or of a bound at most its least, and nothing else is
    /// proved; a value of an open bound stands in a place of a number at its
    /// build maximum.
    #[test]
    fn a_place_of_an_open_bound_is_proved_at_its_least() {
        let open = |name: &str, least: u32, max: u32| Bound {
            open: Some(OpenBound {
                name: name.to_string(),
                least,
            }),
            ..Bound::of(max)
        };
        let room = open("room", 4, 64);
        let order = |value: &Bound, place: &Bound| bound_order(value, place, &|_| 1);
        assert_eq!(order(&Bound::of(4), &room), BoundOrder::Fits);
        assert_eq!(order(&Bound::of(5), &room), BoundOrder::OpenUnproved);
        assert_eq!(order(&open("room", 4, 64), &room), BoundOrder::Fits);
        assert_eq!(order(&open("cell", 0, 3), &room), BoundOrder::Fits);
        assert_eq!(order(&open("cell", 0, 5), &room), BoundOrder::OpenUnproved);
        assert_eq!(order(&room, &Bound::of(64)), BoundOrder::Fits);
        assert_eq!(order(&room, &Bound::of(63)), BoundOrder::Past);
        let list = |max: Bound| ValueType::List {
            elem: Box::new(ValueType::Scalar(SceType::Uint8)),
            max,
        };
        assert_eq!(
            fits(&list(Bound::of(8)), &list(room.clone()), &Documents).map_err(|at| at.why),
            Err(MisfitReason::OpenUnproved)
        );
        assert_eq!(
            fits(&list(Bound::of(4)), &list(room.clone()), &Documents),
            Ok(())
        );
        assert_eq!(
            fits(&list(room.clone()), &list(Bound::of(8)), &Documents).map_err(|at| at.why),
            Err(MisfitReason::Bound)
        );
    }
}
