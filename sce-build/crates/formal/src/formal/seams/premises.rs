// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! The premises a judgement of seams rests on and no seam judges, and the
//! assumptions a manifest names them by (docs/adr/0238, D3).
//!
//! The judge lists every premise no seam covers (docs/adr/0170, the amendment
//! of order step 6, item 10, and the amendment of order step 4, item 6): an
//! `<sce:action>` of a statechart that imports no seam, a host-run `<invoke>`
//! of another type than `sce:seam`, a seam a statechart imports of which no
//! implementation is declared, and a C11 body, admitted as called from one
//! context at a time. The manifest's `assumed` names a premise by what it is,
//! with the reason it is taken on trust: an exemption explicit, local, reasoned
//! and counted (docs/adr/0169, D4), listed beside the verdicts it stands under
//! (D8). Whether a premise no assumption names refuses the judgement is the
//! policy of the run (`--refuse-premises`, the one a deployment's build asks
//! for); what the judge finds is the same either way.
//!
//! The list only shrinks ([`grown`]): a build has no base to compare a manifest
//! with, so the judge a landing runs over the candidate's commits holds it to
//! the base's (`super::super::isolation`).

use std::collections::BTreeSet;
use std::fmt;
use std::path::Path;

use serde_json::Value;

use super::{lexical, statecharts_of, text_of, Implementation, Lane, Manifest, C11};

/// The keys an assumption may hold: what names its premise, and its reason.
const KEYS: &[&str] = &["statechart", "act", "invocation", "seam", "body", "reason"];

/// The keys that name a premise of a statechart, beside the statechart.
const OF_A_STATECHART: &[&str] = &["act", "invocation", "seam"];

/// The key that names a C11 body's premise, of no statechart.
const BODY: &str = "body";

/// A premise no seam judges, by what it is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Premise {
    /// An `<sce:action>` of a statechart that imports no seam: an operation of
    /// its host's own.
    Act {
        chart: String,
        state: String,
        name: String,
    },
    /// A host-run `<invoke>` of another type than `sce:seam`.
    Invocation {
        chart: String,
        state: String,
        kind: String,
        id: String,
    },
    /// A seam a statechart imports, by its document from the work tree's
    /// root, of which no implementation is declared.
    Seam {
        chart: String,
        seam: String,
        alias: String,
    },
    /// A C11 body, admitted as called from one context at a time, which
    /// nothing in C11 holds it to.
    Body { file: String },
}

impl Premise {
    /// What an assumption names it by: the act, the invocation's type or the
    /// seam of a statechart, wherever in it they stand, or the body.
    pub fn named(&self) -> Named {
        match self {
            Premise::Act { chart, name, .. } => Named::Act {
                chart: chart.clone(),
                name: name.clone(),
            },
            Premise::Invocation { chart, kind, .. } => Named::Invocation {
                chart: chart.clone(),
                kind: kind.clone(),
            },
            Premise::Seam { chart, seam, .. } => Named::Seam {
                chart: chart.clone(),
                seam: seam.clone(),
            },
            Premise::Body { file } => Named::Body { file: file.clone() },
        }
    }
}

impl fmt::Display for Premise {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Premise::Act { chart, state, name } => write!(
                f,
                "{chart}: <sce:action name=\"{name}\"> in the state {state}: a host operation no seam covers"
            ),
            Premise::Invocation {
                chart,
                state,
                kind,
                id,
            } => write!(
                f,
                "{chart}: <invoke type=\"{kind}\" id=\"{id}\"> in the state {state}: a host-run invocation no seam covers"
            ),
            Premise::Seam { chart, seam, alias } => write!(
                f,
                "{chart}: the seam {seam}, imported as {alias}: no implementation of it is declared"
            ),
            Premise::Body { file } => f.write_str(&crate::formal::seam_rule_c11::premise(file)),
        }
    }
}

/// A premise as an assumption names it.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Named {
    /// Every `<sce:action>` of the name in the statechart.
    Act { chart: String, name: String },
    /// Every host-run `<invoke>` of the type in the statechart.
    Invocation { chart: String, kind: String },
    /// The seam the statechart imports, by its document from the work tree's
    /// root.
    Seam { chart: String, seam: String },
    /// The C11 body, by its file.
    Body { file: String },
}

impl fmt::Display for Named {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Named::Act { chart, name } => write!(f, "{chart}: the act {name}"),
            Named::Invocation { chart, kind } => {
                write!(f, "{chart}: the invocation of type {kind}")
            }
            Named::Seam { chart, seam } => write!(f, "{chart}: the seam {seam}"),
            Named::Body { file } => write!(f, "the body {file}"),
        }
    }
}

/// A premise the manifest takes on trust, and the reason it gives.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Assumption {
    pub named: Named,
    pub reason: String,
}

/// The premise each C11 body of `implementations` is admitted under, in their
/// order.
pub fn of_bodies<'a>(
    implementations: impl IntoIterator<Item = &'a Implementation>,
) -> Vec<Premise> {
    implementations
        .into_iter()
        .filter(|implementation| matches!(implementation.lane, Lane::C11 { .. }))
        .map(|implementation| Premise::Body {
            file: implementation.file.clone(),
        })
        .collect()
}

/// The text `key` of an assumption holds, where it holds one; None, with the
/// problem, where it holds anything else, and None where it holds nothing.
fn word(
    fields: &serde_json::Map<String, Value>,
    key: &str,
    problems: &mut Vec<String>,
) -> Option<String> {
    let value = fields.get(key)?;
    match value.as_str() {
        Some(text) if !text.is_empty() && !text.contains(char::is_whitespace) => {
            Some(text.to_string())
        }
        _ => {
            problems.push(format!(
                "{key} is {value}, and what it names is a text of at least one character, with no space"
            ));
            None
        }
    }
}

/// One entry of `assumed`, read; or what is wrong with its shape, every
/// problem at once.
fn read(entry: &Value) -> Result<Assumption, Vec<String>> {
    let Some(fields) = entry.as_object() else {
        return Err(vec![format!(
            "{entry} is no assumption: an object that names a premise and gives its reason"
        )]);
    };
    let mut problems: Vec<String> = fields
        .keys()
        .filter(|key| !KEYS.contains(&key.as_str()))
        .map(|key| format!("unknown key {key}"))
        .collect();
    let naming: Vec<&str> = OF_A_STATECHART
        .iter()
        .copied()
        .chain([BODY])
        .filter(|key| fields.contains_key(*key))
        .collect();
    let named = match naming.as_slice() {
        [] => {
            problems.push(
                "names no premise: the act, the invocation or the seam of a statechart, or a C11 body"
                    .to_string(),
            );
            None
        }
        [key] if *key == BODY => {
            let file = word(fields, BODY, &mut problems);
            if fields.contains_key("statechart") {
                problems.push(
                    "names a body and a statechart, and a body is of no statechart".to_string(),
                );
                None
            } else {
                file.map(|file| Named::Body { file })
            }
        }
        [key] => {
            let value = word(fields, key, &mut problems);
            let chart = word(fields, "statechart", &mut problems);
            if !fields.contains_key("statechart") {
                problems.push(format!(
                    "names the {key} {} of no statechart",
                    value.as_deref().unwrap_or("")
                ));
            }
            match (chart, value) {
                (Some(chart), Some(name)) if *key == "act" => Some(Named::Act { chart, name }),
                (Some(chart), Some(kind)) if *key == "invocation" => {
                    Some(Named::Invocation { chart, kind })
                }
                (Some(chart), Some(seam)) => Some(Named::Seam {
                    chart,
                    seam: lexical(Path::new(&seam)),
                }),
                _ => None,
            }
        }
        many => {
            problems.push(format!(
                "names {}, and an assumption names one premise",
                many.join(" and ")
            ));
            None
        }
    };
    let reason = match fields.get("reason").and_then(Value::as_str).map(str::trim) {
        Some(reason) if !reason.is_empty() => Some(reason.to_string()),
        _ => {
            problems.push(
                "gives no reason, and a premise is taken on trust only for the reason it gives (docs/adr/0169, D4)"
                    .to_string(),
            );
            None
        }
    };
    match (named, reason) {
        (Some(named), Some(reason)) if problems.is_empty() => Ok(Assumption { named, reason }),
        _ => Err(problems),
    }
}

/// What is wrong with the manifest's `assumed`, every problem at once, in the
/// order of its entries: an entry of another shape, a premise of a statechart
/// the manifest does not name, a body of no C11 implementation it declares,
/// and a premise named twice. Whether an assumption names a premise the judge
/// finds is answered once the statecharts are read ([`held`]).
pub fn problems(manifest: &Manifest) -> Vec<String> {
    let entries = match &manifest.assumed {
        None => return Vec::new(),
        Some(Value::Array(entries)) => entries,
        Some(other) => {
            return vec![format!(
                "the manifest's assumed is {other}, and what it holds is a list of assumptions, each a premise named with its reason"
            )]
        }
    };
    let charts: BTreeSet<String> = statecharts_of(manifest).into_iter().collect();
    let bodies: BTreeSet<String> = manifest
        .implementations
        .iter()
        .filter(|entry| text_of(entry, "lane").as_deref() == Some(C11))
        .filter_map(|entry| text_of(entry, "file"))
        .collect();
    let mut seen: BTreeSet<Named> = BTreeSet::new();
    let mut problems = Vec::new();
    for (at, entry) in entries.iter().enumerate() {
        let assumption = match read(entry) {
            Ok(assumption) => assumption,
            Err(found) => {
                problems.extend(
                    found
                        .into_iter()
                        .map(|problem| format!("assumption {}: {problem}", at + 1)),
                );
                continue;
            }
        };
        let named = &assumption.named;
        match named {
            Named::Body { file } if !bodies.contains(file) => problems.push(format!(
                "{named}: assumed, and it is the body of no C11 implementation the manifest declares, which alone is admitted under a premise"
            )),
            Named::Act { chart, .. } | Named::Invocation { chart, .. } | Named::Seam { chart, .. }
                if !charts.contains(chart) =>
            {
                problems.push(format!(
                    "{named}: assumed, and the manifest's statecharts do not name {chart}, so no premise of it is read"
                ))
            }
            _ => {}
        }
        if !seen.insert(named.clone()) {
            problems.push(format!("{named}: assumed twice"));
        }
    }
    problems
}

/// The assumptions of a manifest its declaration admits, in their order.
pub fn assumptions(manifest: &Manifest) -> Vec<Assumption> {
    manifest
        .assumed
        .as_ref()
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|entry| read(entry).ok())
        .collect()
}

/// The premises a judgement found, each with the reason an assumption gives
/// it, and the assumptions that name no premise it found.
#[derive(Debug)]
pub struct Held<'a> {
    /// Each premise, in the order found, with the reason it is assumed for,
    /// or None where no assumption names it.
    pub premises: Vec<(&'a Premise, Option<&'a str>)>,
    /// Each assumption no premise found answers, in the order of the
    /// manifest.
    pub stale: Vec<&'a Assumption>,
}

/// Hold `premises`, the ones a judgement found, to `assumptions`, the
/// manifest's.
pub fn held<'a>(premises: &'a [Premise], assumptions: &'a [Assumption]) -> Held<'a> {
    let found: BTreeSet<Named> = premises.iter().map(Premise::named).collect();
    Held {
        premises: premises
            .iter()
            .map(|premise| {
                let named = premise.named();
                let reason = assumptions
                    .iter()
                    .find(|assumption| assumption.named == named)
                    .map(|assumption| assumption.reason.as_str());
                (premise, reason)
            })
            .collect(),
        stale: assumptions
            .iter()
            .filter(|assumption| !found.contains(&assumption.named))
            .collect(),
    }
}

/// Why `assumption`, which names no premise the judge found, is refused: an
/// exemption that waives nothing hides the next premise of its name.
pub fn stale(assumption: &Assumption) -> String {
    format!(
        "{}: assumed, and the judge finds no such premise: take the assumption off",
        assumption.named
    )
}

/// Each assumption of `candidate` whose premise none of `base` names, in the
/// order of the candidate's manifest, as a refusal says it: the list only
/// shrinks, as a grandfather list does (docs/adr/0169, D9). An assumption is its
/// premise, so one whose reason is reworded is not a new one.
pub fn grown(candidate: &[Assumption], base: &[Assumption]) -> Vec<String> {
    let held: BTreeSet<&Named> = base.iter().map(|assumption| &assumption.named).collect();
    candidate
        .iter()
        .filter(|assumption| !held.contains(&assumption.named))
        .map(|assumption| {
            format!(
                "{}: assumed here ({}) and not at the base: the list of assumptions only shrinks",
                assumption.named, assumption.reason
            )
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// A manifest of one statechart and one C11 body, with `assumed` as given.
    fn manifest(assumed: Value) -> Manifest {
        let text = json!({
            "v": 1,
            "implementations": [{
                "seam": "seams/link_tx.scxml",
                "lane": "c11",
                "prefix": "link_tx",
                "file": "cbody/link_tx.c",
                "interface": "cbody/generated/link_tx.h",
                "mutants": [{"breaks": "b", "from": "f", "to": "t"}]
            }],
            "statecharts": ["charts/acting.scxml"],
            "assumed": assumed
        });
        super::super::parse(&text.to_string()).expect("a manifest")
    }

    fn act(name: &str) -> Premise {
        Premise::Act {
            chart: "charts/acting.scxml".to_string(),
            state: "waiting".to_string(),
            name: name.to_string(),
        }
    }

    /// Turns red if an assumption of each kind, with its reason, is not read
    /// as the premise it names, or if a seam is named otherwise than the
    /// judge names the seam a statechart imports (from the work tree's root,
    /// with `.` and `..` taken out).
    #[test]
    fn an_assumption_of_each_kind_is_read_as_the_premise_it_names() {
        let read = manifest(json!([
            {"statechart": "charts/acting.scxml", "act": "notify", "reason": "the host logs"},
            {"statechart": "charts/acting.scxml", "invocation": "x-app-host", "reason": "r"},
            {"statechart": "charts/acting.scxml", "seam": "charts/./stock.scxml", "reason": "r"},
            {"body": "cbody/link_tx.c", "reason": "one thread calls it"}
        ]));
        assert_eq!(problems(&read), Vec::<String>::new());
        let named: Vec<String> = assumptions(&read)
            .iter()
            .map(|assumption| format!("{}; {}", assumption.named, assumption.reason))
            .collect();
        assert_eq!(
            named,
            [
                "charts/acting.scxml: the act notify; the host logs",
                "charts/acting.scxml: the invocation of type x-app-host; r",
                "charts/acting.scxml: the seam charts/stock.scxml; r",
                "the body cbody/link_tx.c; one thread calls it",
            ]
        );
    }

    /// Turns red if an assumption of another shape is admitted: each case
    /// breaks one thing of an assumption the declaration admits, and is
    /// refused naming it.
    #[test]
    fn an_assumption_names_one_premise_and_gives_its_reason() {
        let refused = |entry: Value| problems(&manifest(json!([entry])));
        assert_eq!(
            refused(json!({"statechart": "charts/acting.scxml", "act": "notify"})),
            ["assumption 1: gives no reason, and a premise is taken on trust only for the reason it gives (docs/adr/0169, D4)"]
        );
        assert_eq!(
            refused(json!({"statechart": "charts/acting.scxml", "act": "notify", "reason": "  "})),
            ["assumption 1: gives no reason, and a premise is taken on trust only for the reason it gives (docs/adr/0169, D4)"]
        );
        assert_eq!(
            refused(json!({"statechart": "charts/acting.scxml", "reason": "r"})),
            ["assumption 1: names no premise: the act, the invocation or the seam of a statechart, or a C11 body"]
        );
        assert_eq!(
            refused(
                json!({"statechart": "charts/acting.scxml", "act": "notify", "invocation": "x", "reason": "r"})
            ),
            ["assumption 1: names act and invocation, and an assumption names one premise"]
        );
        assert_eq!(
            refused(json!({"act": "notify", "reason": "r"})),
            ["assumption 1: names the act notify of no statechart"]
        );
        assert_eq!(
            refused(
                json!({"statechart": "charts/acting.scxml", "body": "cbody/link_tx.c", "reason": "r"})
            ),
            ["assumption 1: names a body and a statechart, and a body is of no statechart"]
        );
        assert_eq!(
            refused(json!({"statechart": "charts/acting.scxml", "act": "two words", "reason": "r"})),
            ["assumption 1: act is \"two words\", and what it names is a text of at least one character, with no space"]
        );
        assert_eq!(
            refused(
                json!({"statechart": "charts/acting.scxml", "act": "notify", "why": "r", "reason": "r"})
            ),
            ["assumption 1: unknown key why"]
        );
        assert_eq!(
            refused(json!("charts/acting.scxml")),
            ["assumption 1: \"charts/acting.scxml\" is no assumption: an object that names a premise and gives its reason"]
        );
        assert_eq!(
            problems(&manifest(json!({"act": "notify"}))),
            ["the manifest's assumed is {\"act\":\"notify\"}, and what it holds is a list of assumptions, each a premise named with its reason"]
        );
    }

    /// Turns red if an assumption is admitted of what the manifest holds no
    /// premise of: a statechart it does not name, a body of no C11
    /// implementation, or a premise named twice.
    #[test]
    fn an_assumption_names_a_premise_of_what_the_manifest_declares() {
        assert_eq!(
            problems(&manifest(json!([
                {"statechart": "charts/other.scxml", "act": "notify", "reason": "r"},
                {"body": "cbody/other.c", "reason": "r"},
                {"statechart": "charts/acting.scxml", "act": "notify", "reason": "r"},
                {"statechart": "charts/acting.scxml", "act": "notify", "reason": "again"}
            ]))),
            [
                "charts/other.scxml: the act notify: assumed, and the manifest's statecharts do not name charts/other.scxml, so no premise of it is read",
                "the body cbody/other.c: assumed, and it is the body of no C11 implementation the manifest declares, which alone is admitted under a premise",
                "charts/acting.scxml: the act notify: assumed twice",
            ]
        );
    }

    /// Turns red if a premise an assumption names is not given its reason, if
    /// one no assumption names is given one, or if an assumption that names
    /// no premise found is not answered as stale: an act is named by its
    /// statechart and its name, in whatever state it stands.
    #[test]
    fn each_premise_is_held_to_the_assumption_that_names_it() {
        let found = [
            act("notify"),
            Premise::Act {
                chart: "charts/acting.scxml".to_string(),
                state: "done".to_string(),
                name: "notify".to_string(),
            },
            act("record"),
            Premise::Body {
                file: "cbody/link_tx.c".to_string(),
            },
        ];
        let assumed = [
            Assumption {
                named: act("notify").named(),
                reason: "the host logs".to_string(),
            },
            Assumption {
                named: act("erase").named(),
                reason: "gone".to_string(),
            },
        ];
        let held = held(&found, &assumed);
        let reasons: Vec<Option<&str>> = held.premises.iter().map(|(_, reason)| *reason).collect();
        assert_eq!(
            reasons,
            [Some("the host logs"), Some("the host logs"), None, None]
        );
        let stale: Vec<String> = held.stale.iter().copied().map(super::stale).collect();
        assert_eq!(
            stale,
            ["charts/acting.scxml: the act erase: assumed, and the judge finds no such premise: take the assumption off"]
        );
    }

    /// Turns red if an assumption the base does not have is let through, if one
    /// it has is refused (for a reason reworded, or for another place in the
    /// list), or if one taken off is.
    #[test]
    fn an_assumption_the_base_does_not_have_is_new_and_a_reason_reworded_is_not() {
        let assumed = |name: &str, reason: &str| Assumption {
            named: act(name).named(),
            reason: reason.to_string(),
        };
        let base = [assumed("notify", "the host logs"), assumed("erase", "r")];
        assert_eq!(
            grown(
                &[assumed("record", "it is asked"), assumed("notify", "the host logs it")],
                &base
            ),
            ["charts/acting.scxml: the act record: assumed here (it is asked) and not at the base: the list of assumptions only shrinks"]
        );
        assert_eq!(grown(&base, &base), Vec::<String>::new());
        assert_eq!(grown(&[], &base), Vec::<String>::new());
    }

    /// Turns red if a C11 body is not listed as admitted under its premise,
    /// or a Rust body is, or if the premise of a body is told otherwise than
    /// the rule of C11 states it.
    #[test]
    fn each_c11_body_is_admitted_under_its_premise() {
        let body = |lane: Lane, file: &str| Implementation {
            seam: "seams/link_tx.scxml".to_string(),
            lane,
            file: file.to_string(),
            interface: String::new(),
            mutants: Vec::new(),
            limits: crate::limits::Limits::none(),
            weight: 1,
        };
        let premises = of_bodies(&[
            body(
                Lane::Rust {
                    krate: "bodies".to_string(),
                    ty: "CopyingLinkTx".to_string(),
                },
                "bodies/src/link_tx_bodies.rs",
            ),
            body(
                Lane::C11 {
                    prefix: "link_tx".to_string(),
                    sources: Vec::new(),
                    include: Vec::new(),
                },
                "cbody/link_tx.c",
            ),
        ]);
        assert_eq!(
            premises,
            [Premise::Body {
                file: "cbody/link_tx.c".to_string()
            }]
        );
        assert_eq!(
            premises[0].to_string(),
            crate::formal::seam_rule_c11::premise("cbody/link_tx.c")
        );
    }
}
