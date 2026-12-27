// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2025 newmassrael
//
// Statechart graph reachability.
//
// Computes the design-time reach set of an SCXML model after parse +
// `analyzer::analyze` finalize the state graph, and rejects documents
// that declare states the BFS cannot reach. Two diagnostic surfaces:
//
//   * `scxml/unreachable-state` — orphan state with zero transitions.
//   * `scxml/dead-transition`   — orphan state with one or more
//                                  transitions; emits one (state, target)
//                                  pair so the author lands on the
//                                  concrete element to repair.
//
// Algorithm (§scxml-3 entry semantics):
//   1. Seed the BFS queue with the document `initial` target(s) — or
//      the first top-level state in document order when the attribute
//      is empty (§scxml-3.2 default).
//   2. For each dequeued id:
//        - If the id names a history pseudostate (key in
//          `model.history_states`), redirect to its `default_target`
//          per §scxml-3.10. History pseudostates themselves are
//          never in the reach set — they are pure redirection nodes.
//        - Otherwise mark the state reached and follow:
//            * compound state with non-empty `initial` → enqueue each
//              whitespace-separated target (§scxml-3.3 initial-cascade);
//            * `<parallel>` → enqueue every direct child whose id is
//              not a history pseudostate (§scxml-3.4 all-regions);
//            * `<final>` → no further entry;
//            * every `<transition>`'s `target` (split on whitespace
//              for the multi-target parallel-entry case §scxml-3.13).
//   3. After the closure stabilises, walk every state in
//      `model.states` in document order and record one finding per
//      orphan. The per-transition variant outranks the bare state
//      form when the orphan carries at least one transition with a
//      non-empty target.
//
// This pass runs after `analyzer::analyze` (the analyzer pipeline is
// infallible and only enriches derived fields) and after
// `guard_static_generatable`, so the more fundamental diagnostics —
// unresolved references, a missing/unknown document `initial`, a
// rejected top-level `<script>` — fire ahead of the orphan walk. An
// orphan is a consequence of a broken topology; reporting it in place
// of the reference that broke it points the author at the wrong
// element. See `sce-build/crates/emit/src/lib.rs::compile_model`.
//
// ⚠ Unlike `scxml_references`, this pass is reached only through
// `compile_model` — the `sce-codegen` CLI re-implements parse →
// analyze → generate and does not call it. That asymmetry is
// deliberate for now and load-bearing: 34 W3C IRP documents in
// `resources/` declare `fail` / `pass` states that the design-time BFS
// cannot reach (they are entered through error events and invoke
// completions the walk does not model), so routing the CLI through
// this pass would reject the conformance corpus. Any change here must
// re-measure that set first.

use std::collections::{HashSet, VecDeque};

use crate::forge::error::{ForgeError, Located};
use crate::model::SCXMLModel;
use crate::provenance::MarkerKind;
use crate::scxml_semantic::{Alternative, ScxmlSemanticError};

/// Reject the document on its first reachability violation — the first
/// of [`findings`], for callers whose result carries one error.
pub fn validate(model: &SCXMLModel, source: &str) -> Result<(), Located<ForgeError>> {
    findings(model, source)
        .into_iter()
        .next()
        .map_or(Ok(()), Err)
}

/// Every reachability violation, one per unreachable state, in document
/// order.
///
/// One record per STATE, not per edge: an unreachable state's outgoing
/// transitions are dead because the state is, so the repair is one
/// decision about the state. The record still names the first dead edge
/// when there is one, because that is where the author looks.
///
/// All of them, not the first: an author repairing a document decides
/// about every orphan, and a report that stops at one costs a build
/// round per orphan. The streams already carry several records per run
/// (SCE_ERROR_CONTRACT.md §1); it was only this producer that stopped.
pub fn findings(model: &SCXMLModel, source: &str) -> Vec<Located<ForgeError>> {
    let mut out = Vec::new();
    // Empty graph short-circuit: `ScxmlSemanticError::NoStates` fires
    // earlier in the pipeline; reachability has nothing to walk.
    if model.states.is_empty() {
        return out;
    }

    let reach = compute_reach_set(model);

    // Walk in document order so the first-fired diagnostic is
    // deterministic across re-runs (BTreeMap iteration is keyed by
    // state id; we re-sort by `document_order` to match author
    // intuition).
    let mut ordered: Vec<&crate::model::State> = model.states.values().collect();
    ordered.sort_by_key(|s| s.document_order);

    'states: for state in ordered {
        if reach.contains(&state.id) {
            continue;
        }
        let alternative = alternative_to(model, &reach, state);
        // Per-transition form takes priority — surface the first
        // transition with a non-empty target so the author repair
        // lands on the orphan edge.
        for trans in &state.transitions {
            if let Some(target) = first_nonempty_target(&trans.target) {
                // The orphan edge itself, not its owning state: the
                // repair is on this `<transition>`, and §2.1.2 reads
                // the anchor down the containment chain from wherever
                // the record says it is — so a transition inside an
                // anchored state still answers with that state, while
                // a transition carrying its own anchor answers with
                // the nearer one.
                out.push(
                    model.locate(
                        ScxmlSemanticError::DeadTransition {
                            state: state.id.clone(),
                            target,
                            alternative,
                        }
                        .into(),
                        trans.source_location.as_ref(),
                        source,
                    ),
                );
                continue 'states;
            }
        }
        out.push(
            model.locate(
                ScxmlSemanticError::UnreachableState {
                    state_id: state.id.clone(),
                    alternative,
                }
                .into(),
                state.source_location.as_ref(),
                source,
            ),
        );
    }

    out
}

/// The entered sibling `state` is an alternative to, if it has one.
///
/// Siblings are the children of one parent (the document's top level when
/// the state has none). They are alternatives only under a parent that is
/// not a `<parallel>`: a parallel parent that was entered would have entered
/// this child too (§scxml-3.4), so an orphan under one has no entered
/// sibling to be an alternative to. The first entered sibling in document
/// order is named, so the message is the same on every run.
fn alternative_to(
    model: &SCXMLModel,
    reach: &HashSet<String>,
    state: &crate::model::State,
) -> Option<Alternative> {
    let parent_is_parallel = state
        .parent
        .as_ref()
        .and_then(|p| model.states.get(p))
        .is_some_and(|p| p.is_parallel);
    if parent_is_parallel {
        return None;
    }
    model
        .states
        .values()
        .filter(|s| s.parent == state.parent && s.id != state.id && reach.contains(&s.id))
        .min_by_key(|s| s.document_order)
        .map(|s| Alternative {
            sibling: s.id.clone(),
            top_level: state.parent.is_none(),
        })
}

/// First whitespace-separated non-empty target on a transition's
/// `target` attribute. Returns `None` for targetless transitions
/// (internal / executable-only) and for attributes containing only
/// whitespace, which the parser already accepts as the targetless
/// shape.
fn first_nonempty_target(raw: &str) -> Option<String> {
    raw.split_whitespace().next().map(String::from)
}

/// BFS over the design-time entry-edge set. Returns the set of state
/// ids in `model.states` that are reachable from the seed
/// configuration; history pseudostates themselves are never in the
/// set (they are redirection nodes, not states the runtime ever
/// enters).
fn compute_reach_set(model: &SCXMLModel) -> HashSet<String> {
    let mut reach: HashSet<String> = HashSet::new();
    let mut queue: VecDeque<String> = VecDeque::new();

    // Seed: explicit document `initial` attribute(s), or the
    // document-order first top-level state if absent (§scxml-3.2
    // default).
    if model.initial.is_empty() {
        if let Some((id, _)) = model
            .states
            .iter()
            .filter(|(_, s)| s.parent.is_none())
            .min_by_key(|(_, s)| s.document_order)
        {
            queue.push_back(id.clone());
        }
    } else {
        for target in model.initial.split_whitespace() {
            queue.push_back(target.to_string());
        }
    }

    while let Some(id) = queue.pop_front() {
        // History pseudostate: redirect to default_target per W3C
        // SCXML §3.10. The history id itself is not added to the
        // reach set — it is a redirection node, not a runtime state.
        if let Some(hi) = model.history_states.get(&id) {
            if !hi.default_target.is_empty() {
                for target in hi.default_target.split_whitespace() {
                    queue.push_back(target.to_string());
                }
            }
            continue;
        }

        // Unknown id. `scxml_references::validate` — reached through
        // `analyzer::can_generate_static`, which runs ahead of this
        // pass — rejects every unresolved `<transition target>`,
        // `<state initial>` and `<history>` default, so an id that is
        // neither a state nor a history pseudostate cannot arrive from
        // the document text. What can still arrive is a synthesised id
        // (the analyzer's derived entry chains), so the arm skips
        // silently rather than asserting.
        let state = match model.states.get(&id) {
            Some(s) => s,
            None => continue,
        };

        if !reach.insert(id.clone()) {
            continue;
        }
        // §scxml-3.6 — entering a state implicitly enters every
        // compound ancestor up to the document root. The parent is
        // *enqueued*, not merely marked: an entered ancestor is a full
        // member of the active configuration, so its own edges are
        // live. Two consequences the validator would otherwise miss,
        // both of them the dominant shapes in the W3C IRP suite:
        //
        //   * §scxml-3.13 — transition selection climbs the ancestor
        //     chain, so a compound state's `<transition
        //     event="timeout" target="fail"/>` can fire while a child
        //     is active. Marking `s0` reached without walking it left
        //     `fail` reported as an orphan.
        //   * §scxml-3.4 — entering one region of a `<parallel>`
        //     enters the parallel, which enters every sibling region.
        //     Marking the parallel reached without walking it skipped
        //     the all-regions cascade and left the siblings dead.
        //
        // The dequeue path's own `reach.insert` guard terminates the
        // climb: an ancestor already in the set is popped and skipped.
        // This matters because the BFS seed (`model.initial`) is the
        // deep-resolved leaf and never goes through the compound
        // parent directly — the parser's `resolve_deep_initial`
        // collapses `<state id="P" initial="C">` to `C`.
        if let Some(parent_id) = state.parent.clone() {
            queue.push_back(parent_id);
        }

        // Entry cascade.
        if state.is_final {
            // Final states terminate the cascade.
        } else if state.is_parallel {
            // §scxml-3.4 — entering a `<parallel>` enters every
            // non-history child region simultaneously.
            for (cid, child) in model.states.iter() {
                if child.parent.as_deref() == Some(&state.id) {
                    queue.push_back(cid.clone());
                }
            }
        } else if !state.initial.is_empty() {
            // Compound state with explicit `initial` (the parser
            // populates this for every compound state — either from
            // the attribute or the document-order default-first-child
            // fallback). Enqueue every whitespace-separated target
            // to honor the parallel-initial-entry shape.
            for target in state.initial.split_whitespace() {
                queue.push_back(target.to_string());
            }
        }

        // A decision region. A compound state the author marked
        // `sce:assumed`, whose `sce:assumed-candidates` are ids of its own
        // child states, makes a choice between readings of the
        // specification: `initial` is the reading taken and the other
        // children are the readings not taken, entered only if the choice
        // changes (§scxml-3.3 initial-cascade). They are alternatives, not
        // dead code, so they join the reach set. Without this the region the
        // authoring tools ask for -- the way to write a guess a case can
        // contradict where no script engine is allowed -- would be refused
        // for the very states that make it one.
        //
        // Narrow on purpose: the marker must be `assumed` (a question the
        // owner has not answered is `unresolved`, and an unanswered question
        // is not a reading), and EVERY candidate must be a direct child of
        // the marked state. A child that is no candidate, or a candidate
        // elsewhere in the tree, is still an orphan.
        for marker in &state.unresolved {
            if marker.kind != MarkerKind::Assumed || marker.candidates.is_empty() {
                continue;
            }
            let all_children = marker.candidates.iter().all(|candidate| {
                model
                    .states
                    .get(candidate)
                    .is_some_and(|child| child.parent.as_deref() == Some(state.id.as_str()))
            });
            if all_children {
                for candidate in &marker.candidates {
                    queue.push_back(candidate.clone());
                }
            }
        }

        // Transition `target` edges contribute regardless of state
        // category (compound / parallel / atomic). Multi-target
        // attributes (§scxml-3.13) enqueue every part.
        for trans in &state.transitions {
            for target in trans.target.split_whitespace() {
                queue.push_back(target.to_string());
            }
        }
    }

    reach
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::forge::diagnostic::ToDiagnostics;
    use crate::model::{HistoryInfo, SCXMLModel, State, Transition};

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

    fn transition_to(target: &str) -> Transition {
        Transition {
            target: target.to_string(),
            ..Default::default()
        }
    }

    fn insert_states(model: &mut SCXMLModel, states: Vec<State>) {
        for s in states {
            model.states.insert(s.id.clone(), s);
        }
    }

    /// Two-state happy path: initial leads to a state with a self
    /// loop. Both states are reachable; the validator passes.
    #[test]
    fn flat_initial_plus_loop_is_reachable() {
        let mut model = SCXMLModel {
            initial: "idle".to_string(),
            ..Default::default()
        };
        let mut idle = state("idle", 0);
        idle.transitions.push(transition_to("running"));
        let mut running = state("running", 1);
        running.transitions.push(transition_to("idle"));
        insert_states(&mut model, vec![idle, running]);
        assert!(validate(&model, "test.scxml").is_ok());
    }

    /// State declared but with no path from initial — `UnreachableState`
    /// fires because the orphan has no transitions to surface.
    #[test]
    fn orphan_state_without_transitions_emits_unreachable_state() {
        let mut model = SCXMLModel {
            initial: "idle".to_string(),
            ..Default::default()
        };
        let idle = state("idle", 0);
        let orphan = state("orphan", 1);
        insert_states(&mut model, vec![idle, orphan]);
        let err = validate(&model, "test.scxml").expect_err("orphan must be rejected");
        let diags = err.error.to_diagnostics();
        assert_eq!(diags.len(), 1);
        assert_eq!(diags[0].code.as_str(), "scxml/unreachable-state");
        assert_eq!(diags[0].actual.as_deref(), Some("orphan"));
    }

    /// Orphan state carrying a transition fires the per-transition
    /// variant in preference — the (state, target) pair points the
    /// author at the concrete element to repair.
    #[test]
    fn orphan_state_with_transition_emits_dead_transition() {
        let mut model = SCXMLModel {
            initial: "idle".to_string(),
            ..Default::default()
        };
        let idle = state("idle", 0);
        let mut orphan = state("orphan", 1);
        orphan.transitions.push(transition_to("idle"));
        insert_states(&mut model, vec![idle, orphan]);
        let err = validate(&model, "test.scxml").expect_err("orphan must be rejected");
        let diags = err.error.to_diagnostics();
        assert_eq!(diags.len(), 1);
        assert_eq!(diags[0].code.as_str(), "scxml/dead-transition");
        assert_eq!(diags[0].actual.as_deref(), Some("idle"));
    }

    /// Compound state initial-cascade — entering parent `<state>` with
    /// `initial="child_a"` enters child_a; sibling child_b stays
    /// reachable only if a transition leads to it.
    #[test]
    fn compound_initial_cascade_enters_initial_child() {
        let mut model = SCXMLModel {
            initial: "parent".to_string(),
            ..Default::default()
        };
        let mut parent = state("parent", 0);
        parent.initial = "child_a".to_string();
        let child_a = child("child_a", "parent", 1);
        let child_b = child("child_b", "parent", 2);
        insert_states(&mut model, vec![parent, child_a, child_b]);
        // child_b has no incoming edge and is not parent's initial →
        // unreachable (parent is reachable; child_a is reachable via
        // cascade; child_b is the orphan).
        let err = validate(&model, "test.scxml").expect_err("child_b must be orphan");
        let diags = err.error.to_diagnostics();
        assert_eq!(diags[0].actual.as_deref(), Some("child_b"));
    }

    /// `<parallel>` entry enters every non-history child region per
    /// §scxml-3.4 — both regions stay reachable even without an
    /// explicit `initial`.
    #[test]
    fn parallel_enters_every_child_region() {
        let mut model = SCXMLModel {
            initial: "par".to_string(),
            ..Default::default()
        };
        let mut par = state("par", 0);
        par.is_parallel = true;
        let region_a = child("region_a", "par", 1);
        let region_b = child("region_b", "par", 2);
        insert_states(&mut model, vec![par, region_a, region_b]);
        assert!(validate(&model, "test.scxml").is_ok());
    }

    /// History pseudostate's `default_target` makes the target
    /// reachable per §scxml-3.10, even when no transition
    /// directly names the state.
    #[test]
    fn history_default_target_seeds_reachability() {
        let mut model = SCXMLModel {
            initial: "h".to_string(),
            ..Default::default()
        };
        // The history pseudostate is the document `initial`; it
        // redirects to `armed`. Without the redirect, `armed` would
        // be unreachable.
        let armed = state("armed", 0);
        insert_states(&mut model, vec![armed]);
        model.history_states.insert(
            "h".to_string(),
            HistoryInfo {
                parent: String::new(),
                presence: None,
                history_type: "shallow".to_string(),
                default_target: "armed".to_string(),
                default_targets: vec!["armed".to_string()],
                leaf_target: "armed".to_string(),
                default_actions: Vec::new(),
                source_location: None,
            },
        );
        assert!(validate(&model, "test.scxml").is_ok());
    }

    /// A decision region: `rule` is marked `sce:assumed` with its children
    /// as candidates, `taken` is its `initial` and the document's deep
    /// `initial` (what the parser resolves it to). `extra` are further
    /// children, `candidates` what the marker lists.
    fn region(
        kind: MarkerKind,
        candidates: &[&str],
        extra_children: &[&str],
        alt_parent: Option<&str>,
    ) -> SCXMLModel {
        let mut model = SCXMLModel {
            initial: "taken".to_string(),
            ..Default::default()
        };
        let mut rule = state("rule", 0);
        rule.initial = "taken".to_string();
        rule.unresolved = vec![crate::provenance::UnresolvedMarker {
            id: "R".to_string(),
            kind,
            candidates: candidates.iter().map(|c| c.to_string()).collect(),
            ..Default::default()
        }];
        let taken = child("taken", "rule", 1);
        let mut alt = state("alt", 2);
        alt.parent = alt_parent.map(str::to_string);
        let mut states = vec![rule, taken, alt];
        for (n, id) in extra_children.iter().enumerate() {
            states.push(child(id, "rule", 3 + n as u32));
        }
        insert_states(&mut model, states);
        model
    }

    /// The readings an author did not take are alternatives, not dead code
    /// (§scxml-3.3): the region is accepted.
    #[test]
    fn a_decision_regions_alternatives_are_reachable() {
        let model = region(MarkerKind::Assumed, &["taken", "alt"], &[], Some("rule"));
        assert!(validate(&model, "test.scxml").is_ok());
    }

    /// Narrow: a child the marker does not list is still an orphan.
    #[test]
    fn a_child_that_is_no_candidate_is_still_an_orphan() {
        let model = region(
            MarkerKind::Assumed,
            &["taken", "alt"],
            &["stray"],
            Some("rule"),
        );
        let err = validate(&model, "test.scxml").expect_err("stray is no alternative");
        let diags = err.error.to_diagnostics();
        assert_eq!(diags.len(), 1);
        assert_eq!(diags[0].code.as_str(), "scxml/unreachable-state");
        assert_eq!(diags[0].actual.as_deref(), Some("stray"));
    }

    /// An open question is not a reading: `unresolved` makes no region.
    #[test]
    fn an_unresolved_marker_makes_no_region() {
        let model = region(MarkerKind::Unresolved, &["taken", "alt"], &[], Some("rule"));
        let err = validate(&model, "test.scxml").expect_err("alt is dead code");
        assert_eq!(err.error.to_diagnostics()[0].actual.as_deref(), Some("alt"));
    }

    /// Every candidate must be a direct child: one elsewhere in the tree
    /// makes the marker no region, so the orphan is still found.
    #[test]
    fn a_candidate_that_is_not_a_child_makes_no_region() {
        let model = region(MarkerKind::Assumed, &["taken", "alt"], &[], None);
        let err = validate(&model, "test.scxml").expect_err("alt is not the region's child");
        assert_eq!(err.error.to_diagnostics()[0].actual.as_deref(), Some("alt"));
    }

    /// Empty `initial` → parser's first-top-level-state default
    /// applies. Verify a single top-level state without any
    /// `initial` attribute still reaches itself.
    #[test]
    fn empty_initial_falls_back_to_first_top_level_state() {
        let mut model = SCXMLModel::default();
        let only = state("only", 0);
        insert_states(&mut model, vec![only]);
        assert!(validate(&model, "test.scxml").is_ok());
    }

    /// Empty model short-circuits — `NoStates` is the earlier-firing
    /// diagnostic; reachability has nothing to walk.
    #[test]
    fn empty_model_is_silent() {
        let model = SCXMLModel::default();
        assert!(validate(&model, "test.scxml").is_ok());
    }

    /// What an orphan's message says, one string per finding in document order.
    fn messages(model: &SCXMLModel) -> Vec<String> {
        findings(model, "test.scxml")
            .into_iter()
            .map(|f| f.error.to_string())
            .collect()
    }

    /// A top-level orphan beside the entered initial state is its alternative: the message
    /// names that sibling and says the states are top-level.
    #[test]
    fn a_top_level_orphan_names_the_entered_sibling() {
        let mut model = SCXMLModel {
            initial: "a".to_string(),
            ..Default::default()
        };
        insert_states(&mut model, vec![state("a", 0), state("b", 1)]);
        let said = messages(&model);
        assert_eq!(said.len(), 1);
        assert!(said[0].contains("sibling of 'a'"), "{}", said[0]);
        assert!(
            said[0].contains("top-level states are alternatives"),
            "{}",
            said[0]
        );
    }

    /// A state with no entered sibling gets the bare message: here the orphan's only sibling is
    /// itself an orphan (both are children of an unreachable compound).
    #[test]
    fn an_orphan_with_no_entered_sibling_keeps_the_bare_message() {
        let mut model = SCXMLModel {
            initial: "a".to_string(),
            ..Default::default()
        };
        let mut island = state("island", 1);
        island.children = vec!["left".to_string(), "right".to_string()];
        insert_states(
            &mut model,
            vec![
                state("a", 0),
                island,
                child("left", "island", 2),
                child("right", "island", 3),
            ],
        );
        let said = messages(&model);
        assert_eq!(said.len(), 3, "{said:?}");
        // `island` is an alternative of `a`; its two children are not alternatives of anything
        // that is entered.
        assert!(said[0].contains("sibling of 'a'"), "{}", said[0]);
        assert_eq!(
            said[1],
            "State 'left' is unreachable from the document initial configuration"
        );
        assert_eq!(
            said[2],
            "State 'right' is unreachable from the document initial configuration"
        );
    }

    /// Siblings are not alternatives under a `<parallel>`: an entered parallel enters every
    /// region (§scxml-3.4), so a region is never an orphan beside an entered one. An orphan
    /// region of a parallel that is itself not entered has no entered sibling either.
    #[test]
    fn a_region_of_a_parallel_is_never_described_as_an_alternative() {
        let mut model = SCXMLModel {
            initial: "a".to_string(),
            ..Default::default()
        };
        let mut par = state("par", 1);
        par.is_parallel = true;
        par.children = vec!["r1".to_string(), "r2".to_string()];
        insert_states(
            &mut model,
            vec![
                state("a", 0),
                par,
                child("r1", "par", 2),
                child("r2", "par", 3),
            ],
        );
        let said = messages(&model);
        assert_eq!(said.len(), 3, "{said:?}");
        assert!(
            said[0].contains("'par'") && said[0].contains("sibling of 'a'"),
            "{}",
            said[0]
        );
        assert!(!said[1].contains("sibling of"), "{}", said[1]);
        assert!(!said[2].contains("sibling of"), "{}", said[2]);
    }

    /// The first entered sibling in document order is the one named.
    #[test]
    fn the_first_entered_sibling_in_document_order_is_named() {
        let mut model = SCXMLModel {
            initial: "y".to_string(),
            ..Default::default()
        };
        let mut y = state("y", 1);
        y.transitions.push(transition_to("x"));
        insert_states(&mut model, vec![state("x", 0), y, state("z", 2)]);
        let said = messages(&model);
        assert_eq!(said.len(), 1);
        assert!(said[0].contains("sibling of 'x'"), "{}", said[0]);
    }
}
