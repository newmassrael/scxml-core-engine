// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! The cost listing of docs/adr/0169, D2 item 5: what a call of each algorithm
//! and a macrostep of each statechart of a set of documents costs at most, as a
//! term of the bounds its document states and as the term's value at the
//! build's limits, beside the budget each is held to, which `sce-codegen formal
//! costs` writes.
//!
//! A statechart's macrostep is listed with its length, the most microsteps the
//! bound of its internal queue admits ([`crate::internal_queue_bound::MacrostepLength`]),
//! what the microstep that starts it and each one after it cost, and what each
//! transition costs when it is tested and taken, by its state and its event: the term per state and event a
//! deployment sizes a reaction by. A term with no value at the build (a length
//! nothing bounds) is listed with no value, and a macrostep whose length has no
//! bound with the reason, so a listing never reads as a bound it is not.
//!
//! The listing is apart from the obligation manifest ([`super::obligations`]),
//! which a statechart enters with the flat module its inductive obligations are
//! stated of: a cost is a term the generator computes and judges itself, of
//! every algorithm and every statechart, a model of one or not, and needs no
//! module nor any discharger. The listing is a build output, never committed
//! (docs/adr/0097). Its wire form is `schemas/sce-costs.v1.schema.json`.

use std::path::{Path, PathBuf};

use serde::Serialize;

use super::document_model;
use super::properties::Unread;
use super::FormalError;
use crate::forge::cost_term::{self, Budget, ImportCost};
use crate::forge::exemption::{self, Exemption};
use crate::forge::model::ForgeDocument;
use crate::forge::term::Term;
use crate::macrostep_cost::MacrostepCost;
use crate::manifest::DocumentKind;
use crate::DocumentLabel;

/// The surface's stability (`SCE_WIRE_CONTRACTS.md`), which the header of
/// `schemas/sce-costs.v1.schema.json` repeats.
pub const COSTS_SCHEMA_STATUS: &str = "pre-release";

/// What a listing names itself.
pub const LISTING: &str = "sce-costs";

/// The version of the listing's format this generator writes.
pub const VERSION: u32 = 1;

/// The cost listing of a set of documents.
#[derive(Debug, Clone, Serialize)]
pub struct Listing {
    pub listing: &'static str,
    pub v: u32,
    /// The digest of the sources of the generator that computed it.
    pub generator: &'static str,
    /// The features that select the variant each statechart is read as
    /// (`--features`), or `None` where it is read as written.
    pub features: Option<Vec<String>>,
    pub documents: Vec<Document>,
}

/// One document of the set, by the path it was given as.
#[derive(Debug, Clone, Serialize)]
pub struct Document {
    pub document: String,
    /// The `sce:kind` it was read as.
    pub kind: &'static str,
    /// What a call of it costs, for an algorithm.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub call: Option<Cost>,
    /// What a macrostep of it costs, for a statechart.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub macrostep: Option<Macrostep>,
}

/// A term held to a budget.
#[derive(Debug, Clone, Serialize)]
pub struct Cost {
    /// The term, as a refusal prints it.
    pub term: String,
    /// Its value at the build's limits, in decimal: `None` where it reads a
    /// length nothing bounds.
    pub value: Option<String>,
    /// Each bound the term reads, with its value at the build where it has one.
    pub bounds: Vec<BoundRead>,
    /// Each budget the term is held to.
    pub budgets: Vec<BudgetHeld>,
}

/// A bound a term reads.
#[derive(Debug, Clone, Serialize)]
pub struct BoundRead {
    /// The bound as the term prints it: `|known|`, or a limit's name.
    pub name: String,
    pub value: Option<u64>,
}

/// A budget a term is held to.
#[derive(Debug, Clone, Serialize)]
pub struct BudgetHeld {
    pub ticks: u64,
    /// Where it comes from: `declared` by the document, the `default` of its
    /// kind, or the `deployment`'s budget of a reaction.
    pub from: &'static str,
    /// Whether the term's value is within it: `None` where the term has no
    /// value.
    pub within: Option<bool>,
    /// The reason the document waives it, where an exemption of its cost does
    /// (docs/adr/0169, D4); a deployment's budget of a reaction is never
    /// waived.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub exempt: Option<String>,
}

/// What a macrostep of a statechart costs.
#[derive(Debug, Clone, Serialize)]
pub struct Macrostep {
    /// The most microsteps a macrostep takes, in decimal; `None` where the
    /// bound of the internal queue gives the macrostep no length.
    pub microsteps: Option<String>,
    /// The most eventless transitions one chain of microsteps takes.
    pub eventless_depth: Option<usize>,
    /// The most internal events a macrostep takes, in decimal.
    pub internal_events: Option<String>,
    /// Why a macrostep has no length, where it has none.
    pub unbounded: Option<String>,
    /// What the microstep that starts a macrostep costs at most, with the
    /// selection that ends it ([`MacrostepCost::first`]).
    pub first_microstep: String,
    /// What the microsteps after the first run at most once between them, and
    /// cost for it ([`MacrostepCost::once`]).
    pub later_once: String,
    /// What each microstep after the first costs at most besides
    /// ([`MacrostepCost::later`]).
    pub later_microstep: String,
    /// What a macrostep costs; `None` where it has no length.
    pub cost: Option<Cost>,
    /// What says that no budget is judged at this build, and why, where a
    /// macrostep has no length; `None` where it has a cost.
    pub unjudged: Option<Unjudged>,
    /// What each transition costs when it is tested and taken.
    pub transitions: Vec<Transition>,
}

/// That a macrostep of no length is held to no budget at this build.
#[derive(Debug, Clone, Serialize)]
pub struct Unjudged {
    /// Each budget a macrostep with a length would be held to, none of them
    /// judged.
    pub budgets: Vec<BudgetHeld>,
    /// Whether the budget the document declares is judged at a build of lower
    /// limits, the limits of this one being all that leaves the macrostep with no
    /// length ([`MacrostepCost::judged_at_lower_limits`]).
    pub at_lower_limits: bool,
    /// Why none is judged.
    pub why: String,
}

/// What one transition costs when it is tested and taken.
#[derive(Debug, Clone, Serialize)]
pub struct Transition {
    pub state: String,
    /// The event descriptor it takes, empty for an eventless one.
    pub event: String,
    /// Its place among the state's transitions.
    pub index: usize,
    pub term: String,
    pub value: Option<String>,
}

/// The cost listing of `documents`, in the order they are given, each
/// statechart read as the variant `features` select, or as written where they
/// are `None`; or the parser's refusal of a document, or one that cannot be
/// read (`formal/declaration`). The listing names `generator`, the digest of
/// the sources of the generator that computes it.
pub fn derive(
    generator: &'static str,
    documents: &[PathBuf],
    features: Option<&[String]>,
    reading: document_model::Reading<'_>,
) -> Result<Listing, Unread> {
    let mut listing = Listing {
        listing: LISTING,
        v: VERSION,
        generator,
        features: features.map(<[String]>::to_vec),
        documents: Vec::new(),
    };
    for path in documents {
        let shown = path.to_string_lossy().into_owned();
        let text = crate::confine::read_to_string(path).map_err(|e| {
            Unread::Formal(FormalError::Declaration {
                manifest: shown.clone(),
                problems: vec![format!("cannot be read: {e}")],
            })
        })?;
        let base_dir = path.parent().unwrap_or_else(|| Path::new("."));
        // A root that cannot be read is read as a statechart, whose parser
        // refuses it with its own diagnostic.
        let kind = DocumentKind::of(&text).map_or("statechart", |kind| kind.name);
        let mut document = Document {
            document: shown.clone(),
            kind,
            call: None,
            macrostep: None,
        };
        if kind == "statechart" {
            let model = document_model::read_document(&shown, reading.with_features(features))?;
            let cost = MacrostepCost::of(&model, base_dir);
            document.macrostep = Some(macrostep(&cost, &model));
        } else {
            let parsed = crate::forge::parser::parse_forge_with_imports(
                &text,
                DocumentLabel::for_input_path(&shown),
            )?;
            if let Some(parsed) = parsed {
                if let Some(ImportCost::Algorithm(call)) =
                    cost_term::document_cost(&parsed.document, &parsed.imports, base_dir)
                {
                    let exempt = match &parsed.document {
                        ForgeDocument::Algorithm(algorithm) => {
                            exemption::of(&algorithm.signature.exemptions, exemption::COST)
                        }
                        _ => None,
                    };
                    document.call = Some(held(&call.term, &[Budget::Call(call.budget)], exempt));
                }
            }
        }
        listing.documents.push(document);
    }
    Ok(listing)
}

/// The listing of a macrostep of `model` that costs `cost`.
fn macrostep(cost: &MacrostepCost, model: &crate::model::SCXMLModel) -> Macrostep {
    let mut budgets = vec![Budget::Macrostep(
        model.budget.as_ref().map(|budget| budget.ticks),
    )];
    budgets.extend(model.reaction_budget.map(Budget::Reaction));
    let exempt = exemption::of(&model.exemptions, exemption::COST);
    let (microsteps, eventless_depth, internal_events, unbounded) = match &cost.length {
        Ok(length) => (
            Some(length.microsteps().to_string()),
            Some(length.eventless_depth),
            Some(length.internal_events.to_string()),
            None,
        ),
        Err(why) => (None, None, None, Some(why.clone())),
    };
    Macrostep {
        microsteps,
        eventless_depth,
        internal_events,
        unbounded,
        first_microstep: cost.first.to_string(),
        later_once: cost.once.to_string(),
        later_microstep: cost.later.to_string(),
        cost: cost.term().map(|term| held(&term, &budgets, exempt)),
        unjudged: cost.length.as_ref().err().map(|why| Unjudged {
            budgets: held_to(None, &budgets, exempt),
            at_lower_limits: cost.judged_at_lower_limits(model),
            why: why.clone(),
        }),
        transitions: cost
            .transitions
            .iter()
            .map(|transition| Transition {
                state: transition.state.clone(),
                event: transition.event.clone(),
                index: transition.index,
                term: transition.term.to_string(),
                value: transition.term.at_build().map(|value| value.to_string()),
            })
            .collect(),
    }
}

/// `term` held to each of `budgets`, the document's own waived by `exempt`
/// where it names one.
fn held(term: &Term, budgets: &[Budget], exempt: Option<&Exemption>) -> Cost {
    let value = term.at_build();
    Cost {
        term: term.to_string(),
        value: value.map(|value| value.to_string()),
        bounds: term
            .atoms()
            .into_iter()
            .map(|atom| BoundRead {
                name: atom.to_string(),
                value: atom.at_build().and_then(|value| u64::try_from(value).ok()),
            })
            .collect(),
        budgets: held_to(value, budgets, exempt),
    }
}

/// Each of `budgets` with whether a cost of `value` is within it, none of them
/// judged where the cost has no value; the document's own waived by `exempt`
/// where it names one.
fn held_to(value: Option<u128>, budgets: &[Budget], exempt: Option<&Exemption>) -> Vec<BudgetHeld> {
    budgets
        .iter()
        .map(|&budget| BudgetHeld {
            ticks: budget.ticks(),
            from: match budget {
                Budget::Call(Some(_)) | Budget::Macrostep(Some(_)) => "declared",
                Budget::Call(None) | Budget::Macrostep(None) => "default",
                Budget::Reaction(_) => "deployment",
            },
            within: value.map(|value| value <= u128::from(budget.ticks())),
            exempt: match budget {
                Budget::Reaction(_) => None,
                Budget::Call(_) | Budget::Macrostep(_) => {
                    exempt.map(|exemption| exemption.reason.clone())
                }
            },
        })
        .collect()
}

/// The lines a person reads of `listing`: each document with what a call or a
/// macrostep of it costs, each transition of a statechart, and the count of
/// what is past a budget.
pub fn listing(listing: &Listing) -> Vec<String> {
    let mut lines = Vec::new();
    let mut past = 0usize;
    let mut cost_line = |lines: &mut Vec<String>, what: &str, cost: &Cost| {
        let value = cost.value.as_deref().unwrap_or("no value at this build");
        let budgets: Vec<String> = cost
            .budgets
            .iter()
            .map(|budget| {
                let verdict = match (budget.within, &budget.exempt) {
                    (Some(true), _) => "within",
                    (Some(false), Some(_)) => "past, and exempt from,",
                    (Some(false), None) => {
                        past += 1;
                        "past"
                    }
                    (None, _) => "not judged against",
                };
                let reason = budget
                    .exempt
                    .as_ref()
                    .map(|reason| format!(" (exempt: {reason})"))
                    .unwrap_or_default();
                format!(
                    "{verdict} the {} budget, {}{reason}",
                    budget.from, budget.ticks
                )
            })
            .collect();
        lines.push(format!(
            "  {what} costs at most {} ticks: {value}; {}",
            cost.term,
            budgets.join("; ")
        ));
    };
    for document in &listing.documents {
        lines.push(format!(
            "{} (sce:kind=\"{}\")",
            document.document, document.kind
        ));
        if let Some(call) = &document.call {
            cost_line(&mut lines, "a call", call);
        }
        if let Some(macrostep) = &document.macrostep {
            match (&macrostep.microsteps, &macrostep.unbounded) {
                (Some(microsteps), _) => lines.push(format!(
                    "  a macrostep takes at most {microsteps} microstep(s): the first at most {} \
                     ticks, what runs once after it at most {}, each after it at most {}",
                    macrostep.first_microstep, macrostep.later_once, macrostep.later_microstep
                )),
                (None, Some(why)) => lines.push(format!("  a macrostep has no length: {why}")),
                (None, None) => {}
            }
            if let Some(unjudged) = &macrostep.unjudged {
                let budgets: Vec<String> = unjudged
                    .budgets
                    .iter()
                    .map(|budget| format!("the {} budget, {}", budget.from, budget.ticks))
                    .collect();
                lines.push(format!(
                    "  not judged at this build against {}: {}",
                    budgets.join(" and "),
                    if unjudged.at_lower_limits {
                        "its limits let the internal queue hold more than a queue counts, and \
                         a build of lower limits is held to the declared one"
                    } else {
                        "a macrostep of no length has no cost"
                    }
                ));
            }
            if let Some(cost) = &macrostep.cost {
                cost_line(&mut lines, "a macrostep", cost);
            }
            for transition in &macrostep.transitions {
                lines.push(format!(
                    "    {} on `{}` (transition {}): {}, {}",
                    transition.state,
                    transition.event,
                    transition.index,
                    transition.term,
                    transition
                        .value
                        .as_deref()
                        .unwrap_or("no value at this build")
                ));
            }
        }
    }
    lines.push(format!(
        "{} document(s), {past} cost(s) past a budget",
        listing.documents.len()
    ));
    lines
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    /// One change of a valid listing the schema must refuse, by what it breaks.
    type Mutation = (&'static str, fn(&mut Value));

    /// The generator the listings of these tests are computed by.
    const WRITER: &str = "00112233445566778899aabbccddeeff00112233445566778899aabbccddeeff";

    /// What `tests/fixtures/cost_budget/pairs.scxml` costs a call: a walk of
    /// `known` inside a walk of `known`, at the 4096 bytes it states.
    const PAIRS_TERM: &str = "7*|known|^2 + 3*|known| + 6";
    const PAIRS_CALL: u128 = 7 * 4096 * 4096 + 3 * 4096 + 6;

    fn fixture(name: &str) -> PathBuf {
        Path::new(crate::PACKAGE_DIR)
            .join("tests/fixtures/cost_budget")
            .join(format!("{name}.scxml"))
    }

    /// The listing of the fixtures `names`, read as written.
    fn listed(names: &[&str]) -> Listing {
        let paths: Vec<PathBuf> = names.iter().copied().map(fixture).collect();
        match derive(WRITER, &paths, None, document_model::Reading::default()) {
            Ok(listing) => listing,
            Err(Unread::Document(refused)) => panic!("{names:?} is refused: {refused:?}"),
            Err(Unread::Formal(err)) => panic!("{names:?} is not read: {err}"),
        }
    }

    /// An algorithm past the default of a call, the same body under the budget
    /// it declares, and a machine whose transition calls that body.
    fn three() -> Listing {
        listed(&["pairs", "pairs_budgeted", "macrostep_pairs"])
    }

    fn schema() -> Value {
        serde_json::from_str(include_str!(
            "../../../../../schemas/sce-costs.v1.schema.json"
        ))
        .expect("the costs schema is JSON")
    }

    fn validator(schema: &Value) -> jsonschema::JSONSchema {
        jsonschema::JSONSchema::options()
            .with_draft(jsonschema::Draft::Draft7)
            .compile(schema)
            .expect("the costs schema compiles")
    }

    #[test]
    fn schema_file_declares_status() {
        assert_eq!(
            schema()["x-sce-schema-status"].as_str(),
            Some(COSTS_SCHEMA_STATUS),
            "schemas/sce-costs.v1.schema.json x-sce-schema-status disagrees with \
             COSTS_SCHEMA_STATUS; SCE_WIRE_CONTRACTS.md requires one commit to move both",
        );
    }

    /// Turns red if a call is listed with another term, value or budget than
    /// the generator judges it by (`held` and `Budget::ticks`), or the listing
    /// leaves its schema.
    #[test]
    fn a_listing_validates_against_the_wire_schema() {
        let listing = three();
        assert_eq!(listing.documents.len(), 3);
        let pairs = listing.documents[0]
            .call
            .as_ref()
            .expect("an algorithm is listed with a call");
        assert_eq!(listing.documents[0].kind, "algorithm");
        assert_eq!(pairs.term, PAIRS_TERM);
        assert_eq!(
            pairs.value.as_deref(),
            Some(PAIRS_CALL.to_string().as_str())
        );
        assert_eq!(pairs.bounds.len(), 1);
        assert_eq!(pairs.bounds[0].name, "|known|");
        assert_eq!(pairs.bounds[0].value, Some(4096));
        assert_eq!(pairs.budgets.len(), 1);
        assert_eq!(pairs.budgets[0].from, "default");
        assert_eq!(pairs.budgets[0].ticks, cost_term::DEFAULT_CALL_BUDGET);
        assert_eq!(pairs.budgets[0].within, Some(false));

        let budgeted = listing.documents[1]
            .call
            .as_ref()
            .expect("an algorithm is listed with a call");
        assert_eq!(budgeted.term, PAIRS_TERM);
        assert_eq!(budgeted.budgets.len(), 1);
        assert_eq!(budgeted.budgets[0].from, "declared");
        assert_eq!(budgeted.budgets[0].ticks, 1 << 27);
        assert_eq!(budgeted.budgets[0].within, Some(true));

        let schema = schema();
        let instance = serde_json::to_value(&listing).expect("the listing is JSON");
        let found: Vec<String> = match validator(&schema).validate(&instance) {
            Ok(()) => Vec::new(),
            Err(errors) => errors.map(|e| e.to_string()).collect(),
        };
        assert!(found.is_empty(), "{found:?}");
        assert_eq!(
            schema["properties"]["v"]["const"].as_u64(),
            Some(u64::from(VERSION))
        );
    }

    /// Turns red if a macrostep is listed with another length, cost or budget
    /// than `MacrostepCost` gives it, or a transition is left out
    /// (`macrostep` in this module).
    #[test]
    fn a_macrostep_is_listed_with_its_length_its_transitions_and_its_budgets() {
        let listing = listed(&["macrostep_pairs", "macrostep_pairs_budgeted"]);
        let machine = listing.documents[0]
            .macrostep
            .as_ref()
            .expect("a statechart is listed with a macrostep");
        assert_eq!(listing.documents[0].kind, "statechart");
        assert!(listing.documents[0].call.is_none());
        assert_eq!(machine.microsteps.as_deref(), Some("1"));
        assert_eq!(machine.eventless_depth, Some(0));
        assert_eq!(machine.internal_events.as_deref(), Some("0"));
        assert!(machine.unbounded.is_none());
        let taken = machine
            .transitions
            .iter()
            .find(|transition| transition.state == "idle" && transition.event == "check")
            .expect("the transition is listed");
        let call: u128 = taken
            .value
            .as_deref()
            .expect("the transition's term has a value")
            .parse()
            .expect("a value is a decimal number");
        assert!(call > PAIRS_CALL, "{} is {call}", taken.term);
        let cost = machine
            .cost
            .as_ref()
            .expect("a macrostep with a length has a cost");
        let value: u128 = cost
            .value
            .as_deref()
            .expect("the macrostep's term has a value")
            .parse()
            .expect("a value is a decimal number");
        assert!(
            value >= call,
            "the macrostep, {value}, costs the transition, {call}"
        );
        assert_eq!(
            cost.budgets.len(),
            1,
            "no deployment, no budget of a reaction"
        );
        assert_eq!(cost.budgets[0].from, "default");
        assert_eq!(cost.budgets[0].ticks, cost_term::DEFAULT_MACROSTEP_BUDGET);
        assert_eq!(cost.budgets[0].within, Some(false));

        let declared = listing.documents[1]
            .macrostep
            .as_ref()
            .and_then(|machine| machine.cost.as_ref())
            .expect("the budgeted machine has a cost");
        assert_eq!(declared.budgets.len(), 1);
        assert_eq!(declared.budgets[0].from, "declared");
        assert_eq!(declared.budgets[0].ticks, 1 << 28);
        assert_eq!(declared.budgets[0].within, Some(true));
    }

    /// Turns red if the schema accepts a listing the generator never writes:
    /// each case changes one field of a listing first shown valid.
    #[test]
    fn the_costs_schema_rejects_what_the_generator_does_not_write() {
        let schema = schema();
        let held = validator(&schema);
        let valid = serde_json::to_value(three()).expect("the listing is JSON");
        assert!(
            held.validate(&valid).is_ok(),
            "the control listing must be valid, or a refusal below shows nothing"
        );
        let cases: [Mutation; 8] = [
            ("a listing without the generator stamp", |m| {
                m.as_object_mut()
                    .expect("a listing is an object")
                    .remove("generator");
            }),
            ("another version", |m| m["v"] = serde_json::json!(2)),
            ("a budget from nowhere the generator names", |m| {
                m["documents"][0]["call"]["budgets"][0]["from"] = serde_json::json!("hoped");
            }),
            ("a value that is no decimal number", |m| {
                m["documents"][0]["call"]["value"] = serde_json::json!("many");
            }),
            ("a budget of no ticks", |m| {
                m["documents"][0]["call"]["budgets"][0]["ticks"] = serde_json::json!(0);
            }),
            ("a member the listing does not have", |m| {
                m["note"] = serde_json::json!("x");
            }),
            ("a macrostep that does not say whether it is judged", |m| {
                m["documents"][2]["macrostep"]
                    .as_object_mut()
                    .expect("a macrostep is an object")
                    .remove("unjudged");
            }),
            ("a macrostep with no transitions member", |m| {
                m["documents"][2]["macrostep"]
                    .as_object_mut()
                    .expect("a macrostep is an object")
                    .remove("transitions");
            }),
        ];
        for (case, change) in cases {
            let mut changed = valid.clone();
            change(&mut changed);
            assert!(held.validate(&changed).is_err(), "{case} must be refused");
        }
    }

    /// Turns red if the lines a person reads drop a cost's term, its value, a
    /// verdict against a budget, or the count of what is past one
    /// (`listing`).
    #[test]
    fn the_lines_name_each_cost_and_count_what_is_past_a_budget() {
        let lines = listing(&three());
        assert!(
            lines.contains(&format!(
                "  a call costs at most {PAIRS_TERM} ticks: {PAIRS_CALL}; past the default \
                 budget, {}",
                cost_term::DEFAULT_CALL_BUDGET
            )),
            "{lines:#?}"
        );
        assert!(
            lines.contains(&format!(
                "  a call costs at most {PAIRS_TERM} ticks: {PAIRS_CALL}; within the declared \
                 budget, {}",
                1u64 << 27
            )),
            "{lines:#?}"
        );
        assert!(
            lines.iter().any(|line| line
                .starts_with("  a macrostep takes at most 1 microstep(s): the first at most ")),
            "{lines:#?}"
        );
        assert!(
            lines
                .iter()
                .any(|line| line.starts_with("    idle on `check` (transition 0): ")),
            "{lines:#?}"
        );
        assert_eq!(
            lines.last().map(String::as_str),
            Some("3 document(s), 2 cost(s) past a budget")
        );
    }
}
