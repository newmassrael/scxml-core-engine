// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The judges of an algorithm's body, in the one order every route that renders a
//! body asks them.

/// The judges of an algorithm's body, run once before any language renders it,
/// so the verdict does not depend on which backend was asked for; `imports` are
/// the algorithm's own, enriched. The one sequence every route that renders a
/// body asks: a backend's (`compile_forge_from_parsed`) and the Interpreter's
/// lowering of an imported algorithm
/// (`forge::static_js_algorithm::judge`).
pub fn judge_algorithm_body(
    m: &crate::forge::model::AlgorithmModel,
    imports: &[crate::forge::import_context::ImportContext],
) -> Result<(), crate::forge::error::ForgeError> {
    // The order a map's type names is a comparison of its key among the
    // algorithm's own imports (docs/adr/0207, D2 and D6): judged where the
    // type is declared, before anything of the body reads the map.
    crate::forge::map_order::check_algorithm(m, imports)?;
    // A call of the decode or the encode of an imported codec: its callee, its
    // argument, the failure it hands the body and the place it stands in
    // (docs/adr/0205, D2 to D4).
    crate::forge::codec_call::check_algorithm(m, imports)?;
    // A call of an imported algorithm that returns a text or a byte string: the
    // place it stands in, its arity and the failure it hands the body
    // (docs/adr/0210, D2 to D5).
    crate::forge::buffer_call::check_algorithm(m, imports)?;
    // Every name the body calls or reads is one the document declares or the
    // expression layer provides (docs/SCE_ACCEPTED_SUBSET.md section 3.4.1),
    // before a rule of any type reads the body and before a backend says what of
    // it that backend does not lower.
    let types = crate::forge::algorithm_types::AlgorithmTypes::collect(m, imports)?;
    crate::forge::algorithm_names::check(&m.body, &types.type_ctx(m, imports), &|target, site| {
        crate::forge::call_target::judge_call_target(target, site, imports)
    })?;
    // A map or a set is returned as the one local the body builds it in
    // (docs/adr/0108, D5).
    check_map_returns(m)?;
    // A value that may be absent is read only where a test proves it present
    // (docs/adr/0055): the narrowing a statechart's judge keeps, over the body,
    // before its operations are judged by the values they read.
    crate::forge::narrowing::check_algorithm(m, imports)?;
    // A graph over the body's own tables and each statement over one: their
    // tables, their expressions, their roots and their results, by the rules a
    // statechart's are judged by (docs/adr/0165, amendment of 2026-12-22).
    crate::forge::algorithm_graph::check_algorithm(m, imports)?;
    // A body that does not end in a `<sce:return>` ends where no path reaches,
    // past a chain of tests that returned on every variant of a value of a
    // closed enum, or it is refused (docs/adr/0092, section 6.1 item 4, and its
    // amendment of 2026-12-14).
    crate::forge::algorithm_end::check_algorithm(m, imports)?;
    // The integer arithmetic contract (SCE_FORGE.md §3.4.1).
    crate::forge::int_ranges::check(m, imports)?;
    // An enum value stands where a value of its enum is declared, and a number
    // never does: the rule a statechart's expressions keep.
    crate::forge::static_enum::check_algorithm(m, imports)?;
    // An optional record stands only where an optional record of its own schema
    // is declared: the identity its type does not carry.
    crate::forge::optional_record_call::check_algorithm(m, imports)?;
    // What the algorithm promises when it returns, typed in the scope of its
    // parameters and its return (docs/adr/0170, D1).
    crate::forge::contract::check_algorithm(m, imports)?;
    // What a call of the algorithm costs at the build's limits, within the
    // budget it declares or the default of a call (docs/adr/0169, D2 item 5),
    // judged last, over the body every judge above admitted.
    crate::forge::cost_term::check(m, imports)
}

/// Refuse a `<sce:return>` of `m`, an algorithm that returns a map or a set,
/// that does not name the one map local its body returns (docs/adr/0108, D5):
/// the map is built where its caller holds it, so every return names the same
/// local, and the first says which. Judged before any route lowers a return,
/// which then holds the name it reads
/// ([`crate::forge::algorithm_types::map_output`]).
fn check_map_returns(
    m: &crate::forge::model::AlgorithmModel,
) -> Result<(), crate::forge::error::ForgeError> {
    use crate::forge::algorithm_types::{each_algorithm_statement, map_locals, map_output};
    let Some(ty) = m
        .signature
        .return_type
        .as_ref()
        .filter(|ty| ty.map_key().is_some())
    else {
        return Ok(());
    };
    let output =
        map_output(m).filter(|output| map_locals(m).iter().any(|(name, _)| name == output));
    let mut wrong = None;
    each_algorithm_statement(&m.body, &mut |s| {
        if let crate::forge::model::AlgorithmStmt::Return {
            expr: Some(expr),
            expr_spelling,
        } = s
        {
            if wrong.is_none() && output != Some(expr.trim()) {
                wrong = Some((expr.as_str(), expr_spelling.as_ref()));
            }
        }
    });
    let Some((value, spelling)) = wrong else {
        return Ok(());
    };
    let at = crate::forge::expression_site::ExpressionSite::new(value, spelling)
        .locate(Some(0..value.trim().len()));
    Err(at.place(
        crate::forge::error::ExprError::UnsupportedConstruct {
            construct: format!(
                "a {} return that is not the map local the body returns, by name",
                ty.as_attr()
            ),
            observed: at.observed(),
        }
        .into(),
    ))
}
