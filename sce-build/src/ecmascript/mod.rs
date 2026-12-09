// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2025 newmassrael
//
//! The W3C SCXML ECMAScript datamodel — parsed, then emitted as Lua.
//!
//! SCE runs the ECMAScript datamodel on a Lua interpreter, so every `cond`,
//! `expr` and `<script>` body in a `datamodel="ecmascript"` document has to
//! be translated. This module owns that translation end to end: tokenize
//! (sharing [`crate::forge::expr`]'s lexer), parse to an AST, emit Lua.
//!
//! # Why a parser
//!
//! What this replaced was a pipeline of about twenty-five string-rewriting
//! passes whose entry point could not fail — it returned `String`, so an
//! expression it did not recognise passed through unchanged and Lua then
//! ran it with a different meaning. Two consequences followed from that
//! signature, and both are the reason this module exists:
//!
//! * **Silence.** `Var1 && Var2` with `Var1 = 0` answers `false` in
//!   ECMAScript and `true` in the Lua the rewriter produced, because Lua's
//!   only falsy values are `nil` and `false`. Nothing reported anything;
//!   the guard simply took the other branch. The same held for `!`, for
//!   `? :`, and for every `==` between operands of different types.
//! * **No diagnosis.** A construct outside the accepted subset produced
//!   Lua that failed to compile at runtime, inside a generated string
//!   literal, with no reference back to the SCXML that wrote it.
//!
//! A parser answers both: the meaning of `&&` is decided on the AST where
//! the operand's runtime truthiness can be handed to `_scxml_truthy`, and
//! anything the grammar does not admit is an [`ExprError`] at codegen time
//! naming the construct.
//!
//! # Two dialects, one lexer
//!
//! SCE accepts two expression languages. Forge's Extended SCXML
//! ([`crate::forge::expr`]) is typed, forbids implicit coercion, and is a
//! single expression; W3C ECMAScript is untyped, coerces everywhere, and
//! admits statements. They share [`crate::forge::expr::tokenize_as`] and
//! nothing above it — a shared AST would force the six typed backend
//! emitters to contemplate array literals, `new` and function expressions
//! they can never receive, while a second lexer would let the two disagree
//! about string escapes and numeric forms, which is precisely where the
//! rewriter's bugs lived. `every_forge_expression_also_parses_as_ecmascript`
//! pins the containment the split relies on.

pub mod builtins;
pub mod lua;
pub mod parser;
pub mod reads;
pub mod resolve;
pub mod scope;

pub use crate::forge::error::ExprError;
pub use scope::{DocumentScope, ScopeStage};

/// A byte range of the text an entry point handed the parser: an
/// expression TRIMMED, as [`parser::parse_expression`] reads it — the
/// convention [`crate::forge::expression_site::ExpressionSite::locate`]
/// places against — or a `<script>` body as given.
pub type Span = std::ops::Range<usize>;

// A refusal, and the range of the source it was raised at — the forge
// dialect's type, since both dialects place a refusal the same way.
pub use crate::forge::expr::Refusal;

/// An ECMAScript expression, and the range of the source it was read from.
///
/// Untyped by construction: the W3C datamodel has no type annotations and
/// the Lua interpreter underneath has no static types either, so there is
/// no inference pass between this AST and the emitter.
///
/// `span` is what lets a refusal of the node be placed where its author
/// wrote it and report what they wrote (SCE_ERROR_CONTRACT §3.1.1). Until
/// 2026-09-24 the tree carried none, so a refusal could only restate the
/// name it judged — `.map` for a document that wrote `arr['map'](f)`, a
/// text its row does not hold.
#[derive(Debug, Clone)]
pub struct Expr {
    pub kind: ExprKind,
    pub span: Span,
}

/// Structural equality: two trees are the same expression whatever text
/// they were read from, so `span` — where, not what — takes no part, as in
/// the forge dialect's nodes.
impl PartialEq for Expr {
    fn eq(&self, other: &Self) -> bool {
        self.kind == other.kind
    }
}

impl Expr {
    pub fn new(kind: ExprKind, span: Span) -> Self {
        Self { kind, span }
    }
}

/// A name the author wrote — a member's property, a binding — and where.
///
/// For a member, `span` covers the accessor as written, `.name` or
/// `['name']`: ECMA-262 11.2.1 makes the two one operation and the parser
/// folds them into one node, so the accessor is the text a refusal of the
/// member names and a repair replaces, whichever spelling reached it. For a
/// binding it is the identifier.
#[derive(Debug, Clone)]
pub struct Name {
    pub text: String,
    pub span: Span,
}

/// Equal when the names are, for the reason [`Expr`]'s equality gives.
impl PartialEq for Name {
    fn eq(&self, other: &Self) -> bool {
        self.text == other.text
    }
}

/// What an ECMAScript expression is, apart from where it was written.
#[derive(Debug, Clone, PartialEq)]
pub enum ExprKind {
    /// Numeric literal, carried in its source spelling (`1`, `0x1f`,
    /// `1.5e3`). Lua 5.4 accepts every form ECMAScript writes here.
    Number(String),
    /// String literal with its ECMAScript escapes already decoded, so the
    /// emitter re-encodes for Lua from the actual characters rather than
    /// trying to make one escape grammar pass as another.
    Str(String),
    Bool(bool),
    /// `null` and `undefined` both land here. Lua has one empty value, and
    /// SCE binds `_NULL` and `_UNDEFINED` to it in every engine, so the two
    /// are indistinguishable downstream; see [`lua`] for what that costs.
    Nullish,
    Ident(String),
    /// `this` inside a constructor function. The emitter binds it to the
    /// table the constructor builds.
    This,
    Array(Vec<Expr>),
    Object(Vec<(String, Expr)>),
    Member {
        object: Box<Expr>,
        property: Name,
    },
    Index {
        object: Box<Expr>,
        index: Box<Expr>,
    },
    Call {
        callee: Box<Expr>,
        args: Vec<Expr>,
    },
    New {
        callee: Box<Expr>,
        args: Vec<Expr>,
    },
    Unary {
        op: UnaryOp,
        operand: Box<Expr>,
    },
    /// `++x` / `x--`. An expression with a side effect: it both stores and
    /// yields a value, which Lua has no expression form for. The emitter
    /// renders it as an immediately-called function.
    Update {
        op: UpdateOp,
        prefix: bool,
        target: Box<Expr>,
    },
    Binary {
        op: BinOp,
        left: Box<Expr>,
        right: Box<Expr>,
    },
    /// `&&` / `||`. Separate from [`ExprKind::Binary`] because these are the
    /// operators whose result is one of their *operands* rather than a
    /// boolean, which is what makes ECMAScript's falsy set observable.
    Logical {
        op: LogicalOp,
        left: Box<Expr>,
        right: Box<Expr>,
    },
    Conditional {
        condition: Box<Expr>,
        consequent: Box<Expr>,
        alternate: Box<Expr>,
    },
    Function {
        name: Option<Name>,
        params: Vec<Name>,
        body: Vec<Stmt>,
    },
    /// `x = v`, `x += v`. Also an expression in ECMAScript; the emitter
    /// renders it as a statement where the value is discarded and as an
    /// immediately-called function where it is not.
    Assign {
        /// `Some(op)` for a compound assignment, `None` for plain `=`.
        op: Option<BinOp>,
        target: Box<Expr>,
        value: Box<Expr>,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnaryOp {
    Neg,
    Pos,
    Not,
    BitNot,
    TypeOf,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UpdateOp {
    Inc,
    Dec,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LogicalOp {
    And,
    Or,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BinOp {
    Add,
    Sub,
    Mul,
    Div,
    Mod,
    StrictEq,
    StrictNeq,
    /// `==` / `!=`. Legal ECMAScript and legal here — unlike the Forge
    /// dialect, which rejects them because a typed language with no
    /// implicit coercion has nothing for them to mean.
    LooseEq,
    LooseNeq,
    Lt,
    Gt,
    LtEq,
    GtEq,
    BitAnd,
    BitOr,
    BitXor,
    Shl,
    Shr,
    UShr,
    InstanceOf,
    In,
}

/// An ECMAScript statement. Reached from `<script>` bodies and from
/// function bodies — the two places the W3C datamodel admits more than a
/// single expression.
#[derive(Debug, Clone, PartialEq)]
pub enum Stmt {
    Expr(Expr),
    /// `var a = 1, b;` — one statement, possibly several bindings.
    VarDecl(Vec<(Name, Option<Expr>)>),
    If {
        condition: Expr,
        consequent: Vec<Stmt>,
        alternate: Vec<Stmt>,
    },
    While {
        condition: Expr,
        body: Vec<Stmt>,
    },
    For {
        init: Option<Box<Stmt>>,
        test: Option<Expr>,
        update: Option<Expr>,
        body: Vec<Stmt>,
    },
    ForIn {
        /// `true` for `for (var k in o)`, `false` for `for (k in o)`. The
        /// emitter needs it to decide whether the loop variable is local.
        declares: bool,
        name: Name,
        object: Expr,
        body: Vec<Stmt>,
    },
    Return(Option<Expr>),
    FunctionDecl {
        name: Name,
        params: Vec<Name>,
        body: Vec<Stmt>,
    },
    Break,
    Continue,
    /// A lone `;`. Kept as a node rather than dropped so a parse round-trip
    /// is total over what the grammar accepts.
    Empty,
}

/// Translate an ECMAScript expression used for its **value** — `<data
/// expr>`, `<assign expr>`, `<param expr>`, `<log expr>`, `<send>`'s
/// attribute expressions.
///
/// The result is a Lua expression, not a statement, so it can be spliced
/// into the `= (…)` and `return (…)` positions the generated code puts it
/// in.
///
/// `scope` is the document's declarations. Three passes run in order —
/// parse, resolve, emit — and they answer three separable questions:
/// is this the grammar, do these names exist, what Lua is it. The
/// middle one is the only one that needs anything outside the source,
/// which is why it is the only one with a second parameter.
pub fn to_lua_value(source: &str, scope: &DocumentScope) -> Result<String, ExprError> {
    lower_value(source, scope).map_err(|refusal| refusal.error)
}

/// [`to_lua_value`], keeping the range of `source` — trimmed — a refusal was
/// raised at, for a caller holding the attribute it was read from.
pub fn lower_value(source: &str, scope: &DocumentScope) -> Result<String, Refusal> {
    let ast = parser::parse_expression(source)?;
    let objects = resolve::expression(&ast, scope)?;
    lua::emit_value(&ast, &objects)
}

/// Translate an ECMAScript expression used as a **condition** —
/// `transition/@cond`, `<if>`/`<elseif>`.
///
/// The result is a Lua expression of type boolean: ECMAScript truthiness is
/// applied here rather than left to Lua's, which counts `0` and `""` as
/// true.
pub fn to_lua_condition(source: &str, scope: &DocumentScope) -> Result<String, ExprError> {
    lower_condition(source, scope).map_err(|refusal| refusal.error)
}

/// [`to_lua_condition`], keeping where a refusal was raised — see
/// [`lower_value`].
pub fn lower_condition(source: &str, scope: &DocumentScope) -> Result<String, Refusal> {
    let ast = parser::parse_expression(source)?;
    let objects = resolve::expression(&ast, scope)?;
    lua::emit_condition(&ast, &objects)
}

/// The boolean a **condition** has at build time, or `None` when
/// deciding it needs the data model.
///
/// A guard SCE can decide here is a guard no backend has to carry a
/// script engine for, and every backend already has an arm for that
/// case. What the arm did not have was a *value*: it emitted the
/// author's text as target-language source, and the classifier that
/// chose it — `parser::check_expression_needs` — decided from
/// substrings, so its fallthrough sent anything it did not recognise
/// down that path. `cond="1"` became Rust `if 1 {` and Go `if 1 {`,
/// neither of which compiles, while C++ and C11 compiled it as their
/// own truthiness and Kotlin emitted `&& 1 ->`. `check` answered exit 0
/// with no record on any of them.
///
/// Only what ECMA-262 can evaluate with nothing bound is folded:
/// literals, and `!` over one. 11.4.9 defines that operator by
/// ToBoolean, which 9.2 defines for exactly these forms — `0`, `NaN`
/// and `""` are false, every other number and string is true, and both
/// spellings of the empty value are false. An identifier, a call or a
/// member read is *not* decidable here whatever it looks like: `x`
/// names something the data model holds, and answering it without the
/// data model is what the classifier used to do.
pub fn constant_truthiness(source: &str) -> Option<bool> {
    fold(&parser::parse_expression(source).ok()?)
}

fn fold(expr: &Expr) -> Option<bool> {
    match &expr.kind {
        // ECMA-262 9.2 ToBoolean, one arm per type it defines.
        ExprKind::Bool(b) => Some(*b),
        ExprKind::Nullish => Some(false),
        ExprKind::Str(s) => Some(!s.is_empty()),
        ExprKind::Number(text) => {
            // The literal is carried in its source spelling, so the
            // value it denotes is what decides — `0x0` is false and
            // `0.5` is true, neither of which the text alone shows.
            let value = parse_numeric_literal(text)?;
            Some(value != 0.0 && !value.is_nan())
        }
        ExprKind::Unary {
            op: UnaryOp::Not,
            operand,
        } => Some(!fold(operand)?),
        // `-1` is an operator applied to a literal rather than a literal
        // (ECMA-262 11.4.7), and neither sign changes what 9.2 answers
        // for a number: only zero and NaN are false, and negating either
        // leaves it that way.
        ExprKind::Unary {
            op: UnaryOp::Neg | UnaryOp::Pos,
            operand,
        } => match operand.kind {
            ExprKind::Number(_) => fold(operand),
            _ => None,
        },
        _ => None,
    }
}

/// The value an expression has at build time when it is a literal, or
/// `None` when it is anything that has to be evaluated.
///
/// The value side of [`constant_truthiness`]: what ECMA-262 can evaluate
/// with nothing bound. A number, a string, `true`, `false`, `null` (and
/// `undefined`, which leaves the data model as the same JSON `null` a
/// script engine writes for it), a sign applied to a number, and an array
/// or an object built of those. An identifier, a member read, a call or an
/// operator other than a sign is never one, whatever it would compute: it
/// is the data model's to evaluate.
///
/// An object keeps the last value written under a repeated key, as
/// ECMA-262 11.1.5 does. A number the double cannot hold finitely is not a
/// constant here, since JSON has no spelling for it.
pub fn constant_value(source: &str) -> Option<serde_json::Value> {
    constant(&parser::parse_expression(source).ok()?)
}

fn constant(expr: &Expr) -> Option<serde_json::Value> {
    use serde_json::Value as J;
    Some(match &expr.kind {
        ExprKind::Nullish => J::Null,
        ExprKind::Bool(b) => J::Bool(*b),
        ExprKind::Str(s) => J::String(s.clone()),
        ExprKind::Number(text) => finite_number(parse_numeric_literal(text)?)?,
        // `-1` is an operator applied to a literal (ECMA-262 11.4.7), and the
        // only one whose operand needs nothing bound to be read.
        ExprKind::Unary {
            op: op @ (UnaryOp::Neg | UnaryOp::Pos),
            operand,
        } => match &operand.kind {
            ExprKind::Number(text) => {
                let value = parse_numeric_literal(text)?;
                finite_number(if *op == UnaryOp::Neg { -value } else { value })?
            }
            _ => return None,
        },
        ExprKind::Array(items) => J::Array(items.iter().map(constant).collect::<Option<Vec<_>>>()?),
        ExprKind::Object(members) => {
            let mut object = serde_json::Map::new();
            for (key, value) in members {
                object.insert(key.clone(), constant(value)?);
            }
            J::Object(object)
        }
        _ => return None,
    })
}

fn finite_number(value: f64) -> Option<serde_json::Value> {
    serde_json::Number::from_f64(value).map(serde_json::Value::Number)
}

/// The value an ECMAScript numeric literal denotes, in every radix the
/// grammar writes it in.
pub(crate) fn parse_numeric_literal(text: &str) -> Option<f64> {
    let lowered = text.to_ascii_lowercase();
    for (prefix, radix) in [("0x", 16), ("0o", 8), ("0b", 2)] {
        if let Some(digits) = lowered.strip_prefix(prefix) {
            return i64::from_str_radix(digits, radix).ok().map(|n| n as f64);
        }
    }
    lowered.parse::<f64>().ok()
}

/// Translate a `<script>` body: a statement list, emitted as a Lua chunk.
pub fn to_lua_script(source: &str, scope: &DocumentScope) -> Result<String, ExprError> {
    lower_script(source, scope).map_err(|refusal| refusal.error)
}

/// [`to_lua_script`], keeping where a refusal was raised: a range of
/// `source` as given, since a body is not trimmed before it is read.
pub fn lower_script(source: &str, scope: &DocumentScope) -> Result<String, Refusal> {
    let stmts = parser::parse_script(source)?;
    let objects = resolve::script(&stmts, scope)?;
    lua::emit_script(&stmts, &objects)
}

/// Translate an assignment target (`<assign location>`, `<foreach item>`).
///
/// A location is a restricted expression — an identifier or a member/index
/// path rooted at one — and this rejects anything else instead of emitting
/// Lua that would assign to a temporary.
///
/// No name resolution: a location is a **write**, and writing is how this
/// datamodel's globals come into existence (ECMA-262 10.2.1, and the Lua
/// [`lua`] emits does the same). The specification makes a location that
/// cannot be created an `error.execution` at run time, which every
/// backend's assign path already raises — refusing here would refuse the
/// very documents that clause is written for. [`scope::DocumentScope`]
/// reads these locations as *declarations* for the same reason.
pub fn to_lua_location(source: &str) -> Result<String, ExprError> {
    lower_location(source).map_err(|refusal| refusal.error)
}

/// [`to_lua_location`], keeping where a refusal was raised — see
/// [`lower_value`].
pub fn lower_location(source: &str) -> Result<String, Refusal> {
    let ast = parser::parse_expression(source)?;
    lua::emit_location(&ast)
}
