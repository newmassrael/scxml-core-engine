// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2025 newmassrael
//
// RFC §synth-5-F build-time const-fold — single-source host interpreter.
//
// Purpose: evaluate `<sce:fold>` bodies on the host at code-generation
// time, producing a `Vec<ConstValue>` that the §synth-5-J-5 emitters
// serialize into per-language array literals. The interpreter is
// pure (no I/O, no allocation beyond the output vector) and
// budget-bounded (default 1_000_000 iterations across all folds in
// one document; CLI overridable via `--const-fold-budget=N`).
//
// Single-source means: one Rust evaluator drives the table values for
// every backend. Cross-language byte-equivalence on the underlying
// numeric data is therefore guaranteed by construction — only the
// per-language array-literal *syntax* differs.
//
// Statement vocabulary (RFC §synth-5-A): Var / Assign / If / While /
// Foreach are supported inside fold bodies; Return / Call are
// rejected (a fold body produces an array element via `<sce:yield>`,
// not via early return, and cannot invoke other algorithms).
//
// Numeric model: the integer arithmetic contract (SCE_FORGE.md §3.4.1),
// the one the runtime follows. Each expression is typed as the emitters
// type it (`expr::infer_types` over the fold's locals), and an integer
// operation computes at the width that typing gives it:
//
// - `+ - *` and unary `-` that leave the width, and `/ %` by zero or of a
//   signed MIN by -1, refuse the build (`algorithm/const-integer-failure`):
//   the runtime refuses the same operation, and a build-time value has no
//   caller to hand a failure to.
// - Bitwise operations and shifts wrap at the width — which is what keeps
//   CRC-class tables, whose canonical form shifts bits out of the top,
//   byte-equivalent to a hand-coded reference. A shift is its exact result
//   reduced to the width for every count at least 0, a count at or past the
//   width included; a count below 0 refuses the build, as the runtime fails it.
// - An operation on literals alone has no width until it lands, and is
//   computed exactly.
//
// Storing into a typed slot (Var.init, Assign target, yield element, the
// iter variable) takes the value exactly or refuses it; nothing truncates.
// Floats compute in `f64`.
//
// A constant of a decimal (docs/adr/0162, D6) is judged as a value of one in a
// body is and computed step by step by `sce_decimal`, the arithmetic the runtime
// runs, so there is no second one ([`evaluate_decimal_init`]). A fold body, and
// a constant of another type, computes with no decimal.

use std::collections::HashMap;

use sce_decimal::{exact, Binary, Failure, Rounding};

use crate::attribute_spelling::AttributeSpelling;
use crate::forge::error::{ExprError, ForgeError, GenerateError};
use crate::forge::expr::decimal::{DecimalOp, ROUNDINGS};
use crate::forge::expr::decimal_lowering::Step;
use crate::forge::expr::{self, BinOp, ExprKind, TypedExpr, UnaryOp};
use crate::forge::expression_site::ExpressionSite;
use crate::forge::import_context::ImportContext;
use crate::forge::int_ranges::HazardKind;
use crate::forge::model::{AlgorithmStmt, FoldBody, SceType};
use crate::forge::types::{InferredType, TypeCtx};
use crate::forge::value_type::DecimalType;

// ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━
// Internal error kind — boundary-lifted to typed `GenerateError`
// ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━

/// Context-free shape for the three RFC §synth-5-F wire codes. Internal
/// helpers raise these without knowing which algorithm + const
/// declaration owns the failure; the public entry points
/// ([`evaluate_fold`] / [`evaluate_scalar_init`]) attach the locator
/// from a [`ConstSite`] when crossing into the typed `GenerateError`
/// surface, producing wire-stable codes:
///
/// | variant | wire code |
/// |--|--|
/// | `NotFoldable`        | `algorithm/const-not-foldable` |
/// | `BudgetExceeded`     | `algorithm/const-fold-budget-exceeded` |
/// | `YieldTypeMismatch`  | `algorithm/const-yield-type-mismatch` |
/// | `IntegerFailure`     | `algorithm/const-integer-failure` |
#[derive(Debug)]
enum ConstFoldKind {
    /// Body construct outside the foldable substrate. `detail` quotes
    /// the specific clause (member access, runtime ident, malformed
    /// literal, …) so consumers reading the message text retain the
    /// established diagnostic shape.
    NotFoldable(String),
    /// Iteration budget exhausted. `budget` is the *configured* maximum
    /// (not the remaining count), so the message can quote the policy
    /// the operator is hitting verbatim.
    BudgetExceeded { budget: u64 },
    /// Coercion to the declared scalar / element type rejected:
    /// `produced` is the value's domain, `expected` the declared type.
    YieldTypeMismatch { expected: SceType, produced: String },
    /// An integer operation the contract refuses (SCE_FORGE.md §3.4.1), or
    /// a value the slot it is stored in cannot hold. `operation` is what the
    /// document writes — the operation, or the stored expression or iter
    /// variable — and `observed` what the fold met it with.
    IntegerFailure {
        operation: String,
        hazard: HazardKind,
        ty: InferredType,
        observed: String,
    },
}

impl ConstFoldKind {
    /// Boundary lift. Attaches `algorithm` + `const_name` to produce
    /// the typed [`GenerateError`] variant the diagnostic wire layer
    /// dispatches on. Called only from [`evaluate_fold`] /
    /// [`evaluate_scalar_init`] — internal helpers stay
    /// context-agnostic so a future caller (e.g. a unit test or a new
    /// fold-form site) can re-route the same logic with its own
    /// locator.
    fn into_generate_error(self, site: ConstSite<'_>) -> GenerateError {
        match self {
            Self::NotFoldable(detail) => GenerateError::ConstNotFoldable {
                algorithm: site.algorithm.to_string(),
                const_name: site.const_name.to_string(),
                detail,
            },
            Self::BudgetExceeded { budget } => GenerateError::ConstFoldBudgetExceeded {
                algorithm: site.algorithm.to_string(),
                const_name: Some(site.const_name.to_string()),
                budget,
            },
            Self::YieldTypeMismatch { expected, produced } => {
                GenerateError::ConstYieldTypeMismatch {
                    algorithm: site.algorithm.to_string(),
                    const_name: site.const_name.to_string(),
                    expected,
                    produced,
                }
            }
            Self::IntegerFailure {
                operation,
                hazard,
                ty,
                observed,
            } => GenerateError::ConstIntegerFailure {
                algorithm: site.algorithm.to_string(),
                const_name: site.const_name.to_string(),
                operation,
                hazard,
                ty: ty.describe().into(),
                observed,
            },
        }
    }
}

/// Locator threaded into every [`evaluate_fold`] /
/// [`evaluate_scalar_init`] call so error lifting can name the offending
/// declaration without re-parsing the message text.
#[derive(Clone, Copy)]
pub struct ConstSite<'a> {
    pub algorithm: &'a str,
    pub const_name: &'a str,
}

// ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━
// Public surface
// ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━

/// Iteration budget for the host interpreter.
///
/// RFC §synth-5-F bound 1: "Total iterations across all folds ≤
/// configurable budget (default 1M)". The same counter is decremented
/// on every fold iteration and on every nested-loop tick (while body,
/// foreach body), so a malicious or misauthored body cannot turn
/// `sce-build` into a general-purpose compute platform. CLI knob lives
/// at [`crate::compile_options::ForgeCompileOptions::const_fold_budget`]; the default
/// constant is the single source of truth.
///
/// Tracks both the configured maximum (`max`) and the running
/// `remaining` count so [`ConstFoldKind::BudgetExceeded`] can quote
/// the policy the operator is hitting.
#[derive(Clone, Copy, Debug)]
pub struct Budget {
    max: u64,
    remaining: u64,
}

impl Budget {
    /// RFC §synth-5-F default budget (1_000_000 total iterations).
    pub const DEFAULT_MAX_ITERS: u64 = 1_000_000;

    pub fn new(max_iters: u64) -> Self {
        Self {
            max: max_iters,
            remaining: max_iters,
        }
    }

    fn consume(&mut self) -> Result<(), ConstFoldKind> {
        if self.remaining == 0 {
            return Err(ConstFoldKind::BudgetExceeded { budget: self.max });
        }
        self.remaining -= 1;
        Ok(())
    }
}

impl Default for Budget {
    fn default() -> Self {
        Self::new(Self::DEFAULT_MAX_ITERS)
    }
}

/// One concrete numeric value the host interpreter produces.
///
/// Variants mirror every scalar `SceType` admitted by RFC §synth-5-A
/// algorithm bodies. `Bytes` and `String` are excluded because RFC
/// §synth-5-F's `array<elem, len>` outer type only admits scalar elements
/// (the parser enforces this). Each variant carries the same
/// fixed-width integer / float / bool that the eventual emitted
/// const slot will hold.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ConstValue {
    U8(u8),
    U16(u16),
    U32(u32),
    U64(u64),
    I8(i8),
    I16(i16),
    I32(i32),
    I64(i64),
    F32(f32),
    F64(f64),
    Bool(bool),
}

impl ConstValue {
    fn declared_type(&self) -> SceType {
        match self {
            Self::U8(_) => SceType::Uint8,
            Self::U16(_) => SceType::Uint16,
            Self::U32(_) => SceType::Uint32,
            Self::U64(_) => SceType::Uint64,
            Self::I8(_) => SceType::Int8,
            Self::I16(_) => SceType::Int16,
            Self::I32(_) => SceType::Int32,
            Self::I64(_) => SceType::Int64,
            Self::F32(_) => SceType::Float32,
            Self::F64(_) => SceType::Float64,
            Self::Bool(_) => SceType::Bool,
        }
    }
}

/// Evaluate a `<sce:fold>` body to its element vector.
///
/// Iterates `iter_var` over `[fold.range_start, fold.range_end)`,
/// running `fold.body` against a fresh local scope per iteration and
/// evaluating `fold.yield_expr` to one [`ConstValue`] per iteration.
/// The returned vector has length `range_end - range_start` and
/// every element's type equals `fold.elem_type`.
///
/// `site` locates the offending declaration so the boundary lift to
/// the typed [`GenerateError`] can route through the wire codes
/// `algorithm/const-not-foldable`,
/// `algorithm/const-fold-budget-exceeded`, and
/// `algorithm/const-yield-type-mismatch`.
pub fn evaluate_fold(
    fold: &FoldBody,
    budget: &mut Budget,
    site: ConstSite<'_>,
) -> Result<Vec<ConstValue>, GenerateError> {
    evaluate_fold_inner(fold, budget).map_err(|k| k.into_generate_error(site))
}

fn evaluate_fold_inner(
    fold: &FoldBody,
    budget: &mut Budget,
) -> Result<Vec<ConstValue>, ConstFoldKind> {
    let len = (fold.range_end - fold.range_start) as usize;
    let mut out = Vec::with_capacity(len);

    for i in fold.range_start..fold.range_end {
        budget.consume()?;
        let mut scope = Scope::new();
        let iter_value = coerce_to_const(
            EvalValue::Int(i as i128),
            &iter_var_type(&fold.elem_type, i),
            &fold.iter_var,
        )?;
        scope.declare(&fold.iter_var, iter_value);

        eval_stmts(&fold.body, &mut scope, budget)?;

        let yield_value = eval_expr_typed(&fold.yield_expr, &scope, &fold.elem_type)?;
        out.push(yield_value);
    }
    Ok(out)
}

/// Lower a scalar `<sce:const init=...>` literal to a [`ConstValue`]
/// of the declared type. Used by the algorithm renderer to emit
/// `const NAME: T = lit;` style declarations alongside the fold-form
/// arrays. Re-uses the same expression evaluator with an empty scope.
pub fn evaluate_scalar_init(
    init_expr: &str,
    declared: &SceType,
    site: ConstSite<'_>,
) -> Result<ConstValue, GenerateError> {
    let scope = Scope::new();
    eval_expr_typed(init_expr, &scope, declared).map_err(|k| k.into_generate_error(site))
}

/// The coefficient, at `declared`'s scale, of the value of a `<sce:const>` of a
/// decimal (docs/adr/0162, D6): `init_expr` over literals and the rounding modes
/// `imports` name, judged as a value of the type is wherever one is written, and
/// computed by the runtime's own arithmetic. A step that fails refuses the build
/// (`algorithm/const-integer-failure`), since a constant has no caller to hand a
/// failure to; an expression no decimal is the exact value of is refused by its own
/// code, at `spelling`.
pub fn evaluate_decimal_init(
    init_expr: &str,
    spelling: Option<&AttributeSpelling>,
    declared: DecimalType,
    imports: &[ImportContext],
    site: ConstSite<'_>,
) -> Result<i128, ForgeError> {
    let mut ctx = TypeCtx::new();
    crate::forge::type_ctx::insert_enum_imports(&mut ctx, imports);
    crate::forge::type_ctx::close_the_scope(&mut ctx);
    let settled = expr::settled_decimal_constant(init_expr, &ctx, declared)
        .map_err(|refusal| ExpressionSite::new(init_expr, spelling).place(refusal))?;
    let text = init_expr.trim();
    eval_node(&settled, &Scope::new(), text)
        .and_then(|value| match value {
            EvalValue::Decimal { coefficient, .. } => Ok(coefficient),
            EvalValue::Int(_) | EvalValue::Float(_) | EvalValue::Bool(_) => Err(
                ConstFoldKind::NotFoldable(format!("`{text}` is no value of {declared}")),
            ),
        })
        .map_err(|kind| kind.into_generate_error(site).into())
}

/// Iter-variable type. RFC §synth-5-F worked example uses `i: u32` over
/// `0..256`, but the IR derives the iter var's storage type from the
/// fold's `elem-type`. Picking the elem type is sufficient for every
/// fixture today (CRC-table form treats `i` as the same-width
/// integer it shifts left into the seed). When `elem_type` is a
/// float the iter variable falls back to `Int32` since
/// `range_start`/`range_end` are u32 in the IR.
fn iter_var_type(elem_type: &SceType, _iter_value: u32) -> SceType {
    match elem_type {
        SceType::Float32 | SceType::Float64 | SceType::Bool | SceType::String | SceType::Bytes => {
            SceType::Int32
        }
        _ => elem_type.clone(),
    }
}

// ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━
// Per-language array-literal serialisation
// ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━

/// Render one evaluated value as the initializer of a scalar constant.
///
/// The array form wraps a Kotlin `UByte` or `UShort` element as `(N).toUByte()`
/// for the factory's `vararg`, which is a call and so not a constant: a
/// `const val` of that initializer is `const 'val' initializer must be a
/// constant value`. An unsigned literal (`7u`) is one, and takes the declared
/// type when it fits it, so a Kotlin scalar of those two widths is written so.
/// Every other value, and every other language, is the array element's.
pub fn serialize_scalar_literal(value: &ConstValue, lang: crate::language::Language) -> String {
    match (value, lang) {
        (ConstValue::U8(v), crate::language::Language::Kotlin) => format!("{v}u"),
        (ConstValue::U16(v), crate::language::Language::Kotlin) => format!("{v}u"),
        (
            _,
            crate::language::Language::Rust
            | crate::language::Language::Cpp
            | crate::language::Language::Kotlin
            | crate::language::Language::Go
            | crate::language::Language::Python
            | crate::language::Language::Swift
            | crate::language::Language::C11,
        ) => serialize_array_literal_body(std::slice::from_ref(value), lang),
    }
}

/// Render an evaluated `Vec<ConstValue>` as a per-language array
/// literal body — the contents inside the brackets/braces. Caller
/// wraps with `[N]T{...}` (Go), `[T; N]` (Rust), `std::array<T, N>{
/// ... }` (Cpp), etc., per RFC §synth-5-J-5.
///
/// Element formatting:
/// - Integers emit decimal — readable for hand-authored tables and
///   identical across hex/decimal authoring of the source. Per-language
///   suffixes (`u`, `_u16`, `L`) are added only when the language
///   requires them to disambiguate the literal's width.
/// - Floats emit `Display` (`{}`) which produces the canonical
///   shortest-round-trip form. Sufficient for the float-table
///   fixtures the manifest exercises.
/// - Bools emit the language-native keyword.
pub fn serialize_array_literal_body(
    values: &[ConstValue],
    lang: crate::language::Language,
) -> String {
    use std::fmt::Write;
    let mut out = String::new();
    for (i, v) in values.iter().enumerate() {
        if i > 0 {
            out.push_str(", ");
        }
        let _ = write!(out, "{}", FormatValue { value: *v, lang });
    }
    out
}

struct FormatValue {
    value: ConstValue,
    lang: crate::language::Language,
}

impl std::fmt::Display for FormatValue {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        use crate::language::Language;
        match self.value {
            // Plain decimal integers in most backends; the surrounding
            // array type declaration disambiguates width, so no suffix
            // is required for byte-equivalence with hand-authored
            // tables. (CRC-class fixtures keep author intent visible
            // by emitting decimal too.)
            //
            // Kotlin is the exception: its `ubyteArrayOf` /
            // `ushortArrayOf` factories take `vararg UByte` /
            // `vararg UShort`, and Int → narrow-unsigned widening is
            // not implicit. Each element is wrapped in `(N).toU<T>()`
            // so the type matches the factory's vararg signature.
            // Signed `byteArrayOf` / `shortArrayOf` likewise need
            // `(N).toByte()` / `(N).toShort()` wrappers when an entry
            // exceeds the destination's positive range; we wrap
            // unconditionally for stability across input ranges.
            //
            // Swift is with the plain ones: `let t: [UInt8] = [0, 255]` takes
            // each element's width from the declared type, at every bound of
            // every integer type (compiled with Swift 6.4.0).
            ConstValue::U8(v) => match self.lang {
                Language::Kotlin => write!(f, "({v}).toUByte()"),
                Language::Rust
                | Language::Cpp
                | Language::Go
                | Language::Python
                | Language::Swift
                | Language::C11 => write!(f, "{v}"),
            },
            ConstValue::U16(v) => match self.lang {
                Language::Kotlin => write!(f, "({v}).toUShort()"),
                Language::Rust
                | Language::Cpp
                | Language::Go
                | Language::Python
                | Language::Swift
                | Language::C11 => write!(f, "{v}"),
            },
            ConstValue::U32(v) => match self.lang {
                Language::Kotlin => write!(f, "{v}u"),
                Language::Rust
                | Language::Cpp
                | Language::Go
                | Language::Python
                | Language::Swift
                | Language::C11 => write!(f, "{v}"),
            },
            // A value past `i64::MAX`, or `i64::MIN` below, is spelled the
            // way an expression's literal is (`expr::wide_literal_spelling`):
            // gcc and g++ refuse the bare decimal under `-Werror`, and
            // kotlinc has no literal for `Long`'s minimum.
            ConstValue::U64(v) => match expr::WideLiteral::of_unsigned(v)
                .and_then(|wide| expr::wide_literal_spelling(self.lang, wide, &v.to_string()))
            {
                Some(spelled) => f.write_str(&spelled),
                None => match self.lang {
                    Language::Kotlin => write!(f, "{v}uL"),
                    Language::Rust
                    | Language::Cpp
                    | Language::Go
                    | Language::Python
                    | Language::Swift
                    | Language::C11 => write!(f, "{v}"),
                },
            },
            ConstValue::I8(v) => match self.lang {
                Language::Kotlin => write!(f, "({v}).toByte()"),
                Language::Rust
                | Language::Cpp
                | Language::Go
                | Language::Python
                | Language::Swift
                | Language::C11 => write!(f, "{v}"),
            },
            ConstValue::I16(v) => match self.lang {
                Language::Kotlin => write!(f, "({v}).toShort()"),
                Language::Rust
                | Language::Cpp
                | Language::Go
                | Language::Python
                | Language::Swift
                | Language::C11 => write!(f, "{v}"),
            },
            ConstValue::I32(v) => write!(f, "{v}"),
            ConstValue::I64(v) => match expr::WideLiteral::of_signed(v).and_then(|wide| {
                expr::wide_literal_spelling(self.lang, wide, &v.unsigned_abs().to_string())
            }) {
                Some(spelled) => f.write_str(&spelled),
                None => match self.lang {
                    Language::Kotlin => write!(f, "{v}L"),
                    Language::Rust
                    | Language::Cpp
                    | Language::Go
                    | Language::Python
                    | Language::Swift
                    | Language::C11 => write!(f, "{v}"),
                },
            },
            ConstValue::F32(v) => format_float_lit(f, v as f64, true, self.lang),
            ConstValue::F64(v) => format_float_lit(f, v, false, self.lang),
            ConstValue::Bool(v) => match self.lang {
                Language::Python => write!(f, "{}", if v { "True" } else { "False" }),
                Language::Rust
                | Language::Cpp
                | Language::Kotlin
                | Language::Go
                | Language::Swift
                | Language::C11 => write!(f, "{v}"),
            },
        }
    }
}

fn format_float_lit(
    f: &mut std::fmt::Formatter<'_>,
    v: f64,
    is_f32: bool,
    lang: crate::language::Language,
) -> std::fmt::Result {
    use crate::language::Language;
    // `{:?}` always emits a `.` for floats (e.g. `1.0` rather than
    // `1`), guaranteeing the literal parses as a float in every
    // target — Rust would otherwise infer `1` as `i32`.
    let body = format!("{v:?}");
    match (is_f32, lang) {
        (true, Language::Rust) => write!(f, "{body}f32"),
        (false, Language::Rust) => write!(f, "{body}f64"),
        (true, Language::Cpp | Language::C11) => write!(f, "{body}f"),
        (false, Language::Cpp | Language::C11)
        | (_, Language::Kotlin | Language::Go | Language::Python | Language::Swift) => {
            write!(f, "{body}")
        }
    }
}

// ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━
// Internal: scope, eval values, statement / expression walker
// ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━

/// Lexical scope of a fold-body iteration. RFC §synth-5-F declares the
/// scope is per-iteration ("running `body` against a fresh local
/// scope per iteration") so each fold tick gets a brand-new
/// [`Scope`]; nested while/foreach bodies inherit the outer scope by
/// reference (mutating in place is fine — the structured-control
/// statements never escape their enclosing scope).
#[derive(Default)]
struct Scope {
    vars: HashMap<String, ConstValue>,
}

impl Scope {
    fn new() -> Self {
        Self::default()
    }

    fn declare(&mut self, name: &str, value: ConstValue) {
        self.vars.insert(name.to_string(), value);
    }

    fn assign(&mut self, name: &str, value: ConstValue) -> Result<(), ConstFoldKind> {
        if !self.vars.contains_key(name) {
            return Err(ConstFoldKind::NotFoldable(format!(
                "assignment target '{name}' is not in scope \
                 (fold-body assigns must reference an earlier <sce:var>)"
            )));
        }
        self.vars.insert(name.to_string(), value);
        Ok(())
    }

    fn lookup(&self, name: &str) -> Option<ConstValue> {
        self.vars.get(name).copied()
    }

    /// The scope as the typing the emitters run reads it: each local at the
    /// type it was declared with.
    fn type_ctx(&self) -> TypeCtx<'_> {
        let mut ctx = TypeCtx::new();
        for (name, value) in &self.vars {
            ctx.vars.insert(
                name.as_str(),
                InferredType::from_sce_type(&value.declared_type()),
            );
        }
        ctx
    }
}

/// Wide intermediate value used during arithmetic. Storage variables
/// live in [`Scope`] as typed [`ConstValue`]s; loading one widens to
/// `Int(i128)` (any int variant) or `Float(f64)`. Storing a result
/// back into a typed slot truncates with two-complement semantics
/// for narrow integers.
#[derive(Clone, Copy, Debug)]
enum EvalValue {
    Int(i128),
    Float(f64),
    Bool(bool),
    /// The number `coefficient` times `10^-scale` (docs/adr/0162, D2).
    Decimal {
        coefficient: i128,
        scale: u8,
    },
}

impl EvalValue {
    fn from_const(c: ConstValue) -> Self {
        match c {
            ConstValue::U8(v) => Self::Int(v as i128),
            ConstValue::U16(v) => Self::Int(v as i128),
            ConstValue::U32(v) => Self::Int(v as i128),
            ConstValue::U64(v) => Self::Int(v as i128),
            ConstValue::I8(v) => Self::Int(v as i128),
            ConstValue::I16(v) => Self::Int(v as i128),
            ConstValue::I32(v) => Self::Int(v as i128),
            ConstValue::I64(v) => Self::Int(v as i128),
            ConstValue::F32(v) => Self::Float(v as f64),
            ConstValue::F64(v) => Self::Float(v),
            ConstValue::Bool(v) => Self::Bool(v),
        }
    }

    fn to_bool(self) -> Result<bool, ConstFoldKind> {
        match self {
            Self::Bool(b) => Ok(b),
            Self::Int(i) => Ok(i != 0),
            Self::Float(_) => Err(ConstFoldKind::NotFoldable(
                "cannot use float as boolean".to_string(),
            )),
            Self::Decimal { .. } => Err(ConstFoldKind::NotFoldable(
                "cannot use a decimal as boolean".to_string(),
            )),
        }
    }
}

fn eval_stmts(
    stmts: &[AlgorithmStmt],
    scope: &mut Scope,
    budget: &mut Budget,
) -> Result<(), ConstFoldKind> {
    for s in stmts {
        eval_stmt(s, scope, budget)?;
    }
    Ok(())
}

fn eval_stmt(
    s: &AlgorithmStmt,
    scope: &mut Scope,
    budget: &mut Budget,
) -> Result<(), ConstFoldKind> {
    match s {
        AlgorithmStmt::Var {
            name,
            sce_type,
            init,
            ..
        } => {
            // Only a buffer (`bytes` or `list<T>`) lacks an initializer, and a
            // build-time fold computes scalar values — there is nothing to
            // fold a buffer into.
            let not_foldable = || {
                ConstFoldKind::NotFoldable(format!(
                    "local '{name}' is a {} buffer, and a build-time fold computes scalars",
                    sce_type.as_attr()
                ))
            };
            let init = init.as_deref().ok_or_else(not_foldable)?;
            // A local with an initializer is a scalar; `scalar()` states that
            // rather than assuming it.
            let scalar = sce_type.scalar().ok_or_else(not_foldable)?;
            let value = eval_expr_typed(init, scope, scalar)?;
            scope.declare(name, value);
            Ok(())
        }
        // A fold computes the scalar elements of a build-time array; a
        // record is not a value it can hold.
        AlgorithmStmt::RecordVar { name, alias, .. }
        | AlgorithmStmt::RecordFromCall { name, alias, .. } => Err(ConstFoldKind::NotFoldable(
            format!("local '{name}' is a record:{alias}, and a build-time fold computes scalars"),
        )),
        AlgorithmStmt::UnionVar { name, alias, .. }
        | AlgorithmStmt::UnionCopied { name, alias, .. } => Err(ConstFoldKind::NotFoldable(
            format!("local '{name}' is a union:{alias}, and a build-time fold computes scalars"),
        )),
        AlgorithmStmt::Assign { target, expr, .. } => {
            let target = target.trim();
            // Identifier-only LValues in fold bodies. Member/Index
            // assignments are out of scope for v1 — the fold's output
            // is the surrounding `array<elem, len>`, not an inner
            // mutable structure.
            if !is_simple_ident(target) {
                return Err(ConstFoldKind::NotFoldable(format!(
                    "assign target '{target}' is not a bare identifier \
                     (fold bodies cannot mutate members or indexed slots in v1)"
                )));
            }
            let prev = scope.lookup(target).ok_or_else(|| {
                ConstFoldKind::NotFoldable(format!("assign target '{target}' is not in scope"))
            })?;
            let new = eval_expr_typed(expr, scope, &prev.declared_type())?;
            scope.assign(target, new)?;
            Ok(())
        }
        AlgorithmStmt::If {
            cond,
            then_body,
            else_body,
            ..
        } => {
            let c = eval_expr(cond, scope, InferredType::Bool)?.to_bool()?;
            if c {
                eval_stmts(then_body, scope, budget)?;
            } else if let Some(eb) = else_body {
                eval_stmts(eb, scope, budget)?;
            }
            Ok(())
        }
        AlgorithmStmt::While {
            cond,
            body,
            max_iter,
            ..
        } => {
            let cap = max_iter.max();
            let mut ticks = 0u32;
            while eval_expr(cond, scope, InferredType::Bool)?.to_bool()? {
                if ticks >= cap {
                    return Err(ConstFoldKind::NotFoldable(format!(
                        "while loop exceeded max-iter={cap} \
                         (fold-body while loops must terminate within max-iter)"
                    )));
                }
                budget.consume()?;
                eval_stmts(body, scope, budget)?;
                ticks += 1;
            }
            Ok(())
        }
        AlgorithmStmt::Foreach {
            item, source, body, ..
        } => {
            // Source must resolve to a `bytes`-typed binding. v1 only
            // supports iterating `bytes`, mirroring algorithm-body
            // semantics (lower_algorithm_stmt :: AlgorithmStmt::Foreach).
            // Bytes are not foldable values today (no `bytes` const
            // can appear inside a fold scope), so this is unreachable
            // for fixtures that respect the parser's element-type
            // constraint — but a clean diagnostic guards us if a
            // future fixture changes that.
            let _ = (item, source, body);
            Err(ConstFoldKind::NotFoldable(
                "<sce:foreach> not supported inside a fold body in v1 \
                 (fold scope contains only scalar locals; bytes-typed \
                 iteration would require a `bytes` source binding which \
                 is not constructible at fold time)"
                    .to_string(),
            ))
        }
        AlgorithmStmt::Return { .. } => Err(ConstFoldKind::NotFoldable(
            "<sce:return> is forbidden inside a fold body (RFC §5.F — \
             fold elements are produced by <sce:yield>, not by early return)"
                .to_string(),
        )),
        AlgorithmStmt::Call { target, .. } => Err(ConstFoldKind::NotFoldable(format!(
            "<sce:call target=\"{target}\"> is forbidden inside a fold body \
             (RFC §5.F bound 3 — host interpreter is pure; cross-algorithm \
             calls require runtime resolution)"
        ))),
        AlgorithmStmt::Append { target, .. } => Err(ConstFoldKind::NotFoldable(format!(
            "<sce:append target=\"{target}\"> is forbidden inside a fold body \
             (fold scope contains only scalar locals; building a runtime byte \
             buffer is not a fold-time value)"
        ))),
        AlgorithmStmt::Put { target, .. }
        | AlgorithmStmt::Remove { target, .. }
        | AlgorithmStmt::Clear { target, .. } => Err(ConstFoldKind::NotFoldable(format!(
            "a write of the map `{target}` is forbidden inside a fold body \
             (fold scope contains only scalar locals; a map is no fold-time value, \
             docs/adr/0108)"
        ))),
        AlgorithmStmt::Require { cond, .. } => Err(ConstFoldKind::NotFoldable(format!(
            "<sce:require cond=\"{cond}\"> is forbidden inside a fold body \
             (a precondition hands its failure to an algorithm's caller, and a \
             build-time fold has no caller to hand it to)"
        ))),
        AlgorithmStmt::Static(_) => Err(ConstFoldKind::NotFoldable(
            crate::forge::model::NO_LANE_MEETS_A_STATIC_STATEMENT.to_string(),
        )),
        AlgorithmStmt::Graph(_) | AlgorithmStmt::GraphSearch(_) => Err(ConstFoldKind::NotFoldable(
            "a graph, or a statement over one, is forbidden inside a fold body (a search \
                 runs in the library a backend lowers it to, which a build-time fold does not \
                 run: docs/adr/0165, D5)"
                .to_string(),
        )),
    }
}

fn is_simple_ident(s: &str) -> bool {
    let s = s.trim();
    if s.is_empty() {
        return false;
    }
    let mut chars = s.chars();
    let first = chars.next().unwrap();
    if !(first == '_' || first.is_ascii_alphabetic()) {
        return false;
    }
    chars.all(|c| c == '_' || c.is_ascii_alphanumeric())
}

/// Evaluate an expression and coerce the result to `expected`.
fn eval_expr_typed(
    expr_text: &str,
    scope: &Scope,
    expected: &SceType,
) -> Result<ConstValue, ConstFoldKind> {
    let value = eval_expr(expr_text, scope, InferredType::from_sce_type(expected))?;
    coerce_to_const(value, expected, expr_text.trim())
}

/// Evaluate an expression to a wide [`EvalValue`] without type
/// coercion. Used at every site that does not store the result
/// (If.cond, While.cond) and as the inner step of
/// [`eval_expr_typed`]. `context` is the type the value lands in.
///
/// The tree is typed as the emitters type it before it is evaluated, so an
/// integer operation computes at the width it has at runtime — an operation
/// of literals at the type its context gives it, as every backend computes
/// it (`expr::type_integers_in`). Typing refuses nothing here but what has no
/// width at all (a shift of a literal that nothing types): a name out of
/// scope keeps its fold-specific refusal in [`eval_node`], and a value its
/// place cannot hold is refused where it is stored.
fn eval_expr(
    expr_text: &str,
    scope: &Scope,
    context: InferredType,
) -> Result<EvalValue, ConstFoldKind> {
    let text = expr_text.trim();
    let mut ast = expr::parse_to_ast(text).map_err(|refusal| map_expr_err(refusal.error))?;
    expr::infer_types(&mut ast, &scope.type_ctx());
    expr::reject_ill_typed_total_operations(&ast, text)
        .map_err(|refusal| map_expr_err(refusal.error))?;
    expr::type_integers_in(&mut ast, context, text)
        .map_err(|refusal| map_expr_err(refusal.error))?;
    eval_node(&ast, scope, text)
}

/// The integer width an operation computes at, as typing gave it, with the
/// operation as written — what the integer arithmetic contract checks it
/// against (SCE_FORGE.md §3.4.1).
struct IntWidth<'t> {
    ty: InferredType,
    lo: i128,
    hi: i128,
    operation: &'t str,
}

impl<'t> IntWidth<'t> {
    /// `None` for an operation typing gave no integer width: one on
    /// literals alone, or a real one.
    fn of(node: &TypedExpr, text: &'t str) -> Option<Self> {
        let (lo, hi) = node.ty.int_bounds()?;
        let operation = written(node, text);
        Some(Self {
            ty: node.ty.strip_quantity(),
            lo,
            hi,
            operation,
        })
    }

    fn signed(&self) -> bool {
        self.lo < 0
    }

    /// `v` modulo the width, read back at its signedness — the wrap a
    /// bitwise operation or a shift has at runtime.
    fn wrap(&self, v: i128) -> i128 {
        let span = self.hi - self.lo + 1;
        (v - self.lo).rem_euclid(span) + self.lo
    }

    fn fail(&self, hazard: HazardKind, observed: String) -> ConstFoldKind {
        ConstFoldKind::IntegerFailure {
            operation: self.operation.to_string(),
            hazard,
            ty: self.ty,
            observed,
        }
    }

    /// `a op n`, a shift, at this width (SCE_FORGE.md §3.4.1, "The width of a
    /// shift"): `a`, read at the width, shifted by `n` places and reduced to
    /// the width — `a * 2^n` for `<<`, the floor of `a / 2^n` for `>>`, and
    /// the floor of the width's unsigned bits of `a` over `2^n` for `>>>` —
    /// so a count at or past the width leaves 0, or -1 for a `>>` of a negative
    /// value. A count below 0 has no exact result and refuses the build, as the
    /// runtime fails it `out-of-range`.
    fn shift(&self, op: BinOp, a: i128, n: i128) -> Result<i128, ConstFoldKind> {
        if n < 0 {
            return Err(self.fail(
                HazardKind::NegativeShiftCount,
                format!("{a} {} {n}", op.token()),
            ));
        }
        let span = self.hi - self.lo + 1;
        let bits = i128::from(span.trailing_zeros());
        let a = self.wrap(a);
        let exact = if n >= bits {
            if op == BinOp::Shr && a < 0 {
                -1
            } else {
                0
            }
        } else {
            // `n` is below the width, at most 63, and `a` within 64 bits, so
            // no shift leaves `i128`.
            match op {
                BinOp::Shl => a << n,
                BinOp::Shr => a >> n,
                BinOp::UShr => a.rem_euclid(span) >> n,
                _ => unreachable!("non-shift op routed to IntWidth::shift: {op:?}"),
            }
        };
        Ok(self.wrap(exact))
    }

    /// `a op b` at this width, or the failure the contract names for it.
    fn arith(&self, op: BinOp, a: i128, b: i128) -> Result<i128, ConstFoldKind> {
        let observed = || format!("{a} {} {b}", op.token());
        let exact = match op {
            BinOp::Div | BinOp::Mod if b == 0 => {
                return Err(self.fail(HazardKind::DivideByZero, observed()));
            }
            BinOp::Div | BinOp::Mod if self.signed() && a == self.lo && b == -1 => {
                return Err(self.fail(HazardKind::MinDividedByMinusOne, observed()));
            }
            BinOp::Add => a.checked_add(b),
            BinOp::Sub => a.checked_sub(b),
            BinOp::Mul => a.checked_mul(b),
            BinOp::Div => a.checked_div(b),
            BinOp::Mod => a.checked_rem(b),
            _ => unreachable!("non-arith op routed to IntWidth::arith: {op:?}"),
        };
        exact
            .filter(|v| (self.lo..=self.hi).contains(v))
            .ok_or_else(|| self.fail(HazardKind::Overflow, observed()))
    }
}

/// `text` is the expression `node` was parsed from, which an integer
/// failure quotes the operation from.
fn eval_node(node: &TypedExpr, scope: &Scope, text: &str) -> Result<EvalValue, ConstFoldKind> {
    // A decimal is exact, and the values of a fold are integers and binary
    // reals: folded as one of those it would be another number. A settled tree
    // ([`evaluate_decimal_init`]) computes one in steps, and chooses between two.
    if let InferredType::Decimal(ty) = node.ty {
        let settled = matches!(
            node.kind,
            ExprKind::Conditional { .. }
                | ExprKind::Decimal {
                    op: DecimalOp::Settled(..),
                    ..
                }
        );
        if !settled {
            return Err(ConstFoldKind::NotFoldable(format!(
                "a value of {ty}, which no fold computes"
            )));
        }
    }
    match &node.kind {
        ExprKind::NumberLit(s) => parse_number_lit(s),
        ExprKind::BoolLit(b) => Ok(EvalValue::Bool(*b)),
        ExprKind::NullLit => Err(ConstFoldKind::NotFoldable(
            "`null` literal has no fold-time value".to_string(),
        )),
        ExprKind::StringLit { .. } => Err(ConstFoldKind::NotFoldable(
            "string literals are not foldable to a scalar array element".to_string(),
        )),
        ExprKind::BytesLit { .. } => Err(ConstFoldKind::NotFoldable(
            "byte-sequence literals are not foldable to a scalar array element".to_string(),
        )),
        ExprKind::Ident(name) => scope
            .lookup(name)
            .map(EvalValue::from_const)
            .ok_or_else(|| {
                ConstFoldKind::NotFoldable(format!(
                    "identifier '{name}' is not in fold scope \
                     (fold bodies see only the iter variable, locals declared \
                     by <sce:var>, and literals)"
                ))
            }),
        ExprKind::Raw(s) => Err(ConstFoldKind::NotFoldable(format!(
            "pre-rendered fragment '{s}' has no fold-time value"
        ))),
        ExprKind::Binary { op, left, right } => {
            let l = eval_node(left, scope, text)?;
            let r = eval_node(right, scope, text)?;
            let width = IntWidth::of(node, text);
            eval_binop(*op, l, r, width.as_ref())
        }
        ExprKind::Unary { op, operand } => {
            let v = eval_node(operand, scope, text)?;
            let width = IntWidth::of(node, text);
            eval_unop(*op, v, width.as_ref())
        }
        ExprKind::Conditional {
            condition,
            consequent,
            alternate,
        } => {
            let c = eval_node(condition, scope, text)?.to_bool()?;
            if c {
                eval_node(consequent, scope, text)
            } else {
                eval_node(alternate, scope, text)
            }
        }
        ExprKind::Member { .. } => Err(ConstFoldKind::NotFoldable(
            "member access is not supported inside a fold body \
             (cross-record references require runtime resolution)"
                .to_string(),
        )),
        ExprKind::Index { .. } => Err(ConstFoldKind::NotFoldable(
            "indexed access is not supported inside a fold body \
             (v1 fold scope contains only scalar locals)"
                .to_string(),
        )),
        ExprKind::Call { .. } => Err(ConstFoldKind::NotFoldable(
            "function calls are not supported inside a fold body \
             (RFC §5.F bound 3 — host interpreter is pure)"
                .to_string(),
        )),
        // RFC c7-wildcard W-project: a `BytesView` is produced only by the
        // algorithm-kind call-site projection — it never appears in a
        // build-time `<sce:fold>` body, which the parser-produced AST feeds
        // here verbatim. Treated as not-foldable for exhaustiveness.
        ExprKind::BytesView { .. } => Err(ConstFoldKind::NotFoldable(
            "borrowed-bytes-view projection is not a fold-time value \
             (algorithm-kind call-site node)"
                .to_string(),
        )),
        // Written just before a `may-fail` algorithm's emission, never into
        // the parser-produced AST a fold body feeds here.
        ExprKind::Checked { .. } => Err(ConstFoldKind::NotFoldable(
            "a checked integer operation is an emission node, not a fold-time value".to_string(),
        )),
        // A wrapping or saturating operation is its exact result reduced
        // into its type (docs/adr/0063, section 6), computed as written: it
        // never fails, and a saturating one is never reassociated. `max` and
        // `min` are the greater and the lesser of their operands.
        ExprKind::Total { op, left, right } => {
            let bounds = node
                .ty
                .int_bounds()
                .expect("a total operation that typed has an integer type");
            let operand = |side: &TypedExpr| -> Result<i128, ConstFoldKind> {
                let v = require_int(eval_node(side, scope, text)?)?;
                if !(bounds.0..=bounds.1).contains(&v) {
                    return Err(map_expr_err(ExprError::LiteralOutOfRange {
                        literal: v.to_string(),
                        ty: node.ty.describe(),
                        min: bounds.0.to_string(),
                        max: bounds.1.to_string(),
                    }));
                }
                Ok(v)
            };
            let a = operand(left)?;
            let b = match right {
                Some(right) => operand(right)?,
                None => 0,
            };
            Ok(EvalValue::Int(op.apply(bounds, a, b)))
        }
        ExprKind::Decimal {
            op: DecimalOp::Settled(step, _),
            operands,
        } => eval_step(*step, node, operands, scope, text),
        ExprKind::Decimal { op, .. } => Err(ConstFoldKind::NotFoldable(format!(
            "{} of a decimal, which no fold computes",
            op.name()
        ))),
    }
}

/// A decimal as its coefficient and its scale, as [`exact`] takes one.
type Scaled = (i128, u32);

/// One step of a decimal's computation, by the arithmetic the runtime's step of
/// the same name runs (`sce_forge_runtime::algorithm::decimal`).
fn eval_step(
    step: Step,
    node: &TypedExpr,
    operands: &[TypedExpr],
    scope: &Scope,
    text: &str,
) -> Result<EvalValue, ConstFoldKind> {
    let foreign = || {
        ConstFoldKind::NotFoldable(format!(
            "`{}` of a decimal, whose operands are no numbers a constant holds",
            step.name()
        ))
    };
    let number = |at: usize| -> Result<Scaled, ConstFoldKind> {
        match eval_node(operands.get(at).ok_or_else(foreign)?, scope, text)? {
            EvalValue::Decimal { coefficient, scale } => Ok((coefficient, u32::from(scale))),
            // Every integer a constant computes is an operand here only at a
            // width of at most 64 bits, which the arithmetic holds.
            EvalValue::Int(n) if i64::try_from(n).is_ok() || u64::try_from(n).is_ok() => Ok((n, 0)),
            EvalValue::Int(_) | EvalValue::Float(_) | EvalValue::Bool(_) => Err(foreign()),
        }
    };
    let mode = |at: usize| match operands.get(at).map(|mode| &mode.kind) {
        Some(ExprKind::Decimal {
            op: DecimalOp::Settled(Step::Mode(place), _),
            ..
        }) => ROUNDINGS
            .get(*place)
            .and_then(|(_, carrier)| u8::try_from(*carrier).ok())
            .and_then(Rounding::from_carrier)
            .ok_or_else(foreign),
        _ => Err(ConstFoldKind::NotFoldable(
            "a rounding mode of a constant is one the document writes by its name".to_string(),
        )),
    };
    let held = match node.ty.unwrap_optional() {
        InferredType::Decimal(ty) => Some(ty),
        _ => None,
    };
    let of_type = || held.ok_or_else(foreign);
    let decimal = |coefficient: i128, ty: DecimalType| EvalValue::Decimal {
        coefficient,
        scale: ty.scale(),
    };
    // What the step computed, or the failure the runtime's would hand on, told
    // with the numbers it met.
    let fails =
        |hazard: HazardKind, ty: InferredType, observed: String| ConstFoldKind::IntegerFailure {
            operation: written(node, text).to_string(),
            hazard,
            ty,
            observed,
        };
    let made = |answer: Result<i128, Failure>, ty: DecimalType, observed: String| {
        answer
            .map(|coefficient| decimal(coefficient, ty))
            .map_err(|failure| {
                let hazard = match failure {
                    Failure::Overflow => HazardKind::Overflow,
                    Failure::DivideByZero => HazardKind::DivideByZero,
                    Failure::Precondition => HazardKind::NotFinite,
                };
                fails(hazard, InferredType::Decimal(ty), observed)
            })
    };
    let shown = |(coefficient, scale): Scaled| expr::decimal::number_text(coefficient, scale);
    match step {
        Step::Literal(coefficient) => Ok(decimal(coefficient, of_type()?)),
        Step::Store | Step::FromInteger => {
            let (ty, a) = (of_type()?, number(0)?);
            // A place has no fewer fraction digits than what it is given, so
            // nothing is rounded and the mode is never read.
            let stored = exact::quantize(
                a.0,
                a.1,
                u32::from(ty.scale()),
                Rounding::TiesToEven,
                u32::from(ty.precision()),
            );
            // All a store can fail is that the place has too few digits.
            stored
                .map(|coefficient| decimal(coefficient, ty))
                .map_err(|_| fails(HazardKind::DoesNotFit, InferredType::Decimal(ty), shown(a)))
        }
        Step::ToInteger => {
            let (whole, _) = number(0)?;
            node.ty
                .int_bounds()
                .filter(|(lo, hi)| (lo..=hi).contains(&&whole))
                .map(|_| EvalValue::Int(whole))
                .ok_or_else(|| fails(HazardKind::DoesNotFit, node.ty, whole.to_string()))
        }
        Step::Negate => {
            let (coefficient, _) = number(0)?;
            Ok(decimal(-coefficient, of_type()?))
        }
        Step::Sum | Step::Difference | Step::Product => {
            let (ty, a, b) = (of_type()?, number(0)?, number(1)?);
            let digits = u32::from(ty.precision());
            let (answer, sign) = match step {
                Step::Sum => (exact::sum(a.0, a.1, b.0, b.1, digits), '+'),
                Step::Difference => (exact::difference(a.0, a.1, b.0, b.1, digits), '-'),
                _ => (exact::product(a.0, b.0, digits), '*'),
            };
            made(answer, ty, format!("{} {sign} {}", shown(a), shown(b)))
        }
        Step::Quantize => {
            let (ty, a) = (of_type()?, number(0)?);
            let (scale, digits) = (u32::from(ty.scale()), u32::from(ty.precision()));
            let rounded = exact::quantize(a.0, a.1, scale, mode(1)?, digits);
            made(rounded, ty, shown(a))
        }
        Step::RoundingProduct | Step::RoundingQuotient => {
            let (ty, a, b) = (of_type()?, number(0)?, number(1)?);
            let (scale, digits) = (u32::from(ty.scale()), u32::from(ty.precision()));
            let of = if step == Step::RoundingProduct {
                exact::rounding_product
            } else {
                exact::rounding_quotient
            };
            let rounded = of(a.0, a.1, b.0, b.1, scale, mode(2)?, digits);
            made(rounded, ty, format!("{}, {}", shown(a), shown(b)))
        }
        Step::ToDecimal => {
            let ty = of_type()?;
            let real = match eval_node(operands.first().ok_or_else(foreign)?, scope, text)? {
                EvalValue::Float(real) => real,
                EvalValue::Int(_) | EvalValue::Bool(_) | EvalValue::Decimal { .. } => {
                    return Err(foreign());
                }
            };
            let mode = mode(1)?;
            let rounded = match real.parts() {
                Some((negative, significand, exponent)) => exact::from_binary(
                    negative,
                    significand,
                    exponent,
                    u32::from(ty.scale()),
                    mode,
                    u32::from(ty.precision()),
                ),
                None => Err(Failure::Precondition),
            };
            made(rounded, ty, real.to_string())
        }
        Step::ToFloat64 | Step::ToFloat32 => {
            let (coefficient, scale) = number(0)?;
            let scale = u8::try_from(scale).map_err(|_| foreign())?;
            Ok(EvalValue::Float(if step == Step::ToFloat64 {
                sce_decimal::binary::to_f64(coefficient, scale)
            } else {
                f64::from(sce_decimal::binary::to_f32(coefficient, scale))
            }))
        }
        Step::Compare(op) => {
            let (a, b) = (number(0)?, number(1)?);
            let order = exact::compare(a.0, a.1, b.0, b.1);
            Ok(EvalValue::Bool(match op {
                BinOp::Lt => order.is_lt(),
                BinOp::LtEq => order.is_le(),
                BinOp::Gt => order.is_gt(),
                BinOp::GtEq => order.is_ge(),
                BinOp::StrictEq => order.is_eq(),
                BinOp::StrictNeq => order.is_ne(),
                _ => return Err(foreign()),
            }))
        }
        // A mode is read where it is taken, and nothing a constant names is
        // absent.
        Step::Mode(_) | Step::ModeOf | Step::Same { .. } => Err(foreign()),
    }
}

/// The text `node` was read from, `text` where it has no range of its own.
fn written<'t>(node: &TypedExpr, text: &'t str) -> &'t str {
    node.span
        .clone()
        .and_then(|span| text.get(span))
        .unwrap_or(text)
}

/// `width` is the integer width typing gave the operation, `None` when it
/// gave none (see [`IntWidth::of`]).
fn eval_binop(
    op: BinOp,
    l: EvalValue,
    r: EvalValue,
    width: Option<&IntWidth<'_>>,
) -> Result<EvalValue, ConstFoldKind> {
    use EvalValue as V;
    match op {
        BinOp::Add | BinOp::Sub | BinOp::Mul | BinOp::Div | BinOp::Mod => match (l, r) {
            (V::Int(a), V::Int(b)) => Ok(V::Int(match width {
                Some(w) => w.arith(op, a, b)?,
                None => arith_int(op, a, b)?,
            })),
            (V::Float(a), V::Float(b)) => Ok(V::Float(arith_float(op, a, b)?)),
            (V::Int(a), V::Float(b)) => Ok(V::Float(arith_float(op, a as f64, b)?)),
            (V::Float(a), V::Int(b)) => Ok(V::Float(arith_float(op, a, b as f64)?)),
            _ => Err(ConstFoldKind::NotFoldable(
                "arithmetic on non-numeric operand".to_string(),
            )),
        },
        BinOp::StrictEq => Ok(V::Bool(eq(l, r))),
        BinOp::StrictNeq => Ok(V::Bool(!eq(l, r))),
        BinOp::Lt | BinOp::Gt | BinOp::LtEq | BinOp::GtEq => match (l, r) {
            (V::Int(a), V::Int(b)) => Ok(V::Bool(cmp_int(op, a, b))),
            (V::Float(a), V::Float(b)) => Ok(V::Bool(cmp_float(op, a, b))),
            (V::Int(a), V::Float(b)) => Ok(V::Bool(cmp_float(op, a as f64, b))),
            (V::Float(a), V::Int(b)) => Ok(V::Bool(cmp_float(op, a, b as f64))),
            _ => Err(ConstFoldKind::NotFoldable(
                "comparison on non-numeric operand".to_string(),
            )),
        },
        BinOp::And => Ok(V::Bool(l.to_bool()? && r.to_bool()?)),
        BinOp::Or => Ok(V::Bool(l.to_bool()? || r.to_bool()?)),
        BinOp::BitAnd | BinOp::BitOr | BinOp::BitXor | BinOp::Shl | BinOp::Shr | BinOp::UShr => {
            let a = require_int(l)?;
            let b = require_int(r)?;
            if let (true, Some(w)) = (op.is_shift(), width) {
                return Ok(V::Int(w.shift(op, a, b)?));
            }
            let v = bitwise_int(op, a, b)?;
            Ok(V::Int(width.map_or(v, |w| w.wrap(v))))
        }
        // A build-time value is never absent: `??` has no operand to fold.
        BinOp::Coalesce => Err(ConstFoldKind::NotFoldable(
            "`??` on a value that is never absent".to_string(),
        )),
    }
}

/// Arithmetic on an operation typing gave no width — literals alone —
/// computed exactly; its value is checked where it is stored.
fn arith_int(op: BinOp, a: i128, b: i128) -> Result<i128, ConstFoldKind> {
    let exact = match op {
        BinOp::Div | BinOp::Mod if b == 0 => {
            return Err(ConstFoldKind::NotFoldable(format!(
                "integer {} by zero",
                if op == BinOp::Div {
                    "division"
                } else {
                    "modulo"
                }
            )));
        }
        BinOp::Add => a.checked_add(b),
        BinOp::Sub => a.checked_sub(b),
        BinOp::Mul => a.checked_mul(b),
        BinOp::Div => a.checked_div(b),
        BinOp::Mod => a.checked_rem(b),
        _ => unreachable!("non-arith op routed to arith_int: {op:?}"),
    };
    exact.ok_or_else(|| {
        ConstFoldKind::NotFoldable(format!(
            "`{a} {} {b}` leaves the 128-bit range the fold computes literals in",
            op.token()
        ))
    })
}

fn arith_float(op: BinOp, a: f64, b: f64) -> Result<f64, ConstFoldKind> {
    match op {
        BinOp::Add => Ok(a + b),
        BinOp::Sub => Ok(a - b),
        BinOp::Mul => Ok(a * b),
        BinOp::Div => Ok(a / b),
        BinOp::Mod => Ok(a % b),
        _ => unreachable!("non-arith op routed to arith_float: {op:?}"),
    }
}

fn cmp_int(op: BinOp, a: i128, b: i128) -> bool {
    match op {
        BinOp::Lt => a < b,
        BinOp::Gt => a > b,
        BinOp::LtEq => a <= b,
        BinOp::GtEq => a >= b,
        _ => unreachable!(),
    }
}

fn cmp_float(op: BinOp, a: f64, b: f64) -> bool {
    match op {
        BinOp::Lt => a < b,
        BinOp::Gt => a > b,
        BinOp::LtEq => a <= b,
        BinOp::GtEq => a >= b,
        _ => unreachable!(),
    }
}

fn bitwise_int(op: BinOp, a: i128, b: i128) -> Result<i128, ConstFoldKind> {
    match op {
        BinOp::BitAnd => Ok(a & b),
        BinOp::BitOr => Ok(a | b),
        BinOp::BitXor => Ok(a ^ b),
        BinOp::Shl => {
            if !(0..128).contains(&b) {
                return Err(ConstFoldKind::NotFoldable(format!(
                    "shift count {b} out of range"
                )));
            }
            Ok(a.wrapping_shl(b as u32))
        }
        BinOp::Shr | BinOp::UShr => {
            if !(0..128).contains(&b) {
                return Err(ConstFoldKind::NotFoldable(format!(
                    "shift count {b} out of range"
                )));
            }
            // Arithmetic shift on the wide domain. `>>>` of a typed operand
            // arrives here already read as its width's unsigned bits
            // (`eval_binop`), where the two shifts agree.
            Ok(a >> (b as u32))
        }
        _ => unreachable!("non-bitwise op routed to bitwise_int: {op:?}"),
    }
}

fn require_int(v: EvalValue) -> Result<i128, ConstFoldKind> {
    match v {
        EvalValue::Int(i) => Ok(i),
        EvalValue::Bool(b) => Ok(if b { 1 } else { 0 }),
        EvalValue::Float(_) => Err(ConstFoldKind::NotFoldable(
            "bitwise operation on float operand".to_string(),
        )),
        EvalValue::Decimal { .. } => Err(ConstFoldKind::NotFoldable(
            "bitwise operation on a decimal operand".to_string(),
        )),
    }
}

fn eq(a: EvalValue, b: EvalValue) -> bool {
    use EvalValue as V;
    match (a, b) {
        (V::Int(x), V::Int(y)) => x == y,
        (V::Float(x), V::Float(y)) => x == y,
        (V::Int(x), V::Float(y)) | (V::Float(y), V::Int(x)) => (x as f64) == y,
        (V::Bool(x), V::Bool(y)) => x == y,
        _ => false,
    }
}

/// `width` as for [`eval_binop`].
fn eval_unop(
    op: UnaryOp,
    v: EvalValue,
    width: Option<&IntWidth<'_>>,
) -> Result<EvalValue, ConstFoldKind> {
    use EvalValue as V;
    match op {
        UnaryOp::Pos => Ok(v),
        UnaryOp::Neg => match v {
            V::Int(i) => Ok(V::Int(match width {
                Some(w) => Some(-i)
                    .filter(|n| (w.lo..=w.hi).contains(n))
                    .ok_or_else(|| w.fail(HazardKind::Overflow, format!("-({i})")))?,
                None => i.checked_neg().ok_or_else(|| {
                    ConstFoldKind::NotFoldable(format!(
                        "`-{i}` leaves the 128-bit range the fold computes literals in"
                    ))
                })?,
            })),
            V::Float(f) => Ok(V::Float(-f)),
            V::Bool(_) => Err(ConstFoldKind::NotFoldable(
                "unary minus on bool".to_string(),
            )),
            // A settled tree negates a decimal in a step of its own.
            V::Decimal { .. } => Err(ConstFoldKind::NotFoldable(
                "unary minus on a decimal outside a decimal's constant".to_string(),
            )),
        },
        UnaryOp::Not => Ok(V::Bool(!v.to_bool()?)),
        UnaryOp::BitNot => match v {
            V::Int(i) => Ok(V::Int(width.map_or(!i, |w| w.wrap(!i)))),
            _ => Err(ConstFoldKind::NotFoldable(
                "bitwise NOT on non-integer".to_string(),
            )),
        },
    }
}

fn parse_number_lit(s: &str) -> Result<EvalValue, ConstFoldKind> {
    let s = s.trim();
    let is_float = s.contains('.')
        || s.chars().any(|c| c == 'e' || c == 'E') && !s.starts_with("0x") && !s.starts_with("0X");
    if is_float {
        s.parse::<f64>()
            .map(EvalValue::Float)
            .map_err(|e| ConstFoldKind::NotFoldable(format!("malformed float literal '{s}': {e}")))
    } else if let Some(rest) = s.strip_prefix("0x").or_else(|| s.strip_prefix("0X")) {
        i128::from_str_radix(rest, 16)
            .map(EvalValue::Int)
            .map_err(|e| ConstFoldKind::NotFoldable(format!("malformed hex literal '{s}': {e}")))
    } else if let Some(rest) = s.strip_prefix("0b").or_else(|| s.strip_prefix("0B")) {
        i128::from_str_radix(rest, 2)
            .map(EvalValue::Int)
            .map_err(|e| ConstFoldKind::NotFoldable(format!("malformed binary literal '{s}': {e}")))
    } else if let Some(rest) = s.strip_prefix("0o").or_else(|| s.strip_prefix("0O")) {
        i128::from_str_radix(rest, 8)
            .map(EvalValue::Int)
            .map_err(|e| ConstFoldKind::NotFoldable(format!("malformed octal literal '{s}': {e}")))
    } else {
        s.parse::<i128>().map(EvalValue::Int).map_err(|e| {
            ConstFoldKind::NotFoldable(format!("malformed integer literal '{s}': {e}"))
        })
    }
}

/// Store `value` in a slot of type `ty`. `written` is what the document
/// writes for the value — the stored expression, or the iter variable's
/// name — which a refusal quotes.
fn coerce_to_const(
    value: EvalValue,
    ty: &SceType,
    written: &str,
) -> Result<ConstValue, ConstFoldKind> {
    use SceType::*;
    match (value, ty) {
        (EvalValue::Bool(b), Bool) => Ok(ConstValue::Bool(b)),
        (EvalValue::Int(i), Bool) => Ok(ConstValue::Bool(i != 0)),
        (EvalValue::Bool(_), _) => Err(ConstFoldKind::YieldTypeMismatch {
            expected: ty.clone(),
            produced: "bool".to_string(),
        }),

        (EvalValue::Float(f), Float32) => Ok(ConstValue::F32(f as f32)),
        (EvalValue::Float(f), Float64) => Ok(ConstValue::F64(f)),
        (EvalValue::Int(i), Float32) => Ok(ConstValue::F32(i as f32)),
        (EvalValue::Int(i), Float64) => Ok(ConstValue::F64(i as f64)),

        (EvalValue::Float(_), _) => Err(ConstFoldKind::YieldTypeMismatch {
            expected: ty.clone(),
            produced: "float".to_string(),
        }),
        (EvalValue::Decimal { .. }, _) => Err(ConstFoldKind::YieldTypeMismatch {
            expected: ty.clone(),
            produced: "decimal".to_string(),
        }),

        // Exactly, or not at all (SCE_FORGE.md §3.4.1): truncating here
        // would store a value no backend computes.
        (EvalValue::Int(i), Uint8 | Uint16 | Uint32 | Uint64 | Int8 | Int16 | Int32 | Int64) => {
            let fits = match ty {
                Uint8 => u8::try_from(i).map(ConstValue::U8).ok(),
                Uint16 => u16::try_from(i).map(ConstValue::U16).ok(),
                Uint32 => u32::try_from(i).map(ConstValue::U32).ok(),
                Uint64 => u64::try_from(i).map(ConstValue::U64).ok(),
                Int8 => i8::try_from(i).map(ConstValue::I8).ok(),
                Int16 => i16::try_from(i).map(ConstValue::I16).ok(),
                Int32 => i32::try_from(i).map(ConstValue::I32).ok(),
                _ => i64::try_from(i).map(ConstValue::I64).ok(),
            };
            fits.ok_or_else(|| ConstFoldKind::IntegerFailure {
                operation: written.to_string(),
                hazard: HazardKind::Overflow,
                ty: InferredType::from_sce_type(ty),
                observed: i.to_string(),
            })
        }

        // String / Bytes are not RFC §synth-5-F element types — the parser
        // already rejects them on `array<elem>` so this arm is
        // unreachable for fixtures, but keeping the explicit error
        // closes the typed-coercion match exhaustively.
        (_, String | Bytes) => Err(ConstFoldKind::YieldTypeMismatch {
            expected: ty.clone(),
            produced: "scalar fold yield".to_string(),
        }),
        // Enum-typed array elements would
        // require resolving the imported enum's variants — out of
        // scope for the scalar const-fold path. Authors using enum
        // element types reach this only via misconfiguration; the
        // explicit error keeps the match exhaustive.
        (_, Enum(_)) => Err(ConstFoldKind::YieldTypeMismatch {
            expected: ty.clone(),
            produced: "scalar fold yield".to_string(),
        }),
    }
}

fn map_expr_err(e: ExprError) -> ConstFoldKind {
    ConstFoldKind::NotFoldable(format!("failed to parse fold-body expression: {e}"))
}

// ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━
// Unit tests
// ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━

#[cfg(test)]
mod tests {
    use super::*;
    use crate::forge::model::{AlgorithmStmt, FoldBody, SceType};

    /// Test-only locator. Real call sites pass authoring identifiers;
    /// unit tests don't care about the wire-locator content.
    const TEST_SITE: ConstSite<'static> = ConstSite {
        algorithm: "test_alg",
        const_name: "test_const",
    };

    /// Smoke evaluator: `array<u16, 4> { i + i }` over `0..4`
    /// should produce `[0, 2, 4, 6]`.
    #[test]
    fn smoke_doubled_table() {
        let fold = FoldBody {
            range_start: 0,
            range_end: 4,
            iter_var: "i".into(),
            elem_type: SceType::Uint16,
            body: vec![AlgorithmStmt::Var {
                name: "doubled".into(),
                name_spelling: None,
                sce_type: crate::forge::model::AlgorithmValueType::Scalar(SceType::Uint16),
                init: Some("i + i".into()),
                type_spelling: None,
                init_spelling: None,
                capacity_spelling: None,
            }],
            yield_expr: "doubled".into(),
            yield_spelling: None,
        };
        let mut budget = Budget::default();
        let out = evaluate_fold(&fold, &mut budget, TEST_SITE).unwrap();
        assert_eq!(
            out,
            vec![
                ConstValue::U16(0),
                ConstValue::U16(2),
                ConstValue::U16(4),
                ConstValue::U16(6),
            ]
        );
    }

    /// CRC16-CCITT-FALSE table generation. Hand-computed reference
    /// values (rows 0, 1, 2, 0xFF) come from any canonical CRC16
    /// reference implementation (e.g. crccalc.com); identical
    /// across endianness because the table is byte-keyed.
    #[test]
    fn crc16_ccitt_false_table_matches_reference() {
        let fold = FoldBody {
            range_start: 0,
            range_end: 256,
            iter_var: "i".into(),
            elem_type: SceType::Uint16,
            body: vec![
                AlgorithmStmt::Var {
                    name: "c".into(),
                    name_spelling: None,
                    sce_type: crate::forge::model::AlgorithmValueType::Scalar(SceType::Uint16),
                    init: Some("i << 8".into()),
                    type_spelling: None,
                    init_spelling: None,
                    capacity_spelling: None,
                },
                AlgorithmStmt::Var {
                    name: "bit".into(),
                    name_spelling: None,
                    sce_type: crate::forge::model::AlgorithmValueType::Scalar(SceType::Uint16),
                    init: Some("0".into()),
                    type_spelling: None,
                    init_spelling: None,
                    capacity_spelling: None,
                },
                AlgorithmStmt::While {
                    cond: "bit < 8".into(),
                    cond_spelling: None,
                    max_iter: crate::forge::iteration_bound::IterationBound::of(8),
                    body: vec![
                        AlgorithmStmt::If {
                            cond: "(c & 0x8000) !== 0".into(),
                            cond_spelling: None,
                            then_body: vec![AlgorithmStmt::Assign {
                                target: "c".into(),
                                target_spelling: None,
                                expr: "(c << 1) ^ 0x1021".into(),
                                expr_spelling: None,
                            }],
                            else_body: Some(vec![AlgorithmStmt::Assign {
                                target: "c".into(),
                                target_spelling: None,
                                expr: "c << 1".into(),
                                expr_spelling: None,
                            }]),
                            else_location: None,
                        },
                        AlgorithmStmt::Assign {
                            target: "bit".into(),
                            target_spelling: None,
                            expr: "bit + 1".into(),
                            expr_spelling: None,
                        },
                    ],
                },
            ],
            yield_expr: "c".into(),
            yield_spelling: None,
        };
        let mut budget = Budget::default();
        let out = evaluate_fold(&fold, &mut budget, TEST_SITE).expect("CRC16 fold must evaluate");
        // Reference values verified against the canonical CRC16-CCITT-FALSE
        // table (poly 0x1021, init 0xFFFF, no reflect, no xor-out — RFC 1662
        // / ISO/IEC 13239 / X.25). Spot-checks in each octet of the index
        // space prove every nested control-flow branch executes correctly.
        assert_eq!(out.len(), 256);
        assert_eq!(out[0x00], ConstValue::U16(0x0000));
        assert_eq!(out[0x01], ConstValue::U16(0x1021));
        assert_eq!(out[0x02], ConstValue::U16(0x2042));
        assert_eq!(out[0x08], ConstValue::U16(0x8108));
        assert_eq!(out[0x10], ConstValue::U16(0x1231));
        assert_eq!(out[0x80], ConstValue::U16(0x9188));
        assert_eq!(out[0xFF], ConstValue::U16(0x1EF0));
    }

    /// The coefficient of the constant `init` of `decimal(precision, scale)`.
    fn decimal(init: &str, precision: u8, scale: u8) -> Result<i128, ForgeError> {
        let declared = DecimalType::new(precision, scale).expect("a type of the grammar");
        evaluate_decimal_init(init, None, declared, &[], TEST_SITE)
    }

    /// docs/adr/0162, D6: a constant of a decimal is the exact value of its
    /// expression, at the scale of its type.
    #[test]
    fn a_constant_of_a_decimal_is_its_exact_value() {
        for (init, precision, scale, coefficient) in [
            ("0.025", 4, 3, 25),
            ("-1.25", 9, 2, -125),
            ("2", 9, 2, 200),
            ("0.1 + 0.2", 2, 1, 3),
            ("1 - 0.975", 4, 3, 25),
            ("1.05 * 1.1", 4, 3, 1155),
            ("-(1.5 - 2)", 2, 1, 5),
            ("0.2 < 0.3 ? 1.5 : 2.5", 2, 1, 15),
        ] {
            assert_eq!(
                decimal(init, precision, scale).expect(init),
                coefficient,
                "{init}"
            );
        }
    }

    /// A step that fails refuses the build, with the numbers it met.
    #[test]
    fn a_constant_of_a_decimal_past_its_digits_refuses_the_build() {
        let most = "9".repeat(38);
        for (init, precision, scale, wanted, met) in [
            (
                "99.9 + 1".to_string(),
                3,
                1,
                HazardKind::DoesNotFit,
                "100.9".to_string(),
            ),
            (
                format!("{most} + 1"),
                38,
                0,
                HazardKind::Overflow,
                format!("{most} + 1"),
            ),
        ] {
            match decimal(&init, precision, scale) {
                Err(ForgeError::Generate(refused)) => match *refused {
                    GenerateError::ConstIntegerFailure {
                        hazard, observed, ..
                    } => assert_eq!((hazard, observed), (wanted, met), "{init}"),
                    other => panic!("{init}: {other:?}"),
                },
                other => panic!("{init}: {other:?}"),
            }
        }
    }

    /// A constant of another type is folded without a decimal: an operation of
    /// one there is refused and not computed as a real.
    #[test]
    fn a_constant_of_an_integer_computes_with_no_decimal() {
        let refused =
            evaluate_scalar_init("toFloat64(0.1) < 1.0 ? 1 : 2", &SceType::Uint8, TEST_SITE)
                .expect_err("a decimal is no value of this fold");
        assert!(
            matches!(refused, GenerateError::ConstNotFoldable { .. }),
            "{refused:?}"
        );
    }

    /// Budget = 3 must reject a 4-iteration fold.
    #[test]
    fn budget_exceeded_rejects_oversized_fold() {
        let fold = FoldBody {
            range_start: 0,
            range_end: 4,
            iter_var: "i".into(),
            elem_type: SceType::Uint16,
            body: vec![],
            yield_expr: "i".into(),
            yield_spelling: None,
        };
        let mut budget = Budget::new(3);
        let err = evaluate_fold(&fold, &mut budget, TEST_SITE).unwrap_err();
        assert!(
            matches!(
                err,
                GenerateError::ConstFoldBudgetExceeded { budget: 3, .. }
            ),
            "budget-exceeded error must surface; got {err:?}"
        );
    }

    /// Return / Call statements inside a fold body must be rejected.
    #[test]
    fn fold_body_rejects_return_and_call() {
        let make_fold = |stmt: AlgorithmStmt| FoldBody {
            range_start: 0,
            range_end: 1,
            iter_var: "i".into(),
            elem_type: SceType::Uint16,
            body: vec![stmt],
            yield_expr: "i".into(),
            yield_spelling: None,
        };

        let mut budget = Budget::default();
        let ret_err = evaluate_fold(
            &make_fold(AlgorithmStmt::Return {
                expr: Some("0".into()),
                expr_spelling: None,
            }),
            &mut budget,
            TEST_SITE,
        )
        .unwrap_err();
        assert!(
            matches!(
                ret_err,
                GenerateError::ConstNotFoldable { ref detail, .. } if detail.contains("<sce:return>")
            ),
            "return inside fold must be rejected; got {ret_err:?}"
        );

        let mut budget = Budget::default();
        let call_err = evaluate_fold(
            &make_fold(AlgorithmStmt::Call {
                target: "other".into(),
                target_spelling: None,
                args: vec![],
                args_spelling: None,
            }),
            &mut budget,
            TEST_SITE,
        )
        .unwrap_err();
        assert!(
            matches!(
                call_err,
                GenerateError::ConstNotFoldable { ref detail, .. } if detail.contains("<sce:call")
            ),
            "call inside fold must be rejected; got {call_err:?}"
        );
    }

    /// A union local inside a fold body is refused by name: a fold computes the
    /// scalar elements of a build-time array (docs/adr/0092, Landing order
    /// step 5).
    #[test]
    fn fold_body_rejects_a_union_local() {
        let fold = FoldBody {
            range_start: 0,
            range_end: 1,
            iter_var: "i".into(),
            elem_type: SceType::Uint16,
            body: vec![AlgorithmStmt::UnionVar {
                name: "when".into(),
                name_spelling: None,
                alias: "DateExpression".into(),
                type_spelling: None,
                fields: Vec::new(),
            }],
            yield_expr: "i".into(),
            yield_spelling: None,
        };
        let mut budget = Budget::default();
        let err = evaluate_fold(&fold, &mut budget, TEST_SITE).unwrap_err();
        assert!(
            matches!(
                err,
                GenerateError::ConstNotFoldable { ref detail, .. }
                    if detail.contains("union:DateExpression")
            ),
            "a union local inside a fold must be refused; got {err:?}"
        );
    }

    /// While loops must terminate within their declared max-iter.
    #[test]
    fn while_max_iter_enforced() {
        let fold = FoldBody {
            range_start: 0,
            range_end: 1,
            iter_var: "i".into(),
            elem_type: SceType::Uint16,
            body: vec![AlgorithmStmt::While {
                cond: "i === i".into(), // always true
                cond_spelling: None,
                max_iter: crate::forge::iteration_bound::IterationBound::of(4),
                body: vec![],
            }],
            yield_expr: "i".into(),
            yield_spelling: None,
        };
        let mut budget = Budget::default();
        let err = evaluate_fold(&fold, &mut budget, TEST_SITE).unwrap_err();
        assert!(
            matches!(
                err,
                GenerateError::ConstNotFoldable { ref detail, .. } if detail.contains("max-iter")
            ),
            "while max-iter must be enforced; got {err:?}"
        );
    }

    /// Scalar init evaluator coerces hex literals to the declared
    /// scalar type, mirroring the typed-Var path.
    #[test]
    fn scalar_init_evaluates_hex_to_u16() {
        let v = evaluate_scalar_init("0xFFFF", &SceType::Uint16, TEST_SITE).unwrap();
        assert_eq!(v, ConstValue::U16(0xFFFF));
    }

    /// A one-local fold over `0..end` of `elem` elements, the local holding
    /// `init` and the element yielding it.
    fn fold_of(elem: SceType, end: u32, init: &str) -> FoldBody {
        FoldBody {
            range_start: 0,
            range_end: end,
            iter_var: "i".into(),
            elem_type: elem.clone(),
            body: vec![AlgorithmStmt::Var {
                name: "x".into(),
                name_spelling: None,
                sce_type: crate::forge::model::AlgorithmValueType::of_scalar(elem),
                init: Some(init.into()),
                type_spelling: None,
                init_spelling: None,
                capacity_spelling: None,
            }],
            yield_expr: "x".into(),
            yield_spelling: None,
        }
    }

    /// The integer failure `fold` is refused with, as (operation, hazard,
    /// type, observed).
    fn integer_failure(fold: &FoldBody) -> (String, String, String, String) {
        match evaluate_fold(fold, &mut Budget::default(), TEST_SITE) {
            Err(GenerateError::ConstIntegerFailure {
                operation,
                hazard,
                ty,
                observed,
                ..
            }) => (operation, hazard.described().into(), ty.into(), observed),
            other => panic!("expected an integer failure, got {other:?}"),
        }
    }

    fn failure(
        operation: &str,
        hazard: &str,
        ty: &str,
        observed: &str,
    ) -> (String, String, String, String) {
        (operation.into(), hazard.into(), ty.into(), observed.into())
    }

    /// SCE_FORGE.md §3.4.1 at build time: an operation that leaves its width
    /// is refused where the runtime would refuse it, not wrapped into the
    /// table — at the operation as written, with the operands the fold met.
    #[test]
    fn an_operation_that_overflows_its_width_refuses_the_fold() {
        assert_eq!(
            integer_failure(&fold_of(SceType::Uint8, 256, "(i + 1) & 0xFF")),
            failure("(i + 1)", "overflow", "uint8", "255 + 1")
        );
        assert_eq!(
            integer_failure(&fold_of(SceType::Int8, 1, "i - 100 - 100")),
            failure("i - 100 - 100", "overflow", "int8", "-100 - 100")
        );
        assert_eq!(
            integer_failure(&fold_of(SceType::Int16, 1, "-(i - 32767 - 1)")),
            failure("-(i - 32767 - 1)", "overflow", "int16", "-(-32768)")
        );
    }

    #[test]
    fn a_division_the_contract_names_refuses_the_fold() {
        assert_eq!(
            integer_failure(&fold_of(SceType::Uint16, 1, "7 % i")),
            failure("7 % i", "divide by zero", "uint16", "7 % 0")
        );
        assert_eq!(
            integer_failure(&fold_of(SceType::Int8, 1, "(i - 127 - 1) / (i - 1)")),
            failure(
                "(i - 127 - 1) / (i - 1)",
                "divide the minimum by -1",
                "int8",
                "-128 / -1"
            )
        );
    }

    /// Bitwise operations and shifts wrap at the operation's width — the
    /// rule that keeps a CRC table's shifted-out bits out of its elements.
    #[test]
    fn a_shift_wraps_at_its_width() {
        let out = evaluate_fold(
            &fold_of(SceType::Uint8, 256, "(i << 1) >> 1"),
            &mut Budget::default(),
            TEST_SITE,
        )
        .unwrap();
        assert_eq!(
            out[0x81],
            ConstValue::U8(0x01),
            "the top bit is shifted out"
        );
        let out = evaluate_fold(
            &fold_of(SceType::Int8, 1, "(i - 1) >>> 4"),
            &mut Budget::default(),
            TEST_SITE,
        )
        .unwrap();
        assert_eq!(
            out,
            vec![ConstValue::I8(0x0F)],
            "`>>>` shifts the width's bits"
        );
    }

    /// A shift by a count at or past its width is its exact result reduced to
    /// the width (SCE_FORGE.md §3.4.1, "The width of a shift"): 0, or -1 for a
    /// `>>` of a negative value, as every backend computes it at runtime.
    #[test]
    fn a_count_past_the_width_folds_to_the_reduced_exact_result() {
        let fold = |elem: SceType, init: &str| {
            evaluate_fold(&fold_of(elem, 10, init), &mut Budget::default(), TEST_SITE)
                .unwrap_or_else(|e| panic!("{init} folds: {e:?}"))
        };
        assert_eq!(
            fold(SceType::Uint8, "255 << i"),
            [255, 254, 252, 248, 240, 224, 192, 128, 0, 0]
                .map(ConstValue::U8)
                .to_vec()
        );
        assert_eq!(
            fold(SceType::Int8, "-128 >> i"),
            [-128, -64, -32, -16, -8, -4, -2, -1, -1, -1]
                .map(ConstValue::I8)
                .to_vec()
        );
        assert_eq!(
            fold(SceType::Int8, "-128 >>> i"),
            [-128, 64, 32, 16, 8, 4, 2, 1, 0, 0]
                .map(ConstValue::I8)
                .to_vec()
        );
    }

    /// A shift by a count below 0 has no exact result: the fold is refused at
    /// the shift, naming the count it met, where the runtime fails it
    /// `out-of-range`.
    #[test]
    fn a_shift_by_a_count_below_zero_refuses_the_fold() {
        assert_eq!(
            integer_failure(&fold_of(SceType::Int8, 1, "1 << (i - 1)")),
            failure(
                "1 << (i - 1)",
                "shift by a count below 0",
                "int8",
                "1 << -1"
            )
        );
    }

    /// A shift of a literal takes the width of the place its value is stored
    /// in (SCE_FORGE.md §3.4.1, "The width of a shift"), and wraps there as it
    /// does at runtime: in a `uint64`, `(1 << 63) << i` loses its bit from
    /// `i = 1`, where a fold that left the literal untyped computed `2^64`
    /// exactly and shifted it back down.
    #[test]
    fn a_shifted_literal_wraps_at_the_width_of_its_place() {
        let out = evaluate_fold(
            &fold_of(SceType::Uint64, 4, "((1 << 63) << i) >> 63"),
            &mut Budget::default(),
            TEST_SITE,
        )
        .unwrap();
        assert_eq!(
            out,
            vec![
                ConstValue::U64(1),
                ConstValue::U64(0),
                ConstValue::U64(0),
                ConstValue::U64(0)
            ]
        );
    }

    /// A wrapping or saturating operation folds to its definition
    /// (docs/adr/0063, section 6): Knuth's multiplicative hash, `i ×
    /// 2654435761` modulo 2^32, is a table no checked product can build.
    #[test]
    fn a_total_operation_folds_to_its_reduced_exact_result() {
        let out = evaluate_fold(
            &fold_of(SceType::Uint32, 4, "wrappingMul(i, 2654435761)"),
            &mut Budget::default(),
            TEST_SITE,
        )
        .unwrap();
        let expected: Vec<ConstValue> = (0u32..4)
            .map(|i| ConstValue::U32(i.wrapping_mul(2_654_435_761)))
            .collect();
        assert_eq!(out, expected);
        let out = evaluate_fold(
            &fold_of(SceType::Int8, 3, "saturatingSub(-127, i)"),
            &mut Budget::default(),
            TEST_SITE,
        )
        .unwrap();
        assert_eq!(
            out,
            vec![
                ConstValue::I8(-127),
                ConstValue::I8(-128),
                ConstValue::I8(-128)
            ]
        );
    }

    /// `max` and `min` fold to the greater and the lesser of their operands,
    /// at the operation's type (SCE_FORGE.md §3.4.2).
    #[test]
    fn a_lattice_operation_folds_to_one_of_its_operands() {
        let out = evaluate_fold(
            &fold_of(SceType::Uint8, 4, "max(i, 2)"),
            &mut Budget::default(),
            TEST_SITE,
        )
        .unwrap();
        assert_eq!(
            out,
            vec![
                ConstValue::U8(2),
                ConstValue::U8(2),
                ConstValue::U8(2),
                ConstValue::U8(3)
            ]
        );
        let out = evaluate_fold(
            &fold_of(SceType::Int8, 3, "min(i, 1)"),
            &mut Budget::default(),
            TEST_SITE,
        )
        .unwrap();
        assert_eq!(
            out,
            vec![ConstValue::I8(0), ConstValue::I8(1), ConstValue::I8(1)]
        );
    }

    /// The typing rules hold in a fold as everywhere: an operation of two
    /// widths, or of literals alone, is refused rather than folded.
    #[test]
    fn an_ill_typed_total_operation_is_not_folded() {
        for init in ["wrappingAdd(200, 100)", "saturatingNeg(i)", "max(200, 100)"] {
            match evaluate_fold(
                &fold_of(SceType::Uint8, 1, init),
                &mut Budget::default(),
                TEST_SITE,
            ) {
                Err(GenerateError::ConstNotFoldable { detail, .. }) => {
                    assert!(detail.contains("where"), "{init}: {detail}")
                }
                other => panic!("{init}: expected a refusal, got {other:?}"),
            }
        }
    }

    /// Nothing a slot cannot hold is truncated into it: not a stored value,
    /// and not the iter variable the range walks past its type.
    #[test]
    fn a_value_its_slot_cannot_hold_is_refused_not_truncated() {
        match evaluate_scalar_init("300", &SceType::Uint8, TEST_SITE) {
            Err(GenerateError::ConstIntegerFailure {
                operation,
                hazard,
                ty,
                observed,
                ..
            }) => assert_eq!(
                (operation, hazard.described().into(), ty.into(), observed),
                failure("300", "overflow", "uint8", "300")
            ),
            other => panic!("expected an integer failure, got {other:?}"),
        }
        assert_eq!(
            integer_failure(&fold_of(SceType::Uint8, 300, "i")),
            failure("i", "overflow", "uint8", "256")
        );
    }

    /// Per-language array-literal serialisation.
    #[test]
    fn serialize_decimal_integers() {
        use crate::language::Language;
        let body = serialize_array_literal_body(
            &[
                ConstValue::U16(0),
                ConstValue::U16(2),
                ConstValue::U16(0x1021),
            ],
            Language::Rust,
        );
        assert_eq!(body, "0, 2, 4129");
        let cpp_body = serialize_array_literal_body(&[ConstValue::U16(0xFFFF)], Language::Cpp);
        assert_eq!(cpp_body, "65535");
    }

    /// A table element past `i64::MAX`, and `i64::MIN`, are spelled the way
    /// each backend reads them — the same spellings an expression's literal
    /// takes — while a value just inside `Long` stands as it was.
    #[test]
    fn a_table_element_past_long_is_spelled_as_each_backend_reads_it() {
        use crate::language::Language;
        let values = [
            ConstValue::U64(u64::MAX),
            ConstValue::I64(i64::MIN),
            ConstValue::U64(i64::MAX as u64),
            ConstValue::I64(i64::MIN + 1),
        ];
        let expected = [
            (
                Language::C11,
                "18446744073709551615ULL, (-9223372036854775807LL - 1), \
                 9223372036854775807, -9223372036854775807",
            ),
            (
                Language::Cpp,
                "18446744073709551615ULL, (-9223372036854775807LL - 1), \
                 9223372036854775807, -9223372036854775807",
            ),
            (
                Language::Kotlin,
                "18446744073709551615uL, Long.MIN_VALUE, \
                 9223372036854775807uL, -9223372036854775807L",
            ),
            (
                Language::Rust,
                "18446744073709551615, -9223372036854775808, \
                 9223372036854775807, -9223372036854775807",
            ),
            (
                Language::Go,
                "18446744073709551615, -9223372036854775808, \
                 9223372036854775807, -9223372036854775807",
            ),
            (
                Language::Python,
                "18446744073709551615, -9223372036854775808, \
                 9223372036854775807, -9223372036854775807",
            ),
        ];
        for (lang, body) in expected {
            assert_eq!(
                serialize_array_literal_body(&values, lang),
                body,
                "{lang:?}"
            );
        }
    }
}
