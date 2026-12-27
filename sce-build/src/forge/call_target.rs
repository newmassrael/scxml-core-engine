// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! What the `target` of an `<sce:call>` of an algorithm's body names: an algorithm the document
//! imports, or a method of an imported bounded collection that reads. The judges of a body ask it
//! before anything of the call ([`crate::forge::algorithm_judgement`]), and the lowering of the
//! call reads the answer.

use crate::forge::error::ForgeError;
use crate::forge::expr;
use crate::forge::expression_site::ExpressionSite;
use crate::forge::import_context::ImportContext;

/// What an `<sce:call target>` reaches.
pub enum CallTarget<'a> {
    /// An imported algorithm, named by its alias or as `alias.<its name>`.
    Algorithm(&'a ImportContext),
    /// One of a bounded collection's read-only methods, with the number of
    /// arguments it takes.
    CollectionMethod {
        imp: &'a ImportContext,
        method: &'a str,
        arity: usize,
    },
}

impl CallTarget<'_> {
    /// How many arguments the call takes.
    pub fn arity(&self) -> usize {
        match self {
            Self::Algorithm(imp) => imp.algorithm_arity(),
            Self::CollectionMethod { arity, .. } => *arity,
        }
    }

    /// What argument `i` lands in: an imported algorithm's declared
    /// parameter, which a value of another kind is refused; a collection
    /// method's argument declares no type the pipeline can name.
    pub fn parameter(&self, i: usize) -> expr::Expected {
        use crate::forge::types::InferredType;
        match self {
            Self::Algorithm(imp) => match &imp.record_slots {
                Some(slots) => slots
                    .params
                    .get(i)
                    .map_or(expr::Expected::Hint(InferredType::Unknown), |slot| {
                        expr::Expected::Slot(slot.inferred())
                    }),
                None => imp
                    .param_types
                    .get(i)
                    .map_or(expr::Expected::Hint(InferredType::Unknown), |ty| {
                        expr::Expected::Slot(InferredType::from_sce_type(ty))
                    }),
            },
            Self::CollectionMethod { .. } => expr::Expected::Hint(InferredType::Unknown),
        }
    }

    /// The union argument `i` is handed to whole, when the call reaches an
    /// imported algorithm whose parameter `i` takes one (docs/adr/0092,
    /// "Decided while handing a union from one algorithm to another").
    pub fn union_parameter(&self, i: usize) -> Option<&crate::forge::types::UnionParam> {
        match self {
            Self::Algorithm(imp) => imp.record_slots.as_ref()?.params.get(i)?.union(),
            Self::CollectionMethod { .. } => None,
        }
    }

    /// The list argument `i` is lent to, when the call reaches an imported
    /// algorithm whose parameter `i` takes one
    /// ([`crate::forge::types::FuncSig::lists`]).
    pub fn list_parameter(&self, i: usize) -> Option<&crate::forge::types::ListParam> {
        match self {
            Self::Algorithm(imp) => imp.record_slots.as_ref()?.params.get(i)?.list(),
            Self::CollectionMethod { .. } => None,
        }
    }
}

/// A bounded collection's read-only methods and how many arguments each
/// takes — what an algorithm body may call on one.
const COLLECTION_READ_METHODS: &[(&str, usize)] = &[
    ("capacity", 0),
    ("find_by_index", 1),
    ("get", 1),
    ("get_by_slot", 1),
    ("len", 0),
];

/// A bounded collection's methods that change it — refused in an algorithm
/// body, which is pure (RFC §synth-5-A).
const COLLECTION_MUTATING_METHODS: &[&str] = &["insert", "remove"];

/// Whether `target` names something the document can call
/// ([`named_call_target`]), asked before anything of the call is
/// ([`crate::forge::algorithm_names`]).
pub fn judge_call_target(
    target: &str,
    site: &ExpressionSite<'_>,
    imports: &[ImportContext],
) -> Result<(), ForgeError> {
    named_call_target(target, site, imports).map(|_| ())
}

/// What `target` names, or its refusal placed at the part that names
/// nothing: the whole of a bare target, the alias or the method of
/// `alias.method`.
pub fn named_call_target<'a>(
    target: &'a str,
    site: &ExpressionSite<'_>,
    imports: &'a [ImportContext],
) -> Result<CallTarget<'a>, ForgeError> {
    use crate::forge::error::{CallReach, ValidationError};
    // Ranges index the target trimmed — the frame `ExpressionSite` places in.
    let trimmed = target.trim();
    let Some((alias, method)) = trimmed.split_once('.') else {
        if let Some(imp) = imports
            .iter()
            .find(|i| i.alias == trimmed && i.is_callable_algorithm())
        {
            return Ok(CallTarget::Algorithm(imp));
        }
        let mut candidates: Vec<String> = imports
            .iter()
            .filter(|i| i.is_callable_algorithm())
            .map(|i| i.alias.clone())
            .collect();
        candidates.sort();
        let refusal: ForgeError = ValidationError::AlgorithmCallTargetUnknown {
            target: target.to_string(),
            alias: trimmed.to_string(),
            reach: CallReach::Algorithm,
            candidates,
        }
        .into();
        return Err(site.locate(Some(0..trimmed.len())).place(refusal));
    };
    let Some(imp) = imports.iter().find(|i| i.alias == alias) else {
        let mut candidates: Vec<String> = imports.iter().map(|i| i.alias.clone()).collect();
        candidates.sort();
        let refusal: ForgeError = ValidationError::AlgorithmCallTargetUnknown {
            target: target.to_string(),
            alias: alias.to_string(),
            reach: CallReach::Import,
            candidates,
        }
        .into();
        return Err(site.locate(Some(0..alias.len())).place(refusal));
    };
    let method_at = site.locate(Some(alias.len() + 1..trimmed.len()));
    let method_unknown = |candidates: Vec<String>| -> ForgeError {
        method_at.place(
            ValidationError::AlgorithmCallTargetMethodUnknown {
                target: target.to_string(),
                alias: alias.to_string(),
                method: method.to_string(),
                kind: imp.kind.clone(),
                candidates,
            }
            .into(),
        )
    };
    match imp.kind.as_str() {
        "bounded-collection" => {
            if COLLECTION_MUTATING_METHODS.contains(&method) {
                let refusal: ForgeError = ValidationError::AlgorithmBcMutationForbidden {
                    target: target.to_string(),
                    method: method.to_string(),
                }
                .into();
                return Err(method_at.place(refusal));
            }
            match COLLECTION_READ_METHODS
                .iter()
                .find(|(name, _)| *name == method)
            {
                Some(&(_, arity)) => Ok(CallTarget::CollectionMethod { imp, method, arity }),
                None => Err(method_unknown(
                    COLLECTION_READ_METHODS
                        .iter()
                        .map(|(name, _)| (*name).to_string())
                        .collect(),
                )),
            }
        }
        // An imported algorithm defines one callable, its own declared name.
        "algorithm" if imp.is_callable_algorithm() && method == imp.document_name => {
            Ok(CallTarget::Algorithm(imp))
        }
        "algorithm" => Err(method_unknown(vec![imp.document_name.clone()])),
        // No other kind defines a callable an algorithm body may reach.
        _ => Err(method_unknown(Vec::new())),
    }
}
