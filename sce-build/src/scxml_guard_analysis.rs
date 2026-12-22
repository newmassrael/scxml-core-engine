// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2025 newmassrael
//
// Statechart guard analysis.
//
// Two rejection codes, both NeutralOrDeterministic:
//
//   * `scxml/always-false-guard` — `<transition cond="...">` whose
//     guard is statically determinable as `false` so the transition
//     can never fire. The validator stops short of full SMT and
//     recognises only structurally trivial cases:
//
//       - The literal `false` (lowercase per W3C SCXML §B
//         ECMAScript convention).
//       - The numeric literal `0`.
//       - `N == M` where both sides parse as decimal numeric
//         literals with differing values.
//       - `N != M` where both sides parse as decimal numeric
//         literals with equal values.
//
//     Language-prefixed conds (`cpp:`, `kotlin:`, `rust:`) stay
//     opaque to the validator — their semantics depend on the host
//     language's evaluator, which the parser cannot inspect.
//
//   * `scxml/shadowed-transition` — a state's transition list
//     contains an unconditional transition followed by a same-event
//     sibling. Per §scxml-5.10 transition selection, the first
//     matching transition in document order wins, so the second is
//     dead. The validator requires literal equality of the `event`
//     attribute between the two transitions — token-prefix superset
//     cases depend on ancestor-priority rules the parser-stage
//     walker cannot disambiguate without running the full selection
//     algorithm, so they are deliberately not flagged.
//
//     In a document written against a feature model (ADR 0057) the
//     earlier transition shadows the later one only where it is
//     present wherever the later one is. A transition placed first
//     under `sce:requires="X"` is how "other behaviour where X is on"
//     is written (ADR 0057 §1, a condition never negates), and the
//     ungated one after it is taken in every variant without X, so it
//     is not dead.
//
// Runs after `scxml_exhaustiveness::validate` so the structural
// guards (initial state resolved, reachability sound, exhaustiveness
// satisfied) fire ahead of the guard-analysis heuristic.

use crate::ecmascript::{BinOp, Expr, ExprKind, LogicalOp, UnaryOp};
use crate::feature_model::Configuration;
use crate::forge::error::{ForgeError, Located};
use crate::model::{SCXMLModel, State, Transition};
use crate::scxml_semantic::ScxmlSemanticError;

/// Reject the document on its first guard-analysis violation — the first
/// of [`findings`], for callers whose result carries one error.
pub fn validate(model: &SCXMLModel, source: &str) -> Result<(), Located<ForgeError>> {
    findings(model, source)
        .into_iter()
        .next()
        .map_or(Ok(()), Err)
}

/// Every guard-analysis violation, state by state in document order: a
/// state's always-false guards first, then its shadowed transitions.
///
/// A transition shadowed by several earlier unconditional siblings is
/// reported once, against the first of them — deleting or guarding the
/// shadowed transition is one repair however many siblings hide it.
pub fn findings(model: &SCXMLModel, source: &str) -> Vec<Located<ForgeError>> {
    let mut out = Vec::new();
    let mut states: Vec<&State> = model.states.values().collect();
    states.sort_by_key(|s| s.document_order);

    for state in states {
        // First-pass: always-false guards.
        for trans in &state.transitions {
            if let Some(cond) = classify_always_false(&trans.cond) {
                // The guard lives on this `<transition>`, so that is
                // the coordinate the record carries and the one
                // §2.1.2 resolves the enclosing anchor from.
                out.push(
                    model.locate(
                        ScxmlSemanticError::AlwaysFalseGuard {
                            state: state.id.clone(),
                            cond,
                        }
                        .into(),
                        trans.source_location.as_ref(),
                        source,
                    ),
                );
            }
        }

        // Second-pass: shadowed transitions. The first unconditional
        // transition seen for each event descriptor wins; any later
        // same-event sibling is dead. `i` ascends, so the first sibling
        // to claim a shadowed `j` is the earliest one that hides it.
        let mut shadowed = vec![false; state.transitions.len()];
        for (i, earlier) in state.transitions.iter().enumerate() {
            if !is_unconditional(&earlier.cond) {
                continue;
            }
            for (j, later) in state.transitions.iter().enumerate().skip(i + 1) {
                if !shadowed[j]
                    && triggers_overlap(earlier, later)
                    && present_wherever(model, later, earlier)
                {
                    shadowed[j] = true;
                    // The shadowed transition, not the shadowing one:
                    // the dead element is what the author deletes or
                    // guards, and the record's position is what a
                    // consumer jumps to.
                    out.push(
                        model.locate(
                            ScxmlSemanticError::ShadowedTransition {
                                state: state.id.clone(),
                                event: later.event.clone(),
                                shadowing_index: i,
                                shadowed_index: j,
                            }
                            .into(),
                            later.source_location.as_ref(),
                            source,
                        ),
                    );
                }
            }
        }
    }

    out
}

/// Whether `earlier` is present in every variant `later` is present in
/// (ADR 0057 §1): only then does it hide `later` in each of them. A
/// document that carries no condition has one variant, which holds both.
///
/// Each term of `later`'s condition in canonical form names the
/// generators of a least configuration it holds in, and a condition is
/// monotone, so `earlier` holds wherever `later` does exactly when it
/// holds in the closure of each of those terms.
fn present_wherever(model: &SCXMLModel, later: &Transition, earlier: &Transition) -> bool {
    let Some(earlier_presence) = &earlier.presence else {
        return true;
    };
    let Some(line) = &model.product_line else {
        return true;
    };
    let Some(later_presence) = &later.presence else {
        // `later` is in every variant and `earlier` is not: in the one
        // with no feature on, `later` stands alone.
        return false;
    };
    let features = line.model();
    later_presence.terms().iter().all(|term| {
        let least = term
            .iter()
            .filter_map(|name| features.lookup(name))
            .fold(Configuration::empty(), |least, feature| {
                least.union(features.closure_of(feature))
            });
        earlier_presence.terms().iter().any(|needed| {
            needed
                .iter()
                .all(|name| features.lookup(name).is_some_and(|f| least.contains(f)))
        })
    })
}

/// Classify a guard expression. Returns the raw `cond` text the
/// caller should propagate to the diagnostic when the expression is
/// statically false; otherwise `None`. Language-prefixed conds and
/// any expression the validator cannot prove false return `None` so
/// the build remains forward-compatible with author-supplied opaque
/// guards.
fn classify_always_false(cond: &str) -> Option<String> {
    let raw = cond.trim();
    if raw.is_empty() {
        return None;
    }
    // Language-prefixed conds are opaque.
    if raw.starts_with("cpp:")
        || raw.starts_with("kt:")
        || raw.starts_with("kotlin:")
        || raw.starts_with("rust:")
    {
        return None;
    }
    if raw == "false" || raw == "0" {
        return Some(cond.to_string());
    }
    // Binary equality / inequality on two decimal numeric literals.
    if let Some((lhs, rhs)) = split_binary_op(raw, "==") {
        if let (Some(l), Some(r)) = (parse_decimal(lhs), parse_decimal(rhs)) {
            if (l - r).abs() > f64::EPSILON {
                return Some(cond.to_string());
            }
        }
    }
    if let Some((lhs, rhs)) = split_binary_op(raw, "!=") {
        if let (Some(l), Some(r)) = (parse_decimal(lhs), parse_decimal(rhs)) {
            if (l - r).abs() <= f64::EPSILON {
                return Some(cond.to_string());
            }
        }
    }
    None
}

/// Split `expr` on the first occurrence of `op` that is not part of
/// a different operator. Returns `Some((lhs, rhs))` on success with
/// leading/trailing whitespace stripped from each side, or `None`
/// when the operator is absent or the split would produce an empty
/// side.
fn split_binary_op<'a>(expr: &'a str, op: &str) -> Option<(&'a str, &'a str)> {
    let bytes = expr.as_bytes();
    let op_bytes = op.as_bytes();
    let mut i = 0;
    while i + op_bytes.len() <= bytes.len() {
        if &bytes[i..i + op_bytes.len()] == op_bytes {
            // Ensure we're not seeing a longer operator like `===`
            // or `!==` (ECMAScript strict equality). The accepted
            // surface intentionally rejects those — they are
            // language-specific and we stay conservative.
            let before = i.checked_sub(1).map(|k| bytes[k]);
            let after = bytes.get(i + op_bytes.len()).copied();
            let prefix_extends =
                matches!(before, Some(b'=') | Some(b'!') | Some(b'<') | Some(b'>'));
            let suffix_extends = matches!(after, Some(b'='));
            if !prefix_extends && !suffix_extends {
                let lhs = expr[..i].trim();
                let rhs = expr[i + op_bytes.len()..].trim();
                if !lhs.is_empty() && !rhs.is_empty() {
                    return Some((lhs, rhs));
                }
            }
        }
        i += 1;
    }
    None
}

/// Parse a strict decimal literal. Returns `None` for hex / binary
/// / octal / scientific notation — those carry distinct semantics
/// per language and the validator stays narrow on what it claims
/// to understand. Negative literals (`-1`) are supported.
fn parse_decimal(s: &str) -> Option<f64> {
    let trimmed = s.trim();
    if trimmed.is_empty() {
        return None;
    }
    // Reject hex / binary / octal / scientific so the classifier
    // doesn't mis-interpret `0x10 == 16` (numerically equal in many
    // languages, but their treatment of hex parsing varies — keep
    // it narrow).
    let body = trimmed.strip_prefix('-').unwrap_or(trimmed);
    if body.contains('x') || body.contains('X') || body.contains('e') || body.contains('E') {
        return None;
    }
    if body.starts_with('0') && body.len() > 1 && !body.starts_with("0.") {
        // Leading-zero numbers (`012`) are octal in some languages —
        // refuse to classify so the heuristic stays conservative.
        return None;
    }
    trimmed.parse::<f64>().ok()
}

/// Is `cond` unconditional? Mirrors the §scxml-5.10 selection
/// model: a transition without a guard always matches when its
/// event descriptor matches, and a transition with a literally-true
/// guard is equivalent for shadowing purposes.
fn is_unconditional(cond: &str) -> bool {
    let raw = cond.trim();
    if raw.is_empty() {
        return true;
    }
    // Language-prefixed conds carry runtime-dependent truth values
    // — never treat as unconditional even when the trailing text
    // looks like `true`.
    if raw.starts_with("cpp:")
        || raw.starts_with("kt:")
        || raw.starts_with("kotlin:")
        || raw.starts_with("rust:")
    {
        return false;
    }
    raw == "true" || raw == "1"
}

/// Do two `event` attribute values describe literally the same event
/// descriptor set? The shadowed-transition walker requires literal equality (after
/// whitespace normalisation) so the shadowing claim is unambiguous —
/// token-prefix superset cases (`event="foo"` covering `event="foo.bar"`)
/// depend on ancestor-priority resolution and are intentionally not
/// flagged.
fn event_descriptors_match(a: &str, b: &str) -> bool {
    let mut ta: Vec<&str> = a.split_whitespace().collect();
    let mut tb: Vec<&str> = b.split_whitespace().collect();
    ta.sort_unstable();
    tb.sort_unstable();
    ta == tb
}

/// Is `later` enabled on no occasion `earlier` is not, judged by what
/// triggers each? Two transitions of a statechart by their event
/// descriptors; two branches of a `test-component` by the branch each is
/// (docs/SCE_TEST_PROFILE.md §4.2: a branch has no event, and is enabled when
/// its port or its timer matches on the snapshot), so two branches that are
/// both eventless are not one trigger. A branch and a transition that is not
/// one never share a trigger.
fn triggers_overlap(earlier: &Transition, later: &Transition) -> bool {
    match (&earlier.test_branch, &later.test_branch) {
        (None, None) => event_descriptors_match(&earlier.event, &later.event),
        (Some(earlier_branch), Some(later_branch)) => {
            earlier_branch.hides(later_branch)
                && event_descriptors_match(&earlier.event, &later.event)
        }
        (Some(_), None) | (None, Some(_)) => false,
    }
}

/// Whether the guards of `a` and `b` can both be true on one occasion: the
/// same event, read against the same data model, as one selection reads every
/// guard it weighs. `false` only where the two are proved disjoint.
///
/// Each guard is read as the conjunction of the facts its `&&` operands state
/// of a term ([`GuardFact`]), and the two are disjoint when the facts both
/// state of one term cannot all hold of one value: `t === 3` and `t === 0`,
/// `t === 3` and `t !== 3`, `t < 8` and `t >= 8`, `t` and `!t`. Anything
/// else (a disjunction, a loose `==`, a comparison of two terms, a guard in
/// native code, one that does not parse) states no fact, so the answer is
/// `true` wherever the build cannot decide, and a check that asks it reports
/// every case it cannot rule out. An absent guard is `true`, and states none.
///
/// A term is read as one value in both guards: a guard is read for its value,
/// and the guards one selection weighs are read with no executable content
/// run between them. An expression that writes (`x++`, an assignment) or
/// builds a fresh value (an array, an object, a function, `new`) is no term.
pub fn guards_may_both_hold(a: &Transition, b: &Transition) -> bool {
    let (Some(a), Some(b)) = (guard_facts(a), guard_facts(b)) else {
        return true;
    };
    let mut by_term: Vec<(&Expr, Vec<&GuardFact>)> = Vec::new();
    for (term, fact) in a.iter().chain(b.iter()) {
        match by_term.iter_mut().find(|(t, _)| *t == term) {
            Some((_, facts)) => facts.push(fact),
            None => by_term.push((term, vec![fact])),
        }
    }
    by_term.iter().all(|(_, facts)| consistent(facts))
}

/// A literal a guard compares a term with: the values whose strict equality
/// is their value's, so two of them are one value exactly when they are equal.
/// `null` and `undefined` are none: the parser reads both as one node, and
/// `t === null` and `t !== undefined` both hold of `null`.
#[derive(Debug, Clone, PartialEq)]
enum GuardLiteral {
    Number(f64),
    Text(String),
    Boolean(bool),
}

impl GuardLiteral {
    /// ECMA-262 ToBoolean of the literal.
    fn truthy(&self) -> bool {
        match self {
            GuardLiteral::Number(n) => *n != 0.0 && !n.is_nan(),
            GuardLiteral::Text(s) => !s.is_empty(),
            GuardLiteral::Boolean(b) => *b,
        }
    }
}

/// One fact a guard states of a term where it is true.
#[derive(Debug, Clone, PartialEq)]
enum GuardFact {
    /// `t === v`.
    Is(GuardLiteral),
    /// `t !== v`.
    IsNot(GuardLiteral),
    /// `t > n` (`inclusive`: `t >= n`), read on the number `t` converts to.
    Above { bound: f64, inclusive: bool },
    /// `t < n` (`inclusive`: `t <= n`), read the same way.
    Below { bound: f64, inclusive: bool },
    /// `t` read as a condition (`true`), or `!t` (`false`).
    Truthy(bool),
}

impl GuardFact {
    /// The fact `!(c)` states where `c` states this one, when it is one: a
    /// relation's negation is none, since every relation with `NaN` is false.
    fn negated(&self) -> Option<GuardFact> {
        match self {
            GuardFact::Is(v) => Some(GuardFact::IsNot(v.clone())),
            GuardFact::IsNot(v) => Some(GuardFact::Is(v.clone())),
            GuardFact::Truthy(b) => Some(GuardFact::Truthy(!b)),
            GuardFact::Above { .. } | GuardFact::Below { .. } => None,
        }
    }
}

/// The facts the guard of `t` states, each with its term; `None` when the
/// guard is native code or does not parse, so nothing is known of it.
fn guard_facts(t: &Transition) -> Option<Vec<(Expr, GuardFact)>> {
    if t.is_cpp_condition || t.is_kt_condition {
        return None;
    }
    let cond = t.cond.trim();
    if cond.is_empty() {
        return Some(Vec::new());
    }
    let expr = crate::ecmascript::parser::parse_expression(cond).ok()?;
    let mut out = Vec::new();
    facts_of(&expr, &mut out);
    Some(out)
}

/// The facts `expr` states where it is true, pushed onto `out`.
fn facts_of(expr: &Expr, out: &mut Vec<(Expr, GuardFact)>) {
    match &expr.kind {
        ExprKind::Logical {
            op: LogicalOp::And,
            left,
            right,
        } => {
            facts_of(left, out);
            facts_of(right, out);
        }
        ExprKind::Unary {
            op: UnaryOp::Not,
            operand,
        } => {
            let stated = match &operand.kind {
                ExprKind::Binary { op, left, right } => comparison(*op, left, right),
                _ if is_term(operand) => Some(((**operand).clone(), GuardFact::Truthy(true))),
                _ => None,
            };
            if let Some((term, fact)) = stated {
                if let Some(negated) = fact.negated() {
                    out.push((term, negated));
                }
            }
        }
        ExprKind::Binary { op, left, right } => out.extend(comparison(*op, left, right)),
        _ if is_term(expr) => out.push((expr.clone(), GuardFact::Truthy(true))),
        _ => {}
    }
}

/// The fact `left op right` states, when one side is a term and the other a
/// literal the operator reads ([`GuardFact`]).
fn comparison(op: BinOp, left: &Expr, right: &Expr) -> Option<(Expr, GuardFact)> {
    let (term, literal, flipped) = if is_term(left) {
        (left, guard_literal(right)?, false)
    } else if is_term(right) {
        (right, guard_literal(left)?, true)
    } else {
        return None;
    };
    // `3 < t` is `t > 3`.
    let op = match (op, flipped) {
        (BinOp::Lt, true) => BinOp::Gt,
        (BinOp::Gt, true) => BinOp::Lt,
        (BinOp::LtEq, true) => BinOp::GtEq,
        (BinOp::GtEq, true) => BinOp::LtEq,
        (op, _) => op,
    };
    let number = match literal {
        GuardLiteral::Number(n) => Some(n),
        _ => None,
    };
    let fact = match op {
        BinOp::StrictEq => GuardFact::Is(literal),
        BinOp::StrictNeq => GuardFact::IsNot(literal),
        BinOp::Gt => GuardFact::Above {
            bound: number?,
            inclusive: false,
        },
        BinOp::GtEq => GuardFact::Above {
            bound: number?,
            inclusive: true,
        },
        BinOp::Lt => GuardFact::Below {
            bound: number?,
            inclusive: false,
        },
        BinOp::LtEq => GuardFact::Below {
            bound: number?,
            inclusive: true,
        },
        _ => return None,
    };
    Some((term.clone(), fact))
}

/// The literal `expr` is, when it is a number (signed or not), a text or a
/// boolean.
fn guard_literal(expr: &Expr) -> Option<GuardLiteral> {
    match &expr.kind {
        ExprKind::Number(text) => {
            crate::ecmascript::parse_numeric_literal(text).map(GuardLiteral::Number)
        }
        ExprKind::Unary {
            op: op @ (UnaryOp::Neg | UnaryOp::Pos),
            operand,
        } => match &operand.kind {
            ExprKind::Number(text) => {
                let n = crate::ecmascript::parse_numeric_literal(text)?;
                Some(GuardLiteral::Number(if *op == UnaryOp::Neg {
                    -n
                } else {
                    n
                }))
            }
            _ => None,
        },
        ExprKind::Str(s) => Some(GuardLiteral::Text(s.clone())),
        ExprKind::Bool(b) => Some(GuardLiteral::Boolean(*b)),
        _ => None,
    }
}

/// Whether `expr` is a term: a name, a member or an element of a term, or a
/// call of a term with terms and literals, so it is read as one value
/// wherever one selection reads it.
fn is_term(expr: &Expr) -> bool {
    let operand = |e: &Expr| is_term(e) || guard_literal(e).is_some();
    match &expr.kind {
        ExprKind::Ident(_) | ExprKind::This => true,
        ExprKind::Member { object, .. } => is_term(object),
        ExprKind::Index { object, index } => is_term(object) && operand(index),
        ExprKind::Call { callee, args } => is_term(callee) && args.iter().all(operand),
        _ => false,
    }
}

/// Whether one value can satisfy every fact of `facts`, all stated of one
/// term.
fn consistent(facts: &[&GuardFact]) -> bool {
    let mut is: Option<&GuardLiteral> = None;
    let mut truthy: Option<bool> = None;
    let mut lower: Option<(f64, bool)> = None;
    let mut upper: Option<(f64, bool)> = None;
    for fact in facts {
        match fact {
            GuardFact::Is(v) => {
                if is.is_some_and(|w| w != v) {
                    return false;
                }
                is = Some(v);
            }
            GuardFact::IsNot(_) => {}
            GuardFact::Truthy(b) => {
                if truthy.is_some_and(|t| t != *b) {
                    return false;
                }
                truthy = Some(*b);
            }
            GuardFact::Above { bound, inclusive } => {
                // The tighter of two lower bounds: the larger, and of two
                // equal ones the exclusive.
                if lower.is_none_or(|(lo, inc)| *bound > lo || (*bound == lo && inc && !inclusive))
                {
                    lower = Some((*bound, *inclusive));
                }
            }
            GuardFact::Below { bound, inclusive } => {
                if upper.is_none_or(|(hi, inc)| *bound < hi || (*bound == hi && inc && !inclusive))
                {
                    upper = Some((*bound, *inclusive));
                }
            }
        }
    }
    let admits = |n: f64| {
        lower.is_none_or(|(lo, inc)| if inc { n >= lo } else { n > lo })
            && upper.is_none_or(|(hi, inc)| if inc { n <= hi } else { n < hi })
    };
    if let (Some((lo, lo_inc)), Some((hi, hi_inc))) = (lower, upper) {
        if lo > hi || (lo == hi && !(lo_inc && hi_inc)) {
            return false;
        }
    }
    if let Some(v) = is {
        if facts
            .iter()
            .any(|f| matches!(f, GuardFact::IsNot(w) if w == v))
        {
            return false;
        }
        if let GuardLiteral::Number(n) = v {
            if !admits(*n) {
                return false;
            }
        }
        if truthy.is_some_and(|t| t != v.truthy()) {
            return false;
        }
    }
    // A value read as false converts to 0 or to NaN, and NaN satisfies no
    // relation: a falsy term under a bound that excludes 0 is none.
    truthy != Some(false) || (lower.is_none() && upper.is_none()) || admits(0.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::forge::diagnostic::ToDiagnostics;
    use crate::model::{SCXMLModel, State, Transition};

    fn state(id: &str, document_order: u32) -> State {
        State {
            id: id.to_string(),
            document_order,
            ..Default::default()
        }
    }

    fn transition(event: &str, cond: &str, target: &str) -> Transition {
        Transition {
            event: event.to_string(),
            cond: cond.to_string(),
            target: target.to_string(),
            ..Default::default()
        }
    }

    fn insert_state(model: &mut SCXMLModel, s: State) {
        model.states.insert(s.id.clone(), s);
    }

    // ── classify_always_false ────────────────────────────────────

    #[test]
    fn literal_false_classified() {
        assert!(classify_always_false("false").is_some());
        assert!(classify_always_false("  false  ").is_some());
    }

    #[test]
    fn literal_zero_classified() {
        assert!(classify_always_false("0").is_some());
        assert!(classify_always_false(" 0 ").is_some());
    }

    #[test]
    fn equal_literals_not_classified() {
        // 1 == 1 is true, not false — skip.
        assert!(classify_always_false("1 == 1").is_none());
    }

    #[test]
    fn differing_literals_classified() {
        assert!(classify_always_false("1 == 2").is_some());
        assert!(classify_always_false("0==1").is_some());
        assert!(classify_always_false("42 == 99").is_some());
    }

    #[test]
    fn negative_literals_classified() {
        assert!(classify_always_false("-1 == 1").is_some());
        assert!(classify_always_false("-1 != -1").is_some());
    }

    #[test]
    fn inequality_equal_literals_classified() {
        assert!(classify_always_false("1 != 1").is_some());
        assert!(classify_always_false("0!=0").is_some());
    }

    #[test]
    fn strict_equality_not_classified() {
        // `===` / `!==` strict equality is language-specific —
        // stay opaque.
        assert!(classify_always_false("1 === 2").is_none());
        assert!(classify_always_false("1 !== 1").is_none());
    }

    #[test]
    fn hex_literals_not_classified() {
        // Cross-base parsing is host-language-specific — refuse.
        assert!(classify_always_false("0x10 == 16").is_none());
    }

    #[test]
    fn language_prefixed_opaque() {
        assert!(classify_always_false("cpp:false").is_none());
        assert!(classify_always_false("kotlin:1==2").is_none());
        assert!(classify_always_false("rust:false").is_none());
    }

    #[test]
    fn identifier_comparison_not_classified() {
        // `flag == false` is not statically false — `flag` is opaque.
        assert!(classify_always_false("flag == false").is_none());
        assert!(classify_always_false("count == 0").is_none());
    }

    // ── guards_may_both_hold ─────────────────────────────────────

    fn both(a: &str, b: &str) -> bool {
        guards_may_both_hold(&transition("e", a, ""), &transition("e", b, ""))
    }

    #[test]
    fn equalities_of_one_term_to_different_literals_are_disjoint() {
        assert!(!both("PciType(frame) === 3", "PciType(frame) === 0"));
        assert!(!both("3 === PciType(frame)", "PciType(frame) === 0"));
        assert!(!both(
            "_event.data.kind === 'a'",
            "_event.data.kind === 'b'"
        ));
        assert!(!both("x === 3", "x !== 3"));
        assert!(!both("!(x === 3)", "x === 3"));
        assert!(!both("x === 3 && y > 1", "x === 0"));
        // A text and a number are never one value under `===`.
        assert!(!both("x === 3", "x === '3'"));
    }

    #[test]
    fn relations_whose_ranges_do_not_meet_are_disjoint() {
        assert!(!both("n < 8", "n >= 8"));
        assert!(!both("n <= 7", "8 <= n"));
        assert!(!both("n > 2 && n < 3", "n === 2"));
        assert!(!both("n === 9", "n < 8"));
        assert!(both("n <= 8", "n >= 8"));
        assert!(both("n < 8", "n > 2"));
    }

    #[test]
    fn a_term_and_its_negation_are_disjoint() {
        assert!(!both("In('a')", "!In('a')"));
        assert!(!both("flag", "flag === 0"));
        assert!(!both("!n", "n > 0"));
        assert!(both("!n", "n < 1"));
    }

    #[test]
    fn guards_the_analysis_cannot_decide_may_both_hold() {
        // Over the same expression and overlapping, over different
        // expressions, and in shapes that state no fact.
        assert!(both("PciType(frame) === 3", "PciType(frame) === 3"));
        assert!(both("PciType(frame) === 3", "PciType(other) === 0"));
        assert!(both("x === 3 || x === 0", "x === 0"));
        assert!(both("x == 3", "x == 0"));
        assert!(both("x === null", "x !== undefined"));
        assert!(both("x++ === 3", "x++ === 0"));
        assert!(both("x === y", "x === 0"));
        assert!(both("", "x === 0"));
        assert!(both("x === (", "x === 0"));
        let mut native = transition("e", "x == 3", "");
        native.is_cpp_condition = true;
        assert!(guards_may_both_hold(
            &native,
            &transition("e", "x === 0", "")
        ));
    }

    // ── is_unconditional ─────────────────────────────────────────

    #[test]
    fn empty_cond_is_unconditional() {
        assert!(is_unconditional(""));
        assert!(is_unconditional("   "));
    }

    #[test]
    fn literal_true_is_unconditional() {
        assert!(is_unconditional("true"));
        assert!(is_unconditional("1"));
    }

    #[test]
    fn opaque_cond_is_not_unconditional() {
        assert!(!is_unconditional("flag"));
        assert!(!is_unconditional("cpp:true"));
        assert!(!is_unconditional("ctx.armed()"));
    }

    // ── event_descriptors_match ──────────────────────────────────

    #[test]
    fn exact_match() {
        assert!(event_descriptors_match("foo", "foo"));
        assert!(event_descriptors_match("foo bar", "foo bar"));
        assert!(event_descriptors_match("foo bar", "bar foo"));
    }

    #[test]
    fn different_descriptors_dont_match() {
        assert!(!event_descriptors_match("foo", "foo.bar"));
        assert!(!event_descriptors_match("foo", "bar"));
        assert!(!event_descriptors_match("*", "foo"));
    }

    // ── validator behaviour ──────────────────────────────────────

    #[test]
    fn always_false_guard_flagged() {
        let mut model = SCXMLModel {
            initial: "armed".to_string(),
            ..Default::default()
        };
        let mut armed = state("armed", 0);
        armed.transitions.push(transition("fire", "false", "armed"));
        insert_state(&mut model, armed);
        let err = validate(&model, "test.scxml").expect_err("must reject");
        let diags = err.error.to_diagnostics();
        assert_eq!(diags[0].code.as_str(), "scxml/always-false-guard");
        assert_eq!(diags[0].actual.as_deref(), Some("false"));
    }

    #[test]
    fn opaque_guard_accepted() {
        let mut model = SCXMLModel {
            initial: "armed".to_string(),
            ..Default::default()
        };
        let mut armed = state("armed", 0);
        armed
            .transitions
            .push(transition("fire", "cpp:ctx.is_armed()", "armed"));
        insert_state(&mut model, armed);
        assert!(validate(&model, "test.scxml").is_ok());
    }

    #[test]
    fn shadowed_transition_flagged() {
        let mut model = SCXMLModel {
            initial: "armed".to_string(),
            ..Default::default()
        };
        let mut armed = state("armed", 0);
        // Unconditional first.
        armed.transitions.push(transition("fire", "", "armed"));
        // Guarded second — shadowed.
        armed
            .transitions
            .push(transition("fire", "ctx.ready", "armed"));
        insert_state(&mut model, armed);
        let err = validate(&model, "test.scxml").expect_err("must reject");
        let diags = err.error.to_diagnostics();
        assert_eq!(diags[0].code.as_str(), "scxml/shadowed-transition");
        assert_eq!(diags[0].actual.as_deref(), Some("fire"));
    }

    /// docs/SCE_TEST_PROFILE.md §4.2: two branches of a test component have
    /// no event, and are not one trigger for it. A receive on a port and a
    /// timeout of a timer are each enabled on snapshots the other is not;
    /// an unguarded receive with no template takes every message its port
    /// has, so a later receive on that port is shadowed.
    #[test]
    fn branches_shadow_by_their_port_or_timer_not_by_their_empty_event() {
        use crate::test_component::{TemplateUse, TestBranch};
        let branch = |receive: Option<&str>, timeout: Option<&str>, template: Option<&str>| {
            let mut t = transition("", "", "next");
            t.test_branch = Some(TestBranch {
                receive: receive.map(str::to_string),
                timeout: timeout.map(str::to_string),
                template: TemplateUse {
                    template: template.map(str::to_string),
                    args: Vec::new(),
                },
                value_redirect: None,
            });
            t
        };
        let model_of = |transitions: Vec<Transition>| {
            let mut model = SCXMLModel {
                initial: "waiting".to_string(),
                ..Default::default()
            };
            let mut waiting = state("waiting", 0);
            waiting.transitions = transitions;
            insert_state(&mut model, waiting);
            model
        };

        let distinct = model_of(vec![
            branch(Some("sut"), None, Some("Completed")),
            branch(None, Some("reply"), None),
        ]);
        assert!(validate(&distinct, "test.scxml").is_ok());

        let hidden = model_of(vec![
            branch(Some("sut"), None, None),
            branch(Some("sut"), None, Some("Completed")),
        ]);
        let err = validate(&hidden, "test.scxml").expect_err("must reject");
        assert_eq!(
            err.error.to_diagnostics()[0].code.as_str(),
            "scxml/shadowed-transition"
        );
    }

    #[test]
    fn guarded_then_unconditional_accepted() {
        // Reverse document order — guarded first, unconditional
        // second. No shadowing.
        let mut model = SCXMLModel {
            initial: "armed".to_string(),
            ..Default::default()
        };
        let mut armed = state("armed", 0);
        armed
            .transitions
            .push(transition("fire", "ctx.ready", "armed"));
        armed.transitions.push(transition("fire", "", "armed"));
        insert_state(&mut model, armed);
        assert!(validate(&model, "test.scxml").is_ok());
    }

    #[test]
    fn different_event_not_shadowed() {
        let mut model = SCXMLModel {
            initial: "armed".to_string(),
            ..Default::default()
        };
        let mut armed = state("armed", 0);
        armed.transitions.push(transition("fire", "", "armed"));
        armed
            .transitions
            .push(transition("disarm", "ctx.ready", "armed"));
        insert_state(&mut model, armed);
        assert!(validate(&model, "test.scxml").is_ok());
    }

    #[test]
    fn token_prefix_not_shadowed() {
        // Token-prefix superset deliberately not flagged — the
        // ancestor-priority resolution is beyond the parser-stage
        // walker's scope.
        let mut model = SCXMLModel {
            initial: "armed".to_string(),
            ..Default::default()
        };
        let mut armed = state("armed", 0);
        armed.transitions.push(transition("fire", "", "armed"));
        armed
            .transitions
            .push(transition("fire.specific", "ctx.ready", "armed"));
        insert_state(&mut model, armed);
        assert!(validate(&model, "test.scxml").is_ok());
    }

    #[test]
    fn literal_true_unconditional_shadows() {
        let mut model = SCXMLModel {
            initial: "armed".to_string(),
            ..Default::default()
        };
        let mut armed = state("armed", 0);
        // `cond="true"` is literally unconditional — should shadow.
        armed.transitions.push(transition("fire", "true", "armed"));
        armed
            .transitions
            .push(transition("fire", "ctx.ready", "armed"));
        insert_state(&mut model, armed);
        let err = validate(&model, "test.scxml").expect_err("must reject");
        let diags = err.error.to_diagnostics();
        assert_eq!(diags[0].code.as_str(), "scxml/shadowed-transition");
    }

    #[test]
    fn empty_model_silent() {
        let model = SCXMLModel::default();
        assert!(validate(&model, "test.scxml").is_ok());
    }
}
