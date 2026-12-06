// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2025 newmassrael
//
// Event-set exhaustiveness.
//
// Walks every compound `<state>` and checks that its sibling children
// agree on whether each event is handled. A genuine intent-gap pattern
// emerges when:
//
//   1. The siblings share at least one event in their declared
//      transition vocabulary (the "common ground" precondition), AND
//   2. Some other event is matched by some siblings but not others,
//      AND
//   3. The compound parent itself has no transition matching that
//      event (no fallthrough), AND
//   4. The child leaving the event unhandled has not declared it in
//      `sce:unhandled`.
//
// Condition 4 is checked per (child, event) pair, not per parent. A
// parent-level opt-out existed once and was withdrawn: it silenced
// every gap under the parent, including gaps introduced after it was
// written, so a sibling added later inherited an exemption nobody had
// judged — the same defect this validator exists to catch, one level
// down. Declaring the absence on the child that has it keeps the
// annotation at the grain the author's claim is actually true at, and
// makes it checkable in both directions: a declared event the child
// handles is a contradiction, and a declared event that is not a gap
// is stale. Neither can rot into unverified prose.
//
// The common-ground precondition is the crucial false-positive guard.
// The W3C IRP test corpus is dominated by sequential protocol-stage
// patterns where one child handles `event_a` and the next handles
// `event_b` etc., with disjoint event vocabularies. Without the
// common-ground check the validator would reject those legitimate
// machines. With it, the validator fires only when the siblings
// clearly form a "common dispatch table" that one of them is missing
// an entry from — the AI-generated SCXML failure mode this phase
// targets.
//
// It guards the REPORT, and only the report. Condition 1 above is not
// part of what makes an `sce:unhandled` declaration true: a sibling
// handles the event, this child does not, and that is so whatever the
// rest of the compound looks like. Judging declarations against the
// filtered set refused true declarations in every compound the filter
// excluded, which is what made this check impossible to pay in advance
// — see `Inconsistencies`.
//
// Event matching follows §scxml-5.10 / §scxml-3.12.1 semantics:
//
//   * A transition `event="*"` matches every event.
//   * A transition `event="foo.*"` matches events starting with
//     `foo.` (at least one more token).
//   * A transition `event="foo"` matches the exact `foo` and any
//     event of the form `foo.X` (token-prefix match).
//   * An eventless transition (no `event` attribute, or empty) does
//     not match any event — it fires on condition only and does not
//     contribute to the exhaustiveness analysis.
//   * Multi-token attributes (`event="foo bar baz"`) are treated as
//     the disjunction of their tokens.
//
// A sibling handles an event when it takes it in every configuration it
// is active in (§scxml-3.13): by a transition of its own, or, for a
// compound sibling, because every child of it takes it, or, for a
// `<parallel>` one, because one of its regions does. See
// `state_handles_event`.
//
// Runs after `scxml_reachability::validate` so an orphan state is
// reported as `scxml/unreachable-state` / `scxml/dead-transition`
// before the exhaustiveness pass surfaces a downstream consequence.

use std::collections::{BTreeMap, BTreeSet};

use crate::forge::error::{ForgeError, Located};
use crate::model::{SCXMLModel, State, Transition};
use crate::scxml_semantic::ScxmlSemanticError;

/// Reject the document on its first exhaustiveness violation — the first
/// of [`findings`], for callers whose result carries one error.
pub fn validate(model: &SCXMLModel, source: &str) -> Result<(), Located<ForgeError>> {
    findings(model, source)
        .into_iter()
        .next()
        .map_or(Ok(()), Err)
}

/// Every exhaustiveness violation, from two passes in this order:
///
///   1. Every `sce:unhandled` declaration in the document is checked
///      against the gap set. A declaration is the author telling the
///      build a fact about their machine, so an untrue one is reported
///      before the gaps it might be mistaken for covering.
///   2. Every compound with a gap no declaration covers — one record per
///      compound, its first open event leading and the rest in `also`,
///      because the author repairs the compound's dispatch table once.
///
/// An untrue declaration cannot hide a real gap in pass 2: a stale one
/// names an event that is no gap for its state, and a contradictory one
/// sits on a state that handles the event, so neither is a non-handler
/// the gap would have listed. Both passes run, and both walk in document
/// order, so the records and their order are stable across re-runs.
pub fn findings(model: &SCXMLModel, source: &str) -> Vec<Located<ForgeError>> {
    if model.states.is_empty() {
        return Vec::new();
    }

    let found = collect_gaps(model);
    let mut out = check_declarations(model, &found.inconsistent, source);
    out.extend(report_uncovered_gaps(model, &found.reportable, source));
    out
}

/// Pass 1 alone: every `sce:unhandled` declaration checked against the
/// facts, with no gap reported.
///
/// The two passes are one call for a library consumer and two entry points
/// for the CLI, because only one of them is a lint. See
/// [`crate::unhandled_declaration_findings`] for why a declaration's truth
/// is not design advice. The CLI runs this stage before the lints and
/// refuses on any record it yields, so when [`findings`] runs after it,
/// pass 1 there is empty and no declaration is reported twice.
pub fn declaration_findings(model: &SCXMLModel, source: &str) -> Vec<Located<ForgeError>> {
    if model.states.is_empty() {
        return Vec::new();
    }
    // Short-circuit before the walk when the document declares nothing. The
    // walk is O(parents x events x children) and every document in the W3C
    // corpus would pay it on every build for an attribute none of them use.
    if model.states.values().all(|s| s.unhandled.is_empty()) {
        return Vec::new();
    }
    let found = collect_gaps(model);
    check_declarations(model, &found.inconsistent, source)
}

/// Every gap in the document, keyed by compound parent id and then by
/// event, valued by the child ids that leave that event unhandled.
type GapsByParent = BTreeMap<String, GapSet>;

/// The two questions this walk answers, kept apart because they are two
/// questions.
///
/// They were one map, shared by both passes so that "the declaration
/// check and the gap report can never disagree about what a gap is".
/// The agreement was real and the cost was too: the common-ground
/// precondition is a REPORTING heuristic, and a map filtered by it
/// cannot state a fact about a compound the heuristic excludes.
/// Measured on `examples/ai_loop/ai_loop.scxml`, whose `watch` region is
/// exactly the excluded shape — `alive` handles `session.lost`,
/// `rebuilding` handles `session.ready`, no event in common. Declaring
/// `sce:unhandled="session.ready"` on `alive` — a true statement about
/// that document — was refused with "that state has no
/// inconsistently-handled events at all". So an author could not pay
/// this check in advance: the declaration became sayable only in the
/// round where the shape acquired common ground and the lint started
/// demanding it.
///
/// The agreement that has to hold is one-directional, and it still
/// does: `reportable` is a subset of `inconsistent`, so a declaration
/// covering a reported gap is always valid and always silences it. What
/// is no longer true is the converse — a declaration may be valid about
/// a compound nothing is reported for, which is precisely the
/// pre-payment the shared map made impossible.
struct Inconsistencies {
    /// The FACT: every (parent, event) where some transition-carrying
    /// sibling handles the event and another does not, with no
    /// heuristic applied. What a `sce:unhandled` declaration is checked
    /// against, because the declaration is a claim about the document
    /// rather than about what this validator chooses to report.
    inconsistent: GapsByParent,
    /// The HEURISTIC: the subset whose parent passed the common-ground
    /// precondition. What is reported, because a compound whose
    /// children dispatch disjoint event families is the sequential
    /// protocol-stage pattern rather than a dispatch table with a hole.
    reportable: GapsByParent,
}

/// One parent's gaps: event → the child ids not handling it, both in
/// the order the validator found them (`BTreeMap` over the event
/// universe, document order within a gap).
type GapSet = BTreeMap<String, Vec<String>>;

/// Walk every compound parent and collect its gaps.
fn collect_gaps(model: &SCXMLModel) -> Inconsistencies {
    let mut out = Inconsistencies {
        inconsistent: BTreeMap::new(),
        reportable: BTreeMap::new(),
    };

    // Walk parents in document order so the first-fired diagnostic is
    // deterministic across re-runs.
    let mut parents: Vec<&State> = model
        .states
        .values()
        .filter(|s| !s.is_parallel && !s.is_final)
        .collect();
    parents.sort_by_key(|s| s.document_order);

    for parent in parents {
        // Direct child `<state>` / `<parallel>` nodes that carry at
        // least one transition. `<final>` is excluded — final states
        // by definition have no transitions and would be flagged as
        // non-handlers for every event, which is the spec'd terminal
        // behavior, not a bug. History pseudostates are stored in
        // `model.history_states`, not `model.states`, so they never
        // appear here.
        let mut children: Vec<&State> = model
            .states
            .values()
            .filter(|c| c.parent.as_deref() == Some(&parent.id))
            .filter(|c| !c.is_final)
            .filter(|c| !c.transitions.is_empty())
            .collect();
        children.sort_by_key(|c| c.document_order);

        if children.len() < 2 {
            continue;
        }

        // Union of literal event tokens (no wildcards) declared
        // across all siblings. Wildcards expand the matching surface
        // but do not contribute new events to inspect — the spec'd
        // intent-gap pattern is about specific events that some
        // sibling missed, not about wildcard-coverage gaps.
        let mut universe: BTreeSet<String> = BTreeSet::new();
        for c in &children {
            for t in &c.transitions {
                for tok in t.event.split_whitespace() {
                    if let Some(literal) = literal_event_token(tok) {
                        universe.insert(literal);
                    }
                }
            }
        }
        if universe.is_empty() {
            continue;
        }

        // Common-ground precondition: there must exist at least one
        // event that every transition-carrying sibling matches. If
        // none exists, the siblings are dispatching disjoint event
        // families — this is the protocol-stage pattern, and an
        // inconsistency there is not worth REPORTING.
        //
        // No longer a `continue`. The walk below still runs, and what
        // it finds still lands in `inconsistent` — the facts about this
        // compound do not change with the shape of its neighbours. Only
        // `reportable` is gated, which is the half the precondition was
        // ever about. See `Inconsistencies` for the measurement that
        // separated them.
        let mut common_ground = false;
        for event in &universe {
            if children
                .iter()
                .all(|c| state_handles_event(model, c, event))
            {
                common_ground = true;
                break;
            }
        }

        // Walk each candidate event. Skip those the parent already
        // absorbs via its own transitions (§scxml-3.13 bubble
        // semantics — a parent handler turns the gap into a
        // deliberate fallthrough).
        //
        // Every gap under this parent is collected, not just the
        // first: the author repairing this compound decides about all
        // of them, and a report that stops at the first costs a build
        // round per gap. Measured on this tree's own documents:
        // `combo_state`'s `active` has three gaps and the author's
        // comment reasoned about one.
        //
        // `sce:unhandled` declarations are deliberately NOT consulted
        // here. This map is what a declaration is checked against, so
        // letting declarations shrink it would make a declaration
        // self-justifying.
        let mut gaps: GapSet = BTreeMap::new();
        for event in &universe {
            if transitions_match_event(&parent.transitions, event) {
                continue;
            }
            let mut any_handler = false;
            let mut non_handlers: Vec<String> = Vec::new();
            for c in &children {
                if state_handles_event(model, c, event) {
                    any_handler = true;
                } else {
                    non_handlers.push(c.id.clone());
                }
            }
            if any_handler && !non_handlers.is_empty() {
                gaps.insert(event.clone(), non_handlers);
            }
        }
        if !gaps.is_empty() {
            if common_ground {
                out.reportable.insert(parent.id.clone(), gaps.clone());
            }
            out.inconsistent.insert(parent.id.clone(), gaps);
        }
    }

    out
}

/// Check every `sce:unhandled` declaration in the document against the
/// inconsistency FACTS, yielding one record per untrue (state, event).
///
/// `gaps_by_parent` here is `Inconsistencies::inconsistent`, not the
/// reportable subset: a declaration is the author stating something
/// about their own document, and whether this validator would have
/// reported it is not part of whether it is so.
///
/// Walks all states, not just the children the gap walk considered: a
/// declaration on a `<final>`, on a transition-less state, or on a
/// top-level state is exactly as stale as one naming the wrong event,
/// and a walk restricted to gap-eligible children would let those three
/// stand unexamined.
fn check_declarations(
    model: &SCXMLModel,
    gaps_by_parent: &GapsByParent,
    source: &str,
) -> Vec<Located<ForgeError>> {
    let mut out = Vec::new();
    let mut declarers: Vec<&State> = model
        .states
        .values()
        .filter(|s| !s.unhandled.is_empty())
        .collect();
    declarers.sort_by_key(|s| s.document_order);

    for state in declarers {
        // `None` covers both "no compound parent" and "a parent with no
        // gaps at all"; every declaration under either is stale, and the
        // message distinguishes them by reporting the parent id.
        let parent_gaps = state.parent.as_deref().and_then(|p| gaps_by_parent.get(p));

        for event in &state.unhandled {
            // The local contradiction first: a state that handles the
            // event it declares unhandled is wrong regardless of what
            // its siblings do, and reporting the sibling-scoped
            // staleness instead would send the author looking at the
            // wrong half of the document.
            if state_handles_event(model, state, event) {
                // The declaring `<state>` is the subject — the
                // `sce:unhandled` attribute the author wrote is on it.
                out.push(
                    model.locate(
                        ScxmlSemanticError::ContradictoryUnhandledDeclaration {
                            state: state.id.clone(),
                            event: event.clone(),
                        }
                        .into(),
                        state.source_location.as_ref(),
                        source,
                    ),
                );
                continue;
            }

            let covers = parent_gaps.is_some_and(|gaps| {
                gaps.get(event)
                    .is_some_and(|non_handlers| non_handlers.contains(&state.id))
            });
            if !covers {
                // Same subject as the contradiction above, and for the
                // same reason: the stale claim is the attribute on
                // this `<state>`.
                out.push(
                    model.locate(
                        ScxmlSemanticError::StaleUnhandledDeclaration {
                            state: state.id.clone(),
                            parent: state.parent.clone().unwrap_or_else(|| "(none)".to_string()),
                            event: event.clone(),
                            gaps: parent_gaps
                                .map(|gaps| {
                                    gaps.iter()
                                        .filter(|(_, non_handlers)| {
                                            non_handlers.contains(&state.id)
                                        })
                                        .map(|(e, _)| e.clone())
                                        .collect()
                                })
                                .unwrap_or_default(),
                        }
                        .into(),
                        state.source_location.as_ref(),
                        source,
                    ),
                );
            }
        }
    }

    out
}

/// Report every compound with a gap no `sce:unhandled` declaration covers.
///
/// A gap survives only for the children that did not declare it, so a
/// compound where two of three non-handlers declared the event is
/// reported against the third alone — the report tracks what is left to
/// decide, not what the gap looked like before anyone decided anything.
fn report_uncovered_gaps(
    model: &SCXMLModel,
    gaps_by_parent: &GapsByParent,
    source: &str,
) -> Vec<Located<ForgeError>> {
    let mut out = Vec::new();
    let mut parents: Vec<&State> = model
        .states
        .values()
        .filter(|s| gaps_by_parent.contains_key(&s.id))
        .collect();
    parents.sort_by_key(|s| s.document_order);

    for parent in parents {
        let gaps = &gaps_by_parent[&parent.id];

        // Only the undeclared remainder of each gap, in the event
        // order the gap walk produced.
        let mut open: Vec<(String, Vec<String>)> = Vec::new();
        for (event, non_handlers) in gaps {
            let undeclared: Vec<String> = non_handlers
                .iter()
                .filter(|id| !declares_unhandled(model, id, event))
                .cloned()
                .collect();
            if !undeclared.is_empty() {
                open.push((event.clone(), undeclared));
            }
        }

        let Some((event, non_handlers)) = open.first().cloned() else {
            continue;
        };
        let also: Vec<String> = open.iter().skip(1).map(|(e, _)| e.clone()).collect();
        let mut handling: Vec<&State> = model
            .states
            .values()
            .filter(|c| c.parent.as_deref() == Some(&parent.id))
            .filter(|c| !c.is_final && !c.transitions.is_empty())
            .filter(|c| state_handles_event(model, c, &event))
            .collect();
        handling.sort_by_key(|c| c.document_order);
        let handlers: Vec<String> = handling.iter().map(|c| c.id.clone()).collect();

        // The compound `<state>` whose children disagree — the gap is a
        // property of the dispatch table, not of any one child, and the
        // author repairs it by deciding what the compound does with the
        // event.
        out.push(
            model.locate(
                ScxmlSemanticError::NonExhaustiveEventHandling {
                    parent: parent.id.clone(),
                    event,
                    handlers,
                    non_handlers,
                    also,
                }
                .into(),
                parent.source_location.as_ref(),
                source,
            ),
        );
    }

    out
}

/// Does the named state declare `event` in its `sce:unhandled`?
///
/// Declarations are matched literally against the literal gap event —
/// the parser rejects wildcards in the attribute precisely so this
/// comparison never needs a second matching rule.
fn declares_unhandled(model: &SCXMLModel, state_id: &str, event: &str) -> bool {
    model
        .states
        .get(state_id)
        .is_some_and(|s| s.unhandled.iter().any(|e| e == event))
}

/// The event a descriptor's token prefix names — `foo` for `foo`,
/// `foo.` and `foo.*` alike — or `None` for a descriptor that matches
/// everything and so contributes no specific event to the analysis.
///
/// The token prefix, not the literal, because this universe is the set of
/// events the siblings are compared on: `foo.*` handles `foo`, so `foo`
/// belongs in it. Reduced by [`crate::event_descriptor`], which is what
/// stops `foo.` entering the universe as a separate event called `foo.`.
fn literal_event_token(tok: &str) -> Option<String> {
    crate::event_descriptor::EventDescriptor::parse(tok)
        .prefix()
        .map(str::to_string)
}

/// Does `state` take `event` in every configuration it is active in?
///
/// §scxml-3.13: an event is offered to each atomic state of the
/// configuration and then to its ancestors, so a state takes it when a
/// transition of its own matches it (§scxml-3.12.1, or the universal
/// wildcards `*` / `.*`), or when every configuration below it holds a
/// state that does: for a compound `<state>`, every child takes it, since
/// exactly one child is active; for a `<parallel>`, some region takes it,
/// since every region is active at once. An atomic state, a `<final>`
/// among them, takes only what its own transitions match.
///
/// ⚠ This read a state's own transitions alone, so a compound child whose
/// every child takes the event was reported as leaving it unhandled
/// (`live` of a document whose `active` and `changing` each take
/// `service.request.user.create`), and a declaration on such a child that
/// it leaves the event unhandled, which is untrue, was accepted.
fn state_handles_event(model: &SCXMLModel, state: &State, event: &str) -> bool {
    if transitions_match_event(&state.transitions, event) {
        return true;
    }
    let mut children = model
        .states
        .values()
        .filter(|c| c.parent.as_deref() == Some(state.id.as_str()))
        .peekable();
    if children.peek().is_none() {
        return false;
    }
    if state.is_parallel {
        children.any(|c| state_handles_event(model, c, event))
    } else {
        children.all(|c| state_handles_event(model, c, event))
    }
}

/// Does any transition in the slice match `event`?
fn transitions_match_event(transitions: &[Transition], event: &str) -> bool {
    transitions
        .iter()
        .any(|t| transition_matches_event(t, event))
}

/// Single-transition match per §scxml-3.12.1, decided by
/// [`crate::event_descriptor`].
///
/// ⚠ The copy that stood here said `prefix.*` "requires at least one more
/// token after the prefix", and a unit test pinned it. The specification
/// says the opposite in so many words — `error`, `error.` and `error.*` are
/// "functionally equivalent" — so this validator rejected correct documents
/// whose siblings spelled one descriptor two ways.
fn transition_matches_event(t: &Transition, event: &str) -> bool {
    !event.is_empty() && crate::event_descriptor::attribute_matches(&t.event, event)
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

    fn child(id: &str, parent: &str, document_order: u32) -> State {
        let mut s = state(id, document_order);
        s.parent = Some(parent.to_string());
        s
    }

    fn transition(event: &str, target: &str) -> Transition {
        Transition {
            event: event.to_string(),
            target: target.to_string(),
            ..Default::default()
        }
    }

    fn insert_states(model: &mut SCXMLModel, states: Vec<State>) {
        for s in states {
            model.states.insert(s.id.clone(), s);
        }
    }

    // ── transition_matches_event ─────────────────────────────────

    #[test]
    fn exact_match() {
        let t = transition("foo", "x");
        assert!(transition_matches_event(&t, "foo"));
        assert!(!transition_matches_event(&t, "bar"));
    }

    #[test]
    fn token_prefix_match() {
        let t = transition("foo", "x");
        assert!(transition_matches_event(&t, "foo.bar"));
        assert!(transition_matches_event(&t, "foo.bar.baz"));
        // Not a token-prefix: missing the dot boundary.
        assert!(!transition_matches_event(&t, "foobar"));
    }

    #[test]
    fn dotstar_match() {
        let t = transition("error.*", "x");
        assert!(transition_matches_event(&t, "error.fatal"));
        assert!(transition_matches_event(&t, "error.fatal.detail"));
        // §scxml-3.12.1: "error", "error." and "error.*" are
        // "functionally equivalent", so bare `error` matches. This line
        // asserted the opposite until the specification was asked.
        assert!(transition_matches_event(&t, "error"));
    }

    #[test]
    fn star_is_universal() {
        let t = transition("*", "x");
        assert!(transition_matches_event(&t, "anything"));
        assert!(transition_matches_event(&t, "foo.bar"));
    }

    #[test]
    fn empty_event_attribute_matches_nothing() {
        let t = transition("", "x");
        assert!(!transition_matches_event(&t, "foo"));
    }

    #[test]
    fn multi_token_disjunction() {
        let t = transition("foo bar", "x");
        assert!(transition_matches_event(&t, "foo"));
        assert!(transition_matches_event(&t, "bar"));
        assert!(transition_matches_event(&t, "foo.sub"));
        assert!(!transition_matches_event(&t, "baz"));
    }

    // ── validator behaviour ──────────────────────────────────────

    /// Common-ground precondition: with disjoint event vocabularies
    /// across siblings (the W3C-IRP-style protocol-stage pattern),
    /// the validator must stay silent even when each event is
    /// missing from some siblings.
    #[test]
    fn disjoint_event_vocab_accepted() {
        // Mirrors W3C test207-style structure:
        //   parent has two children, each handling a disjoint event
        //   family. No common ground → no flag.
        let mut model = SCXMLModel {
            initial: "parent".to_string(),
            ..Default::default()
        };
        let parent = state("parent", 0);
        let mut a = child("a", "parent", 1);
        a.transitions.push(transition("childToParent", "b"));
        let mut b = child("b", "parent", 2);
        b.transitions.push(transition("pass", "done"));
        b.transitions.push(transition("fail", "done"));
        let done = state("done", 3);
        insert_states(&mut model, vec![parent, a, b, done]);
        assert!(validate(&model, "test.scxml").is_ok());
    }

    /// Genuine intent gap: three siblings share `cmd.stop` as common
    /// ground; `cmd.start` is matched by two but not the third.
    /// The validator must flag the missing handler.
    #[test]
    fn genuine_gap_flagged() {
        let mut model = SCXMLModel {
            initial: "dispatch".to_string(),
            ..Default::default()
        };
        let dispatch = state("dispatch", 0);
        let mut idle = child("idle", "dispatch", 1);
        idle.transitions.push(transition("cmd.start", "active"));
        idle.transitions.push(transition("cmd.stop", "stopped"));
        let mut active = child("active", "dispatch", 2);
        active.transitions.push(transition("cmd.stop", "stopped"));
        let mut stopped = child("stopped", "dispatch", 3);
        stopped.transitions.push(transition("cmd.start", "active"));
        stopped.transitions.push(transition("cmd.stop", "stopped"));
        insert_states(&mut model, vec![dispatch, idle, active, stopped]);
        let err = validate(&model, "test.scxml").expect_err("gap must be rejected");
        let diags = err.error.to_diagnostics();
        assert_eq!(diags.len(), 1);
        assert_eq!(
            diags[0].code.as_str(),
            "scxml/non-exhaustive-event-handling"
        );
        assert_eq!(diags[0].actual.as_deref(), Some("cmd.start"));
    }

    /// §scxml-3.13: a compound child takes an event its every child takes,
    /// whether or not a transition of its own matches it. `active` has a
    /// transition of its own (so it is compared) and leaves `cmd.start` to
    /// `running` and `paused`, which both take it: no gap.
    #[test]
    fn a_compound_child_whose_every_child_takes_the_event_takes_it() {
        let mut model = SCXMLModel {
            initial: "dispatch".to_string(),
            ..Default::default()
        };
        let dispatch = state("dispatch", 0);
        let mut idle = child("idle", "dispatch", 1);
        idle.transitions.push(transition("cmd.start", "active"));
        idle.transitions.push(transition("cmd.stop", "idle"));
        let mut active = child("active", "dispatch", 2);
        active.transitions.push(transition("cmd.stop", "idle"));
        let mut running = child("running", "active", 3);
        running.transitions.push(transition("cmd.start", "running"));
        let mut paused = child("paused", "active", 4);
        paused.transitions.push(transition("cmd.start", "running"));
        insert_states(&mut model, vec![dispatch, idle, active, running, paused]);
        assert!(validate(&model, "test.scxml").is_ok());
    }

    /// The same compound child with one child that does not take the event
    /// leaves a configuration in which nothing takes it: the gap stands, and
    /// names the compound child.
    #[test]
    fn a_compound_child_one_of_whose_children_misses_the_event_is_a_gap() {
        let mut model = SCXMLModel {
            initial: "dispatch".to_string(),
            ..Default::default()
        };
        let dispatch = state("dispatch", 0);
        let mut idle = child("idle", "dispatch", 1);
        idle.transitions.push(transition("cmd.start", "active"));
        idle.transitions.push(transition("cmd.stop", "idle"));
        let mut active = child("active", "dispatch", 2);
        active.transitions.push(transition("cmd.stop", "idle"));
        let mut running = child("running", "active", 3);
        running.transitions.push(transition("cmd.start", "running"));
        let paused = child("paused", "active", 4);
        insert_states(&mut model, vec![dispatch, idle, active, running, paused]);
        let err = validate(&model, "test.scxml").expect_err("the gap in 'paused' stands");
        match &err.error {
            ForgeError::Scxml(boxed) => match boxed.as_ref() {
                ScxmlSemanticError::NonExhaustiveEventHandling {
                    event,
                    non_handlers,
                    ..
                } => {
                    assert_eq!(event, "cmd.start");
                    assert_eq!(non_handlers, &vec!["active".to_string()]);
                }
                other => panic!("expected NonExhaustiveEventHandling, got {other:?}"),
            },
            other => panic!("expected ForgeError::Scxml, got {other:?}"),
        }
    }

    /// A `<parallel>` child takes an event one of its regions takes, since
    /// every region is active at once.
    #[test]
    fn a_parallel_child_takes_what_one_region_takes() {
        let mut model = SCXMLModel {
            initial: "dispatch".to_string(),
            ..Default::default()
        };
        let dispatch = state("dispatch", 0);
        let mut idle = child("idle", "dispatch", 1);
        idle.transitions.push(transition("cmd.start", "both"));
        idle.transitions.push(transition("cmd.stop", "idle"));
        let mut both = child("both", "dispatch", 2);
        both.is_parallel = true;
        both.transitions.push(transition("cmd.stop", "idle"));
        let mut left = child("left", "both", 3);
        left.transitions.push(transition("cmd.start", "left"));
        let right = child("right", "both", 4);
        insert_states(&mut model, vec![dispatch, idle, both, left, right]);
        assert!(validate(&model, "test.scxml").is_ok());
    }

    /// A declaration that a compound child leaves an event unhandled, when
    /// its every child takes it, is untrue, and refused as a contradiction.
    #[test]
    fn a_declaration_on_a_compound_child_whose_children_take_the_event_contradicts_them() {
        let mut model = SCXMLModel {
            initial: "dispatch".to_string(),
            ..Default::default()
        };
        let dispatch = state("dispatch", 0);
        let mut idle = child("idle", "dispatch", 1);
        idle.transitions.push(transition("cmd.start", "active"));
        idle.transitions.push(transition("cmd.stop", "idle"));
        let mut active = child("active", "dispatch", 2);
        active.transitions.push(transition("cmd.stop", "idle"));
        active.unhandled = vec!["cmd.start".to_string()];
        let mut running = child("running", "active", 3);
        running.transitions.push(transition("cmd.start", "running"));
        insert_states(&mut model, vec![dispatch, idle, active, running]);
        let err = validate(&model, "test.scxml").expect_err("the declaration is untrue");
        match &err.error {
            ForgeError::Scxml(boxed) => match boxed.as_ref() {
                ScxmlSemanticError::ContradictoryUnhandledDeclaration { state, event } => {
                    assert_eq!(state, "active");
                    assert_eq!(event, "cmd.start");
                }
                other => panic!("expected ContradictoryUnhandledDeclaration, got {other:?}"),
            },
            other => panic!("expected ForgeError::Scxml, got {other:?}"),
        }
    }

    /// Parent-level fallthrough absorbs the gap: even though only two
    /// of three siblings handle `cmd.start`, the parent itself has a
    /// transition matching it, so bubble semantics handle the third
    /// sibling's case correctly. Accept.
    #[test]
    fn parent_fallthrough_accepted() {
        let mut model = SCXMLModel {
            initial: "dispatch".to_string(),
            ..Default::default()
        };
        let mut dispatch = state("dispatch", 0);
        dispatch
            .transitions
            .push(transition("cmd.start", "dispatch"));
        let mut idle = child("idle", "dispatch", 1);
        idle.transitions.push(transition("cmd.start", "active"));
        idle.transitions.push(transition("cmd.stop", "stopped"));
        let mut active = child("active", "dispatch", 2);
        active.transitions.push(transition("cmd.stop", "stopped"));
        let mut stopped = child("stopped", "dispatch", 3);
        stopped.transitions.push(transition("cmd.start", "active"));
        stopped.transitions.push(transition("cmd.stop", "stopped"));
        insert_states(&mut model, vec![dispatch, idle, active, stopped]);
        assert!(validate(&model, "test.scxml").is_ok());
    }

    /// The gap shape the parent-level opt-out used to silence, now
    /// declared on the child that actually leaves `cmd.start`
    /// unhandled.
    #[test]
    fn unhandled_declaration_on_the_non_handling_child_accepted() {
        let mut model = SCXMLModel {
            initial: "dispatch".to_string(),
            ..Default::default()
        };
        let dispatch = state("dispatch", 0);
        let mut idle = child("idle", "dispatch", 1);
        idle.transitions.push(transition("cmd.start", "active"));
        idle.transitions.push(transition("cmd.stop", "stopped"));
        let mut active = child("active", "dispatch", 2);
        active.transitions.push(transition("cmd.stop", "stopped"));
        active.unhandled = vec!["cmd.start".to_string()];
        let mut stopped = child("stopped", "dispatch", 3);
        stopped.transitions.push(transition("cmd.start", "active"));
        stopped.transitions.push(transition("cmd.stop", "stopped"));
        insert_states(&mut model, vec![dispatch, idle, active, stopped]);
        assert!(validate(&model, "test.scxml").is_ok());
    }

    /// The defect this attribute shape exists to prevent: a sibling
    /// added after the exemption was written inherits nothing.
    ///
    /// `active` declares `cmd.start` unhandled, which is true of
    /// `active`. A later `draining` sibling also fails to handle it
    /// and declares nothing — under a parent-level opt-out the whole
    /// compound would still be silent, and nobody would ever judge
    /// `draining`.
    #[test]
    fn a_sibling_added_later_inherits_no_exemption() {
        let mut model = SCXMLModel {
            initial: "dispatch".to_string(),
            ..Default::default()
        };
        let dispatch = state("dispatch", 0);
        let mut idle = child("idle", "dispatch", 1);
        idle.transitions.push(transition("cmd.start", "active"));
        idle.transitions.push(transition("cmd.stop", "stopped"));
        let mut active = child("active", "dispatch", 2);
        active.transitions.push(transition("cmd.stop", "stopped"));
        active.unhandled = vec!["cmd.start".to_string()];
        let mut stopped = child("stopped", "dispatch", 3);
        stopped.transitions.push(transition("cmd.start", "active"));
        stopped.transitions.push(transition("cmd.stop", "stopped"));
        let mut draining = child("draining", "dispatch", 4);
        draining.transitions.push(transition("cmd.stop", "stopped"));
        insert_states(&mut model, vec![dispatch, idle, active, stopped, draining]);

        let err = validate(&model, "test.scxml").expect_err("draining must be judged on its own");
        match &err.error {
            ForgeError::Scxml(boxed) => match boxed.as_ref() {
                ScxmlSemanticError::NonExhaustiveEventHandling {
                    event,
                    non_handlers,
                    ..
                } => {
                    assert_eq!(event, "cmd.start");
                    // `active` declared it; only `draining` is left to
                    // decide about.
                    assert_eq!(non_handlers, &vec!["draining".to_string()]);
                }
                other => panic!("expected NonExhaustiveEventHandling, got {other:?}"),
            },
            other => panic!("expected ForgeError::Scxml, got {other:?}"),
        }
    }

    /// A declaration naming an event the state actually handles is a
    /// contradiction, reported without reference to siblings.
    #[test]
    fn declaring_an_event_the_state_handles_rejects() {
        let mut model = SCXMLModel {
            initial: "dispatch".to_string(),
            ..Default::default()
        };
        let dispatch = state("dispatch", 0);
        let mut idle = child("idle", "dispatch", 1);
        idle.transitions.push(transition("cmd.start", "active"));
        idle.transitions.push(transition("cmd.stop", "stopped"));
        let mut active = child("active", "dispatch", 2);
        active.transitions.push(transition("cmd.stop", "stopped"));
        // Declares the very event its own transition handles.
        active.unhandled = vec!["cmd.stop".to_string()];
        let mut stopped = child("stopped", "dispatch", 3);
        stopped.transitions.push(transition("cmd.start", "active"));
        stopped.transitions.push(transition("cmd.stop", "stopped"));
        insert_states(&mut model, vec![dispatch, idle, active, stopped]);

        let err = validate(&model, "test.scxml").expect_err("contradiction must reject");
        match &err.error {
            ForgeError::Scxml(boxed) => match boxed.as_ref() {
                ScxmlSemanticError::ContradictoryUnhandledDeclaration { state, event } => {
                    assert_eq!(state, "active");
                    assert_eq!(event, "cmd.stop");
                }
                other => panic!("expected ContradictoryUnhandledDeclaration, got {other:?}"),
            },
            other => panic!("expected ForgeError::Scxml, got {other:?}"),
        }
    }

    /// A declaration survives the repair that made it unnecessary:
    /// `idle` and `stopped` both drop `cmd.start`, so it stops being
    /// a gap, and `active`'s declaration now exempts nothing.
    #[test]
    fn a_declaration_that_stopped_being_a_gap_rejects() {
        let mut model = SCXMLModel {
            initial: "dispatch".to_string(),
            ..Default::default()
        };
        let dispatch = state("dispatch", 0);
        let mut idle = child("idle", "dispatch", 1);
        idle.transitions.push(transition("cmd.stop", "stopped"));
        let mut active = child("active", "dispatch", 2);
        active.transitions.push(transition("cmd.stop", "stopped"));
        active.unhandled = vec!["cmd.start".to_string()];
        let mut stopped = child("stopped", "dispatch", 3);
        stopped.transitions.push(transition("cmd.stop", "stopped"));
        insert_states(&mut model, vec![dispatch, idle, active, stopped]);

        let err = validate(&model, "test.scxml").expect_err("stale declaration must reject");
        match &err.error {
            ForgeError::Scxml(boxed) => match boxed.as_ref() {
                ScxmlSemanticError::StaleUnhandledDeclaration {
                    state,
                    parent,
                    event,
                    gaps,
                } => {
                    assert_eq!(state, "active");
                    assert_eq!(parent, "dispatch");
                    assert_eq!(event, "cmd.start");
                    assert!(gaps.is_empty(), "no gap remains under dispatch: {gaps:?}");
                }
                other => panic!("expected StaleUnhandledDeclaration, got {other:?}"),
            },
            other => panic!("expected ForgeError::Scxml, got {other:?}"),
        }
    }

    /// A declaration on a state with no compound parent has no gap
    /// set to be true against, so it is stale rather than ignored.
    #[test]
    fn a_declaration_on_a_parentless_state_rejects() {
        let mut model = SCXMLModel {
            initial: "lonely".to_string(),
            ..Default::default()
        };
        let mut lonely = state("lonely", 0);
        lonely.unhandled = vec!["cmd.start".to_string()];
        insert_states(&mut model, vec![lonely]);

        let err = validate(&model, "test.scxml").expect_err("parentless declaration must reject");
        match &err.error {
            ForgeError::Scxml(boxed) => match boxed.as_ref() {
                ScxmlSemanticError::StaleUnhandledDeclaration { state, parent, .. } => {
                    assert_eq!(state, "lonely");
                    assert_eq!(parent, "(none)");
                }
                other => panic!("expected StaleUnhandledDeclaration, got {other:?}"),
            },
            other => panic!("expected ForgeError::Scxml, got {other:?}"),
        }
    }

    /// Wildcard handler covers the event in the missing-sibling
    /// position: if a sibling has `event="*"`, every event is
    /// matched, so the validator must not flag.
    #[test]
    fn wildcard_handler_covers_event() {
        let mut model = SCXMLModel {
            initial: "dispatch".to_string(),
            ..Default::default()
        };
        let dispatch = state("dispatch", 0);
        let mut idle = child("idle", "dispatch", 1);
        idle.transitions.push(transition("cmd.start", "active"));
        idle.transitions.push(transition("cmd.stop", "stopped"));
        let mut active = child("active", "dispatch", 2);
        // Wildcard catches everything including `cmd.start`.
        active.transitions.push(transition("*", "stopped"));
        let mut stopped = child("stopped", "dispatch", 3);
        stopped.transitions.push(transition("cmd.start", "active"));
        stopped.transitions.push(transition("cmd.stop", "stopped"));
        insert_states(&mut model, vec![dispatch, idle, active, stopped]);
        assert!(validate(&model, "test.scxml").is_ok());
    }

    /// Only one child has transitions — the validator requires ≥2
    /// transition-carrying siblings to fire. Single-sibling
    /// "compound" states have no analog to compare.
    #[test]
    fn single_transition_carrying_child_accepted() {
        let mut model = SCXMLModel {
            initial: "parent".to_string(),
            ..Default::default()
        };
        let parent = state("parent", 0);
        let mut a = child("a", "parent", 1);
        a.transitions.push(transition("go", "b"));
        // b has no transitions — excluded from the sibling set.
        let b = child("b", "parent", 2);
        insert_states(&mut model, vec![parent, a, b]);
        assert!(validate(&model, "test.scxml").is_ok());
    }

    /// `<final>` children are excluded from the sibling set — a
    /// `<final>` has no transitions by spec and must not be treated
    /// as a "non-handler" of any event.
    #[test]
    fn final_sibling_excluded() {
        let mut model = SCXMLModel {
            initial: "parent".to_string(),
            ..Default::default()
        };
        let parent = state("parent", 0);
        let mut a = child("a", "parent", 1);
        a.transitions.push(transition("go", "done"));
        a.transitions.push(transition("stop", "done"));
        let mut b = child("b", "parent", 2);
        b.transitions.push(transition("go", "a"));
        b.transitions.push(transition("stop", "done"));
        let mut done = child("done", "parent", 3);
        done.is_final = true;
        insert_states(&mut model, vec![parent, a, b, done]);
        // a and b both handle go + stop; `done` is final and
        // excluded; no gap.
        assert!(validate(&model, "test.scxml").is_ok());
    }

    /// `<parallel>` parent is excluded from the analysis — parallel
    /// regions are orthogonal by design and each region handles its
    /// own event surface independently.
    #[test]
    fn parallel_parent_excluded() {
        let mut model = SCXMLModel {
            initial: "par".to_string(),
            ..Default::default()
        };
        let mut par = state("par", 0);
        par.is_parallel = true;
        let mut a = child("a", "par", 1);
        a.transitions.push(transition("go", "a"));
        a.transitions.push(transition("stop", "a"));
        let mut b = child("b", "par", 2);
        b.transitions.push(transition("go", "b"));
        // b is missing `stop` — would be flagged if `par` were a
        // compound state, but the parallel exclusion silences it.
        insert_states(&mut model, vec![par, a, b]);
        assert!(validate(&model, "test.scxml").is_ok());
    }

    /// Two siblings share a common-ground event and one is missing
    /// another event in the family — the minimal positive case
    /// matching the user's reference fixture spec.
    #[test]
    fn two_sibling_gap_flagged() {
        let mut model = SCXMLModel {
            initial: "parent".to_string(),
            ..Default::default()
        };
        let parent = state("parent", 0);
        let mut a = child("a", "parent", 1);
        a.transitions.push(transition("go", "b"));
        a.transitions.push(transition("stop", "b"));
        let mut b = child("b", "parent", 2);
        // common ground: both handle `stop`. `go` is missing in b.
        b.transitions.push(transition("stop", "a"));
        insert_states(&mut model, vec![parent, a, b]);
        let err = validate(&model, "test.scxml").expect_err("gap must be rejected");
        let diags = err.error.to_diagnostics();
        assert_eq!(
            diags[0].code.as_str(),
            "scxml/non-exhaustive-event-handling"
        );
        assert_eq!(diags[0].actual.as_deref(), Some("go"));
    }

    /// Empty model — earlier-firing diagnostics (`NoStates`,
    /// reachability) handle this; exhaustiveness short-circuits.
    #[test]
    fn empty_model_is_silent() {
        let model = SCXMLModel::default();
        assert!(validate(&model, "test.scxml").is_ok());
    }
}
