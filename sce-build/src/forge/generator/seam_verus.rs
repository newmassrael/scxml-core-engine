// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The Verus specification of an implementation of a pure seam
//! (docs/adr/0170, D4, and the amendment in order step 7), generated from the
//! seam's document by `forge/rust/seam_verus.rs.jinja2`.
//!
//! A pure seam has no abstract state, no init and no world, so each of its
//! operations is a function of its arguments and its contract a
//! precondition and a postcondition over the arguments and the result. Verus
//! proves such a function against such a contract deductively, for every
//! argument and with no bound (Hoare, "An axiomatic basis for computer
//! programming", 1969); the Kani harness proves the same contract of the same
//! body by bounded model checking. One contract text has both checkers.
//!
//! The specification is a crate root Verus reads alone: one function per
//! operation, its `requires` and its `ensures` the seam's clauses in Verus's
//! dialect (`seam_contract`), its body the operation's block as the
//! implementation's file writes it, each parameter bound first to the
//! pattern the implementation binds it by. The judge (`formal::seam_verus`)
//! reads the blocks from the file; this module writes them in and writes no
//! code of its own. A seam of a type other than the truth values and the
//! fixed-width integers is refused by name.

use std::collections::{BTreeMap, BTreeSet};

use super::seam_contract::{param_shapes, Reading, Shape, Translator, VERUS_QUOT, VERUS_REM};
use super::seam_interface::{refused, snake, RustNames, Scope};
use super::*;
use crate::forge::contract::RESULT;
use crate::generator::Language;

/// One operation of an implementation of a pure seam, as its file writes it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VerusOperation {
    /// The pattern the implementation binds each parameter by, after its
    /// receiver and its world, in the order the seam declares them.
    pub patterns: Vec<String>,
    /// The operation's block, as the implementation's file writes it.
    pub block: String,
}

/// The implementation a specification is written for (docs/adr/0170, the
/// amendment in order step 7).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VerusTarget {
    /// The implementing type, as the manifest names it.
    pub body: String,
    /// Each operation, by the name of its method.
    pub operations: BTreeMap<String, VerusOperation>,
}

/// The words Verus's syntax takes beside Rust's: a name the specification
/// writes that meets one is refused, as a word Rust reserves is.
const VERUS_WORDS: &[&str] = &[
    "assert",
    "by",
    "choose",
    "closed",
    "decreases",
    "ensures",
    "exec",
    "exists",
    "forall",
    "ghost",
    "has",
    "implies",
    "int",
    "invariant",
    "is",
    "nat",
    "open",
    "opens_invariants",
    "proof",
    "recommends",
    "requires",
    "returns",
    "spec",
    "tracked",
    "uninterp",
    "via",
    "when",
];

/// Hold each word of Verus's syntax in `scope`.
fn hold_verus_words(scope: &mut Scope<'_>) {
    for word in VERUS_WORDS {
        scope.hold(word, format!("`{word}`, a word Verus's syntax takes"));
    }
}

/// What a value of `shape` is, as a refusal names it.
fn kind(shape: &Shape) -> &'static str {
    match shape {
        Shape::Bool => "a truth value",
        Shape::Int => "an integer",
        Shape::Enum => "an enumeration",
        Shape::Bytes => "a byte string",
        Shape::Text => "a text",
        Shape::List(_) => "a fixed array",
        Shape::Sequence(_) => "a list",
        Shape::Optional(_) => "a value that may be absent",
        Shape::Handle => "a handle",
        Shape::Record(_) => "a record",
    }
}

/// The Rust type of a value of `ty` in the specification, `what`: a truth
/// value or a fixed-width integer, as the seam's interface spells it.
fn spec_type(
    m: &SeamModel,
    l: &LangCtx,
    names: &RustNames,
    ty: &SeamType,
    what: &str,
) -> Result<String, ForgeError> {
    // A record is read from the seam's imports, which the specification does
    // not read: refused before its shape is asked.
    if ty.record_alias().is_some() {
        return Err(refused(
            m,
            format!(
                "{what} is a record, and a pure seam's Verus specification holds the truth values \
                 and the fixed-width integers alone"
            ),
        ));
    }
    match Shape::of(ty) {
        Shape::Bool | Shape::Int => Ok(names.slot(l, ty)),
        other => Err(refused(
            m,
            format!(
                "{what} is {}, and a pure seam's Verus specification holds the truth values \
                 and the fixed-width integers alone",
                kind(&other)
            ),
        )),
    }
}

/// The Verus specification of `target`, an implementation of the pure seam
/// `m` (the module comment).
pub(super) fn render_seam_verus_rust(
    env: &minijinja::Environment,
    m: &SeamModel,
    imports: &[ImportContext],
    target: &VerusTarget,
) -> Result<String, ForgeError> {
    if !m.is_pure() {
        return Err(refused(
            m,
            "a Verus specification is written of a pure seam alone, one of no abstract state, \
             no init and no world (docs/adr/0170, D4)"
                .to_string(),
        ));
    }
    let l = LangCtx::new(Language::Rust, imports);
    let names = RustNames::of(m);
    let no_enumerations = BTreeSet::new();
    let translator = Translator::verus(m, &l, &no_enumerations);
    let no_fields = BTreeMap::new();

    // The module's names: the specification's own, and one function per
    // operation.
    let mut module = Scope::new(m, Language::Rust);
    hold_verus_words(&mut module);
    module.take(VERUS_QUOT, "the specification's quotient".to_string())?;
    module.take(VERUS_REM, "the specification's remainder".to_string())?;

    let mut operations = Vec::with_capacity(m.operations.len());
    for op in &m.operations {
        let ident = snake(&op.name);
        let what = format!("the operation `{}`", op.name);
        module.take(&ident, format!("the function of {what}"))?;
        let mut scope = Scope::new(m, Language::Rust);
        hold_verus_words(&mut scope);
        scope.hold(RESULT, "the operation's result".to_string());
        let shapes = param_shapes(&op.params, &mut scope, &what)?;
        let params = op
            .params
            .iter()
            .map(|p| {
                Ok(serde_json::json!({
                    "ident": snake(&p.name),
                    "ty": spec_type(
                        m,
                        &l,
                        &names,
                        &p.sce_type,
                        &format!("the parameter `{}` of {what}", p.name),
                    )?,
                }))
            })
            .collect::<Result<Vec<_>, ForgeError>>()?;
        let result = op
            .result
            .as_ref()
            .map(|ty| spec_type(m, &l, &names, ty, &format!("the result of {what}")))
            .transpose()?;
        let pre = Reading::at_the_call(shapes.clone(), None, &no_fields);
        let post = Reading::at_the_call(shapes, op.result.as_ref().map(Shape::of), &no_fields);
        let requires = op
            .requires
            .iter()
            .map(|clause| translator.condition(clause, &pre))
            .collect::<Result<Vec<_>, ForgeError>>()?;
        let ensures = op
            .ensures
            .iter()
            .map(|clause| translator.condition(clause, &post))
            .collect::<Result<Vec<_>, ForgeError>>()?;
        let Some(given) = target.operations.get(&ident) else {
            return Err(refused(
                m,
                format!(
                    "{what}: `{}` gives no method `{ident}` to verify",
                    target.body
                ),
            ));
        };
        if given.patterns.len() != op.params.len() {
            return Err(refused(
                m,
                format!(
                    "{what}: `{}` binds {} parameters after its world, and the seam declares {}",
                    target.body,
                    given.patterns.len(),
                    op.params.len()
                ),
            ));
        }
        let bindings: Vec<serde_json::Value> = given
            .patterns
            .iter()
            .zip(&op.params)
            .map(|(pattern, p)| {
                serde_json::json!({
                    "pattern": pattern,
                    "ident": snake(&p.name),
                })
            })
            .collect();
        operations.push(serde_json::json!({
            "name": op.name,
            "ident": ident,
            "params": params,
            "result": result,
            "requires": requires,
            "ensures": ensures,
            "bindings": bindings,
            "block": given.block,
        }));
    }

    let mut ctx = l.base_context(&m.name);
    ctx.insert("seam_name".into(), m.name.clone().into());
    ctx.insert("body_type".into(), target.body.clone().into());
    ctx.insert("quot".into(), VERUS_QUOT.into());
    ctx.insert("rem".into(), VERUS_REM.into());
    ctx.insert("operations".into(), serde_json::json!(operations));
    l.render(env, "seam_verus", ctx)
}
