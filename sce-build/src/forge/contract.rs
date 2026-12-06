// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A contract's condition (docs/adr/0115, D10; docs/adr/0170, D1 and its
//! amendment of order step 2): a `<sce:require cond>` or an `<sce:ensure
//! cond>` of a seam's operation, its init or a world call, or an algorithm's
//! `<sce:ensure>`, read as an expression of the one expression language and
//! typed by its one checker in the scope its place gives it.
//!
//! The language is extended here by one form and narrowed by two rules, and by
//! nothing else, so a contract is read the way every other expression is:
//!
//! - `old(e)` is the value of `e` when the call was made (Meyer, the `old` of
//!   a postcondition; JML's `\old`): admitted in a postcondition alone, of one
//!   argument, never nested and never of `result`. Before the checker reads
//!   the condition it is replaced by its argument, which is typed as the value
//!   it names; the reader of the condition before and after the call (the
//!   contract module, the harness) keeps the difference itself.
//! - In a seam's contract a byte string is a value a contract only copies,
//!   slices and compares, so a text or byte string constant and the reading
//!   of one byte (`b[i]`) are refused (data independence, Wolper, POPL 1986).
//!
//! A condition is a truth value and no value of an enumeration, as every
//! condition of the language is ([`crate::forge::static_enum`]). The generated
//! code executes no contract: a condition is typed where the document is read
//! and judged by the checks that read contracts.

use std::collections::BTreeSet;

use crate::forge::error::{ExprError, ForgeError, ValidationError};
use crate::forge::expr::{self, parse_to_ast, Expected, ExprKind, Refusal, TypedExpr};
use crate::forge::expression_site::ExpressionSite;
use crate::forge::generator::{AlgorithmTypes, ImportContext};
use crate::forge::model::{AlgorithmModel, AlgorithmParam, AlgorithmSignature, ContractClause};
use crate::forge::seam::WORLD;
use crate::forge::static_enum::{self, EnumReading, Held};
use crate::forge::types::{InferredType, TypeCtx};

/// The name a postcondition reads the value of an expression before the call
/// by: `old(e)`.
pub const OLD: &str = "old";

/// The name a postcondition reads the value the call answers by.
pub const RESULT: &str = "result";

/// Where a clause stands: before the call, or after it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Place {
    /// `<sce:require>`: read before the call, of the values the call is
    /// made with.
    Precondition,
    /// `<sce:ensure>`: read after the call, of `result` and the values after
    /// it, and of the values before it through `old(e)`.
    Postcondition,
}

/// Whose contract a clause is: a seam's, whose byte strings a checker explores
/// over a small domain, or an algorithm's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Form {
    Seam,
    Algorithm,
}

/// Judge `clause`, standing at `place` in a contract of `form`, against
/// `ctx`, the scope its place gives it, and `reading`, the enumerations its
/// names hold. The refusal is placed at the token it names.
pub(crate) fn judge(
    clause: &ContractClause,
    place: Place,
    form: Form,
    ctx: &TypeCtx<'_>,
    reading: &EnumReading<'_>,
) -> Result<(), ForgeError> {
    judged(&clause.cond, place, form, ctx, reading).map_err(|refusal| {
        ExpressionSite::new(&clause.cond, clause.cond_spelling.as_ref()).place(refusal)
    })
}

fn judged(
    cond: &str,
    place: Place,
    form: Form,
    ctx: &TypeCtx<'_>,
    reading: &EnumReading<'_>,
) -> Result<(), Refusal> {
    let mut ast = parse_to_ast(cond)?;
    if form == Form::Seam {
        refuse_constants(&ast)?;
    }
    lower_old(&mut ast, place)?;
    let ast = expr::judged_tree(ast, ctx, Expected::Slot(InferredType::Bool), cond)?;
    if form == Form::Seam {
        refuse_byte_reads(&ast)?;
    }
    match static_enum::tree_held(&ast, ctx, reading)? {
        Held::Neither => Ok(()),
        Held::Enum(_) | Held::Optional(_) | Held::Null => Err(refuse(
            &ast,
            "a condition that is no truth value: a contract's condition is a truth value",
        )),
    }
}

/// A refusal placed on `node` (`expression/unsupported-construct`).
fn refuse(node: &TypedExpr, what: &str) -> Refusal {
    refuse_at(node.span.clone(), what)
}

/// A refusal placed at `span` (`expression/unsupported-construct`).
fn refuse_at(span: Option<std::ops::Range<usize>>, what: &str) -> Refusal {
    ExprError::UnsupportedConstruct {
        construct: what.to_string(),
        observed: None,
    }
    .at(span)
}

/// What a walk of a condition's fields ([`fields_in`]) does at `old(e)`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum AtOld {
    /// It passes `old(e)` by: the frame condition, which asks what a
    /// postcondition names after the call.
    Passed,
    /// It reads the fields of `e` as it reads every other term's: what
    /// decides whether a clause reads only the call's parameters and result.
    Entered,
}

/// The fields a condition names (docs/adr/0170, D1, the frame condition):
/// each name of `fields` it reads bare that no parameter of `params` shadows,
/// into `bare`, and each `world.<path>`, into `world` by its path below
/// `world`: `sent` for `world.sent`, and `link.open` and `link.world.sent`
/// for the state of the seam below imported as `link` (the amendment for the
/// first seam written above another, item 2). A path names every field below
/// it. A variant of an enumeration (`<alias>.<variant>`, an alias `is_alias`
/// holds) is no field. Inside `old` it names what `at_old` says: nothing
/// where the frame condition asks ([`AtOld::Passed`]), what it reads
/// elsewhere where a checked caller asks whether a clause reads a field at all
/// ([`AtOld::Entered`]). Each reader of a seam's frame and of the clauses its
/// caller checks, the contract module and the generated units alike, reads
/// them by this one walk.
pub(crate) fn fields_in(
    node: &TypedExpr,
    fields: &BTreeSet<&str>,
    params: &BTreeSet<&str>,
    is_alias: &dyn Fn(&str) -> bool,
    at_old: AtOld,
    bare: &mut BTreeSet<String>,
    world: &mut BTreeSet<String>,
) {
    match &node.kind {
        ExprKind::Call { .. } if at_old == AtOld::Passed && is_old(node) => {}
        ExprKind::Ident(name)
            if fields.contains(name.as_str()) && !params.contains(name.as_str()) =>
        {
            bare.insert(name.clone());
        }
        ExprKind::Member { object, .. } => match crate::forge::expr::dotted_path(node)
            .as_deref()
            .and_then(|path| path.strip_prefix(WORLD)?.strip_prefix('.'))
        {
            Some(path) => {
                world.insert(path.to_string());
            }
            None => match &object.kind {
                ExprKind::Ident(alias) if is_alias(alias) => {}
                _ => fields_in(object, fields, params, is_alias, at_old, bare, world),
            },
        },
        _ => {
            for child in node.children() {
                fields_in(child, fields, params, is_alias, at_old, bare, world);
            }
        }
    }
}

/// Whether the world field at `path` is one of the paths `named` holds, or
/// below one: what the frame condition leaves out of a postcondition that
/// names it ([`fields_in`]).
#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn path_named(named: &BTreeSet<String>, path: &str) -> bool {
    let mut prefix = path;
    loop {
        if named.contains(prefix) {
            return true;
        }
        match prefix.rsplit_once('.') {
            Some((head, _)) => prefix = head,
            None => return false,
        }
    }
}

/// Whether `node` is a call of `old`.
fn is_old(node: &TypedExpr) -> bool {
    matches!(&node.kind, ExprKind::Call { callee, .. }
        if matches!(&callee.kind, ExprKind::Ident(name) if name == OLD))
}

/// Every `old(e)` of `node` replaced by `e`, each held to the rules of
/// `old` (docs/adr/0170, the amendment of order step 2, item 5).
fn lower_old(node: &mut TypedExpr, place: Place) -> Result<(), Refusal> {
    if is_old(node) {
        let span = node.span.clone();
        if place == Place::Precondition {
            return Err(refuse_at(
                span,
                "`old(e)` in a precondition, which is read before the call and so has no \
                 earlier value to name (old is admitted in a postcondition alone)",
            ));
        }
        let ExprKind::Call { args, .. } = &mut node.kind else {
            unreachable!("is_old holds of a call alone");
        };
        if args.len() != 1 {
            return Err(refuse_at(
                span,
                "`old` of other than one argument: write `old(e)`",
            ));
        }
        let argument = args.pop().expect("one argument");
        if let Some(nested) = first(&argument, &is_old) {
            return Err(refuse(
                nested,
                "`old` inside `old`, which names nothing more",
            ));
        }
        if let Some(read) = first(
            &argument,
            &|n: &TypedExpr| matches!(&n.kind, ExprKind::Ident(name) if name == RESULT),
        ) {
            return Err(refuse(
                read,
                "`result` inside `old`: the result has no value before the call",
            ));
        }
        *node = argument;
        return Ok(());
    }
    for child in node.children_mut() {
        lower_old(child, place)?;
    }
    Ok(())
}

/// The first node of `node`, itself included, that `hit` holds of, in
/// document order.
fn first<'n>(node: &'n TypedExpr, hit: &dyn Fn(&TypedExpr) -> bool) -> Option<&'n TypedExpr> {
    if hit(node) {
        return Some(node);
    }
    node.children()
        .into_iter()
        .find_map(|child| first(child, hit))
}

/// Refuse a text or byte string constant in a seam's contract.
fn refuse_constants(node: &TypedExpr) -> Result<(), Refusal> {
    match first(node, &|n: &TypedExpr| {
        matches!(
            n.kind,
            ExprKind::StringLit { .. } | ExprKind::BytesLit { .. }
        )
    }) {
        Some(constant) => Err(refuse(
            constant,
            "a text or byte string constant in a seam's contract: a contract only copies, \
             slices and compares a byte string, so it names none (docs/adr/0170, the amendment \
             of order step 2, item 3)",
        )),
        None => Ok(()),
    }
}

/// Refuse the reading of one byte of a byte string, or of one character of a
/// text, in a seam's contract.
fn refuse_byte_reads(node: &TypedExpr) -> Result<(), Refusal> {
    match first(
        node,
        &|n: &TypedExpr| matches!(&n.kind, ExprKind::Index { object, .. } if matches!(object.ty, InferredType::Bytes | InferredType::Str)),
    ) {
        Some(read) => Err(refuse(
            read,
            "the reading of one byte of a byte string or of a text in a seam's contract: a \
             contract only copies, slices and compares one (docs/adr/0170, the amendment of \
             order step 2, item 3)",
        )),
        None => Ok(()),
    }
}

/// Judge every `<sce:ensure>` of the algorithm `m` (docs/adr/0170, the
/// amendment of order step 2, item 8), in the scope of its parameters and, where
/// it returns a value, of `result`, typed as its return. A parameter named
/// `result` or `old` would be read two ways, and is refused.
pub(crate) fn check_algorithm(
    m: &AlgorithmModel,
    imports: &[ImportContext],
) -> Result<(), ForgeError> {
    if m.signature.ensures.is_empty() {
        return Ok(());
    }
    if let Some(param) = m
        .signature
        .params
        .iter()
        .find(|p| p.name == RESULT || p.name == OLD)
    {
        return Err(ValidationError::AttributeRuleViolated {
            element: format!("<sce:param name=\"{}\">", param.name),
            attr: "name".into(),
            value: param.name.clone(),
            rule: "a name of its own: `result` and `old` are what the algorithm's <sce:ensure> \
                   reads its return and the values before the call by (docs/adr/0170, the \
                   amendment of order step 2, item 8)"
                .into(),
        }
        .into());
    }
    // The scope of a postcondition: the parameters, and the return as one
    // more parameter named `result`, read by the one collector of an
    // algorithm's names.
    let scope = AlgorithmModel {
        name: m.name.clone(),
        signature: AlgorithmSignature {
            params: m
                .signature
                .params
                .iter()
                .cloned()
                .chain(m.signature.return_type.iter().map(|ty| AlgorithmParam {
                    name: RESULT.to_string(),
                    sce_type: ty.clone(),
                    type_spelling: None,
                    inout: false,
                    inout_spelling: None,
                    bound: None,
                }))
                .collect(),
            return_type: None,
            may_fail: false,
            ensures: Vec::new(),
        },
        consts: m.consts.clone(),
        body: Vec::new(),
        test_vectors: Vec::new(),
        source_location: None,
    };
    let types = AlgorithmTypes::collect(&scope, imports)?;
    let mut ctx = types.type_ctx(&scope, imports);
    ctx.reject_unknown_callees = true;
    ctx.reject_unknown_identifiers = true;
    let var_alias = |path: &str| types.enum_at(path).map(str::to_string);
    let calls = |name: &str| static_enum::callee_enums(imports, name);
    let reading = EnumReading {
        var_alias: &var_alias,
        calls: &calls,
    };
    m.signature.ensures.iter().try_for_each(|clause| {
        judge(
            clause,
            Place::Postcondition,
            Form::Algorithm,
            &ctx,
            &reading,
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// docs/adr/0170, D1 and the amendment of order step 6, item 5: the walk
    /// of the frame passes `old(e)` by, and the walk that asks whether a clause
    /// reads a field at all enters it, so a clause that reads the abstract
    /// state or the world only inside `old` names no field of the frame and is
    /// still no clause over the parameters and the result alone. Turns red if
    /// [`AtOld::Entered`] passes `old` by as [`AtOld::Passed`] does.
    #[test]
    fn a_field_read_inside_old_is_read_by_the_clause_and_named_by_no_frame() {
        let tree = parse_to_ast("result === old(holder) && result === old(world.shown)")
            .expect("a condition");
        let fields: BTreeSet<&str> = BTreeSet::from(["holder"]);
        let params: BTreeSet<&str> = BTreeSet::new();
        let walk = |at_old: AtOld| {
            let mut bare = BTreeSet::new();
            let mut world = BTreeSet::new();
            fields_in(
                &tree,
                &fields,
                &params,
                &|_| false,
                at_old,
                &mut bare,
                &mut world,
            );
            (bare, world)
        };
        let (bare, world) = walk(AtOld::Passed);
        assert!(bare.is_empty() && world.is_empty(), "{bare:?} {world:?}");
        let (bare, world) = walk(AtOld::Entered);
        assert_eq!(bare, BTreeSet::from(["holder".to_string()]));
        assert_eq!(world, BTreeSet::from(["shown".to_string()]));
    }
}
