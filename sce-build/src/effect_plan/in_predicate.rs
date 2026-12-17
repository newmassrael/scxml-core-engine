// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! `In()` in a document whose configuration is one path down the tree
//! (docs/adr/0168, "The delayed sends of a compiled machine as slots, and
//! `In()`").
//!
//! With no `<parallel>` and no `<history>`, the configuration is the active
//! atomic state and its ancestors. The printed body chooses what it asks and
//! what it runs by that state, so every `In()` it would ask there is known
//! when the document is generated: of a guard, in the configuration the
//! selection is made in; of content, in the configuration it runs in, which
//! Appendix D's order of a microstep fixes.
//!
//! What is read here is the text a backend lowered the question to, in either
//! of the two spellings a Rust machine's has: a pure `In()` condition as the
//! parser writes it (`this->isStateActive("s")`) and a static expression as
//! `forge::static_lowering` lowers it (`self.is_state_active("s")`).

use std::collections::BTreeSet;
use std::sync::LazyLock;

use minijinja::value::{Value, ValueKind};

use crate::model::{Action, Transition};

/// One `In()` of a lowered condition or statement, the state it names its
/// first group.
pub(crate) static IN_STATE: LazyLock<regex::Regex> = LazyLock::new(|| {
    regex::Regex::new(r#"(?:this->|self\.)?(?:isStateActive|is_state_active)\("([^"]+)"\)"#)
        .expect("the In() pattern is a valid regex")
});

/// The states `text` asks `In()` of, by id.
fn asked_in(text: &str, asked: &mut BTreeSet<String>) {
    asked.extend(
        IN_STATE
            .captures_iter(text)
            .map(|found| found[1].to_string()),
    );
}

/// The guard of `transition` as the Rust backend writes it where it may ask
/// `In()`: the one the static lowering wrote, or a pure `In()` condition.
fn guard_text(transition: &Transition) -> &str {
    if !transition.native_guard.is_empty() {
        &transition.native_guard
    } else if transition.is_pure_in_predicate {
        &transition.cond_cpp
    } else {
        ""
    }
}

/// The states the guard of `transition` asks `In()` of, by id.
pub(crate) fn asked_by_guard(transition: &Transition) -> BTreeSet<String> {
    let mut asked = BTreeSet::new();
    asked_in(guard_text(transition), &mut asked);
    asked
}

/// The states `actions` ask `In()` of, by id, at any depth: every text an
/// action holds is read, so one the lowering adds is read as the others are.
/// The action is read as a template reads it, since what the lowering writes
/// is serialised for a template alone (`model::for_templates`).
pub(crate) fn asked_by_content(actions: &[Action]) -> BTreeSet<String> {
    fn texts(value: &Value, asked: &mut BTreeSet<String>) {
        if let Some(text) = value.as_str() {
            asked_in(text, asked);
            return;
        }
        let fields = value.kind() == ValueKind::Map;
        // Iterating a map gives its keys; what is neither a map nor a list
        // holds nothing to iterate.
        for item in value.try_iter().into_iter().flatten() {
            if !fields {
                texts(&item, asked);
            } else if let Ok(field) = value.get_item(&item) {
                texts(&field, asked);
            }
        }
    }
    let mut asked = BTreeSet::new();
    for action in actions {
        texts(&Value::from_serialize(action), &mut asked);
    }
    asked
}

/// What the configuration `active` answers the states `asked`, as a name: one
/// digit for each, in the order of their ids, `1` where the state is active.
/// Two configurations of one name answer every question alike, so what is
/// printed for one serves the other.
pub(crate) fn answers(asked: &BTreeSet<String>, active: &[&str]) -> String {
    asked
        .iter()
        .map(|state| {
            if active.contains(&state.as_str()) {
                '1'
            } else {
                '0'
            }
        })
        .collect()
}

/// What the guard of `transition` is in the configuration `active`, when its
/// `In()`s decide it: `None` for one that asks none, and for one whose value
/// the rest of it decides.
pub(crate) fn guard_decided(transition: &Transition, active: &[&str]) -> Option<bool> {
    let text = guard_text(transition);
    if !IN_STATE.is_match(text) {
        return None;
    }
    let answered = IN_STATE.replace_all(text, |found: &regex::Captures<'_>| {
        active.contains(&&found[1]).to_string()
    });
    decided(&syn::parse_str::<syn::Expr>(&answered).ok()?)
}

/// The value of `condition` where its literals decide it, by Kleene's strong
/// logic: what the rest of it would be does not matter where a literal settles
/// its operator, and its evaluation has no effect, since a guard of the class
/// cannot fail.
fn decided(condition: &syn::Expr) -> Option<bool> {
    match condition {
        syn::Expr::Lit(syn::ExprLit {
            lit: syn::Lit::Bool(value),
            ..
        }) => Some(value.value),
        syn::Expr::Paren(inner) => decided(&inner.expr),
        syn::Expr::Group(inner) => decided(&inner.expr),
        syn::Expr::Unary(syn::ExprUnary {
            op: syn::UnOp::Not(_),
            expr,
            ..
        }) => decided(expr).map(|value| !value),
        syn::Expr::Binary(binary) => {
            // The value that settles the operator whatever the other side is.
            let settles = match binary.op {
                syn::BinOp::And(_) => false,
                syn::BinOp::Or(_) => true,
                _ => return None,
            };
            match (decided(&binary.left), decided(&binary.right)) {
                (Some(value), _) | (_, Some(value)) if value == settles => Some(settles),
                (Some(_), Some(_)) => Some(!settles),
                _ => None,
            }
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn guarded_by(text: &str) -> Transition {
        Transition {
            native_guard: text.to_string(),
            ..Transition::default()
        }
    }

    /// A guard its `In()`s decide is decided, whatever stands beside them, and
    /// one they do not is left to be asked. Red if an operator is settled by
    /// the wrong value.
    #[test]
    fn a_guard_is_decided_where_its_in_predicates_settle_it() {
        let active = ["busy", "open"];
        for (text, value) in [
            (r#"self.is_state_active("busy")"#, Some(true)),
            (r#"!(self.is_state_active("busy"))"#, Some(false)),
            (
                r#"self.is_state_active("idle") && self.v_n > 3"#,
                Some(false),
            ),
            (
                r#"self.v_n > 3 && self.is_state_active("idle")"#,
                Some(false),
            ),
            (
                r#"(self.v_n > 3) || self.is_state_active("open")"#,
                Some(true),
            ),
            (r#"self.is_state_active("open") && self.v_n > 3"#, None),
            (r#"self.is_state_active("idle") || self.v_n > 3"#, None),
            (
                r#"self.is_state_active("open") && self.is_state_active("busy")"#,
                Some(true),
            ),
            ("self.v_n > 3", None),
            ("true", None),
        ] {
            assert_eq!(guard_decided(&guarded_by(text), &active), value, "{text}");
        }
    }

    /// A pure condition is read in the spelling the parser gives it.
    #[test]
    fn a_pure_condition_is_read_as_the_parser_spells_it() {
        let transition = Transition {
            is_pure_in_predicate: true,
            cond_cpp: r#"this->isStateActive("a") && !this->isStateActive("b")"#.to_string(),
            ..Transition::default()
        };
        assert_eq!(guard_decided(&transition, &["a"]), Some(true));
        assert_eq!(guard_decided(&transition, &["a", "b"]), Some(false));
        let asked = asked_by_guard(&transition);
        assert_eq!(asked, BTreeSet::from(["a".to_string(), "b".to_string()]));
        assert_eq!(answers(&asked, &["b", "top"]), "01");
    }

    /// The questions of a nested statement are found. Red if only the first
    /// level of a block is read.
    #[test]
    fn content_is_read_at_every_depth() {
        let inner = Action {
            action_type: "assign".to_string(),
            native_code: r#"self.v_n = self.is_state_active("deep");"#.to_string(),
            ..Action::default()
        };
        let block = [Action::if_then("x", vec![inner])];
        assert_eq!(
            asked_by_content(&block),
            BTreeSet::from(["deep".to_string()])
        );
        assert!(asked_by_content(&[]).is_empty());
    }
}
