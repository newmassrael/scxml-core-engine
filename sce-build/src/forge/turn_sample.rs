// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! What a `sce-static` statechart samples when a turn opens (docs/adr/0172): each
//! input its host provides (`<data sce:direction="in">`, D1 and D2) and the
//! instant the turn opened at, `_x.now_ms` (D3).
//!
//! The one reading of a document for both, which the lowering asks where it
//! decides what a machine holds of a turn's sample and whether its target lowers
//! one ([`crate::forge::static_lowering`]), and the compiled class asks where it
//! decides whether a machine is of it ([`crate::effect_plan`]). Each expression
//! of the document is read where the model keeps it, as written: the lowering
//! rewrites what it lowers into other fields and leaves these as they were, so
//! a lowered model answers as the document does.

use crate::forge::error::SourceLocation;
use crate::model::{Action, Datamodel, SCXMLModel, Variable};

/// Whether `model` samples anything when a turn opens: it is a `sce-static`
/// statechart that declares an input or reads `_x.now_ms`.
pub fn samples(model: &SCXMLModel) -> bool {
    model.datamodel == Datamodel::SceStatic
        && (inputs(model).next().is_some() || reads_instant(model))
}

/// Each input `model` declares, in declaration order.
pub fn inputs(model: &SCXMLModel) -> impl Iterator<Item = &Variable> {
    model.variables.iter().filter(|v| v.is_input())
}

/// Whether an expression of `model` reads `_x.now_ms`.
pub fn reads_instant(model: &SCXMLModel) -> bool {
    first_instant_read(model).is_some()
}

/// Where the first expression of `model` that reads `_x.now_ms` stands, in
/// document order of its states, as the element that holds it records its
/// place: `Some(None)` for a read on an element that records none, `None` for a
/// document that reads no instant.
pub fn first_instant_read(model: &SCXMLModel) -> Option<Option<SourceLocation>> {
    let reads = crate::forge::expr::reads_turn_instant;
    let mut states: Vec<_> = model.states.values().collect();
    states.sort_by_key(|state| state.document_order);
    for var in model
        .variables
        .iter()
        .chain(states.iter().flat_map(|state| state.datamodel.iter()))
    {
        if reads(&var.expr) || var.record_fields.iter().any(|field| reads(&field.expr)) {
            return Some(var.source_location.clone());
        }
    }
    if let Some(at) = first_in_actions(&model.global_scripts) {
        return Some(at);
    }
    for state in states {
        for transition in &state.transitions {
            if reads(&transition.cond) {
                return Some(transition.source_location.clone());
            }
            if let Some(at) = first_in_actions(&transition.actions) {
                return Some(at);
            }
        }
        let blocks = state
            .on_entry_blocks
            .iter()
            .chain(&state.on_exit_blocks)
            .map(Vec::as_slice)
            .chain([
                state.initial_transition_actions.as_slice(),
                state.initial_history_default_actions.as_slice(),
            ]);
        for block in blocks {
            if let Some(at) = first_in_actions(block) {
                return Some(at);
            }
        }
        for invoke in &state.invokes {
            let base = invoke.base();
            if base
                .params
                .iter()
                .any(|param| reads(&param.expr) || reads(&param.location))
            {
                return Some(base.source_location.clone());
            }
        }
        if let Some(done) = &state.donedata {
            for param in &done.params {
                let read = [param.expr.as_deref(), param.location.as_deref()]
                    .into_iter()
                    .flatten()
                    .any(reads);
                if read {
                    return Some(param.source_location.clone());
                }
            }
            if let crate::model::DoneDataContent::Expression(expr) = &done.content {
                if reads(expr) {
                    return Some(done.content_location.clone());
                }
            }
        }
    }
    None
}

/// Where the first action of `actions`, at any depth, that reads `_x.now_ms`
/// stands: in an expression it carries, a `<param>` of it, or the condition of
/// an `<elseif>` it holds.
fn first_in_actions(actions: &[Action]) -> Option<Option<SourceLocation>> {
    let reads = crate::forge::expr::reads_turn_instant;
    let mut found = None;
    for action in actions {
        action.walk(&mut |action: &Action| {
            if found.is_some() {
                return;
            }
            let expressions = [
                action.expr.as_str(),
                action.cond.as_str(),
                action.delayexpr.as_str(),
                action.eventexpr.as_str(),
                action.targetexpr.as_str(),
                action.typeexpr.as_str(),
                action.contentexpr.as_str(),
                action.sendidexpr.as_str(),
                action.array.as_str(),
                action.key.as_str(),
                action.lift_text.as_str(),
            ];
            let read = expressions.into_iter().any(reads)
                || action
                    .params
                    .iter()
                    .any(|param| reads(&param.expr) || reads(&param.location))
                || action
                    .nested_blocks()
                    .iter()
                    .filter_map(|block| block.cond)
                    .any(reads);
            if read {
                found = Some(action.source_location.clone());
            }
        });
        if found.is_some() {
            return found;
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(body: &str) -> SCXMLModel {
        let text = format!(
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
                     version="1.0" datamodel="sce-static" initial="a">
                 <datamodel>
                   <data id="heard_ms" sce:type="uint64" sce:direction="in"/>
                   <data id="t" sce:type="uint64" expr="0"/>
                 </datamodel>
                 <state id="a">{body}</state>
                 <state id="heard"><transition event="seen" cond="heard_ms &gt; 0" target="a"/></state>
               </scxml>"#
        );
        crate::parser::SCXMLParser::new()
            .parse_string(&text, "t")
            .expect("the document parses")
    }

    /// A read of the instant is found wherever an expression stands: a guard, a
    /// statement, a `delayexpr`, an `<elseif>`, a `<param>`.
    #[test]
    fn a_read_of_the_instant_is_found_wherever_it_stands() {
        for body in [
            r#"<transition event="go" cond="_x.now_ms &gt; 0"/>"#,
            r#"<onentry><assign location="t" expr="_x.now_ms"/></onentry>"#,
            r#"<onentry><send event="go" delayexpr="(_x.now_ms + heard_ms) + 'ms'"/></onentry>"#,
            r#"<onentry><if cond="t === 0"><log expr="1"/><elseif cond="_x.now_ms === t"/><log expr="2"/></if></onentry>"#,
            r##"<onentry><send event="go" target="#_internal"><param name="at" expr="_x.now_ms"/></send></onentry>"##,
        ] {
            let model = parse(body);
            assert!(reads_instant(&model), "{body}");
            assert!(samples(&model), "{body}");
        }
    }

    /// A document that reads no instant reads none, and samples only for its
    /// inputs; a name that only resembles the instant is no read of it.
    #[test]
    fn a_document_that_reads_no_instant_samples_only_its_inputs() {
        let model = parse(r#"<transition event="go" cond="t &gt; heard_ms"/>"#);
        assert!(!reads_instant(&model));
        assert!(samples(&model), "the input is sampled");
        assert_eq!(
            inputs(&model).map(|v| v.id.as_str()).collect::<Vec<_>>(),
            ["heard_ms"]
        );
    }
}
