// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! Every node of a statechart that may carry a requirement, where it stands in the
//! document, and the references it carries.

use crate::forge::error::SourceLocation;
use crate::model::SCXMLModel;
use crate::provenance::{RequirementId, SpecProvenance};
use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
pub struct RequirementRecord<'a> {
    /// Hierarchical path identifying the IR node — e.g.
    /// `"states.armed"`, `"states.armed.transitions[0]"`,
    /// `"states.armed.on_entry_blocks[0][1]"`,
    /// `"states.armed.invokes[0]"`. Stable across re-parses of the
    /// same document.
    pub node_path: String,
    /// Lowercase short tag for routing — `state` / `transition` /
    /// `action` / `invoke`. Action records additionally carry the
    /// SCXML element name (`raise`/`send`/...) on `action_type`.
    pub node_type: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub action_type: Option<&'a str>,
    /// Verbatim requirement ids in document order. Emitted even when
    /// empty: it is the record's defining field, and a consumer
    /// reading `record.requirement_ids` must not find it undefined on
    /// a node annotated only with `sce:provenance`.
    pub requirement_ids: Vec<&'a str>,
    /// `sce:provenance` spec-document anchors in document order,
    /// verbatim from the IR — SCE never reads the documents they name.
    ///
    /// Omitted entirely when the node carries none, which is what
    /// keeps a document without `sce:provenance` byte-identical to the
    /// pre-Item-7 report.
    #[serde(skip_serializing_if = "<[SpecProvenance]>::is_empty")]
    pub spec_provenance: &'a [SpecProvenance],
    #[serde(skip_serializing_if = "Option::is_none")]
    pub location: Option<&'a SourceLocation>,
}

/// One annotated IR node, as the walk found it.
///
/// [`RequirementRecord`] is the *wire* projection and carries only what
/// the NDJSON consumer contract promises. This carries that plus what a
/// caller inside the crate needs and the wire does not offer — today,
/// whether the node also holds an `<sce:unresolved>` marker, which
/// `requirement_manifest` needs to tell an honest "I did not know" from
/// a claim of implementation.
///
/// Kept a separate type rather than widening the record, because the
/// record's shape is a promise to consumers parsing stdout line by
/// line: a field added for an in-crate caller would change every line
/// of every report to serve something no consumer asked for.
pub struct AnnotatedNode<'a> {
    pub record: RequirementRecord<'a>,
    /// Whether this node carries at least one `<sce:unresolved>`.
    pub unresolved: bool,
    /// The IR node itself, for a reading that needs more than the
    /// annotation — the transition table needs `event` / `cond` /
    /// `target` / the delay, none of which the wire record carries.
    ///
    /// Borrowed rather than copied into flat columns here, because the
    /// columns are the table's business: putting them on the shared
    /// node would make every reading pay for the widest one.
    pub subject: NodeSubject<'a>,
}

/// Where an executable action sits.
///
/// ⭐ This replaced a `entry: bool`, and the replacement is the repair
/// rather than tidying around it. An action can sit in `<onentry>`, in
/// `<onexit>`, or inside a `<transition>` — three places, and a
/// boolean can name two. The walk below reached exactly the two the
/// boolean could describe, so `sce:req` on a transition's own action
/// was read by nobody while the parser stored it and every backend
/// emitted it. A type that cannot express the third case is how the
/// third case goes missing without an argument about it.
///
/// ⚠ Five places now, not three. `<initial>` and `<history>` each carry
/// a default transition whose executable content the IR stores as a
/// bare action vector — no transition node of its own — and the walk
/// reached neither until an annotation placed there was measured
/// reaching no reader.
///
/// An action nested inside `<if>` / `<foreach>` keeps the site of the
/// block it sits in: it runs when that block runs. Its `node_path` is
/// what says how deep it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActionSite<'a> {
    Entry,
    Exit,
    /// Executable content inside the `<transition>` itself — run when
    /// the transition is taken, not when a state is entered or left.
    /// `index` is the transition's position in its state.
    Transition {
        index: usize,
    },
    /// Inside the default transition of a state's `<initial>`.
    Initial,
    /// Inside the default transition of the `<history>` named here —
    /// run when that history has no stored configuration.
    HistoryDefault {
        history: &'a str,
    },
}

/// Which kind of IR node a walk entry is, with the node behind it.
pub enum NodeSubject<'a> {
    State(&'a crate::model::State),
    Transition {
        state: &'a crate::model::State,
        /// Position among the state's transitions, which is how an
        /// author-facing label names a transition that has no id.
        index: usize,
        transition: &'a crate::model::Transition,
    },
    /// `site` says which of the five places the action sits in; the
    /// table prints each as a different pseudo-event.
    Action {
        state: &'a crate::model::State,
        action: &'a crate::model::Action,
        site: ActionSite<'a>,
    },
    Invoke {
        state: &'a crate::model::State,
        index: usize,
        base: &'a crate::model::InvokeBase,
    },
    /// A top-level `<script>` — §scxml-5.8 executable content that
    /// belongs to the DOCUMENT, not to any state.
    ///
    /// ⚠ It is an `Action` like the others, and it is a separate variant
    /// only because [`NodeSubject::Action`] carries the `&State` that
    /// owns it and this one has no owner. Giving it a borrowed state
    /// would have meant inventing a state the document never wrote.
    GlobalScript {
        /// Position among `model.global_scripts`, which is how a path
        /// names a script that has no id.
        index: usize,
        action: &'a crate::model::Action,
    },
    /// A `<data>` — §scxml-5.2. `state` is the state whose `<datamodel>`
    /// declares it, and `None` for the document's own `<datamodel>`,
    /// which belongs to no state for the reason a top-level `<script>`
    /// does not.
    ///
    /// ⚠ Absent until 2026-09-28, with the parser dropping the annotation
    /// too — both halves of the defect `GlobalScript` had (S2). A guessed
    /// threshold is a variable's initial value, so the node an author most
    /// often marks was the one no reading could see.
    Variable {
        state: Option<&'a crate::model::State>,
        variable: &'a crate::model::Variable,
    },
}

impl<'a> NodeSubject<'a> {
    /// The `<sce:unresolved>` markers the node itself carries.
    ///
    /// Here rather than in the unresolved check so that check can sit on
    /// this walk instead of keeping its own, which is what it did — and
    /// its own stopped short of a transition's actions, so
    /// `--strict-unresolved` passed a placeholder this walk could see.
    pub fn unresolved(&self) -> &'a [crate::provenance::UnresolvedMarker] {
        match self {
            NodeSubject::State(state) => &state.unresolved,
            NodeSubject::Transition { transition, .. } => &transition.unresolved,
            NodeSubject::Action { action, .. } => &action.unresolved,
            NodeSubject::Invoke { base, .. } => &base.unresolved,
            NodeSubject::GlobalScript { action, .. } => &action.unresolved,
            NodeSubject::Variable { variable, .. } => &variable.unresolved,
        }
    }

    /// The condition under which the node is present (ADR 0057 §7): its own
    /// and those of the elements around it, in canonical form. `None` for a
    /// node present in every variant, and for every node of a variant.
    pub fn presence(&self) -> Option<&'a crate::presence_condition::CanonicalCondition> {
        match self {
            NodeSubject::State(state) => state.presence.as_ref(),
            NodeSubject::Transition { transition, .. } => transition.presence.as_ref(),
            NodeSubject::Action { action, .. } => action.presence.as_ref(),
            NodeSubject::Invoke { base, .. } => base.presence.as_ref(),
            NodeSubject::GlobalScript { action, .. } => action.presence.as_ref(),
            NodeSubject::Variable { variable, .. } => variable.presence.as_ref(),
        }
    }
}

/// One row per `<data>` in a `<datamodel>`, in document order.
fn push_variables<'a>(
    out: &mut Vec<AnnotatedNode<'a>>,
    state: Option<&'a crate::model::State>,
    prefix: &str,
    variables: &'a [crate::model::Variable],
) {
    for (index, variable) in variables.iter().enumerate() {
        out.push(AnnotatedNode {
            record: RequirementRecord {
                node_path: format!("{prefix}[{index}]"),
                node_type: "data",
                action_type: None,
                requirement_ids: refs_of(&variable.req),
                spec_provenance: &variable.provenance,
                location: variable.source_location.as_ref(),
            },
            unresolved: !variable.unresolved.is_empty(),
            subject: NodeSubject::Variable { state, variable },
        });
    }
}

/// Every node that can carry `sce:req`, annotated or not, in stable
/// document order — states sorted by `document_order`, and inside each
/// state transitions → on_entry_blocks → on_exit_blocks → invokes →
/// the `<initial>` default transition's actions → each child
/// `<history>`'s default actions. Every action is followed by the
/// actions nested inside it, to any depth.
///
/// THE traversal. Three readings sit on it and none of them re-walks:
/// the NDJSON report and the manifest comparison take the annotated
/// subset, the transition table takes all of it. So the three cannot
/// disagree about which nodes exist or what a `node_path` is — and a
/// requirement's classification and its row in the table are answers
/// about the same node rather than two walks that happen to agree.
///
/// # A transition's own actions are reached (HOLE-3, closed)
///
/// They were not, until 2026-09-12: the loop descended into
/// `on_entry_blocks`, `on_exit_blocks` and `invokes` and took a
/// `<transition>` whole, so `sce:req` on executable content *inside*
/// a transition reached the IR, was emitted by every backend, and was
/// read by nobody. All three readings sit on this walk, so the
/// annotation was absent from the report, absent from the table, and
/// reported `missing` by the manifest comparison however carefully it
/// had been written — a silent wrong answer, not a gap.
///
/// The repair was to [`ActionSite`]: the site of an action is
/// three-valued and the walk carried a `bool`, which is why exactly
/// the two cases a boolean can name were the two it reached.
///
/// ⚠ The defect was in this walk and **not in the parse** — an
/// earlier note here reasoned otherwise and was wrong.
/// `collect_sce_req` has one call site, but it sits inside
/// `collect_sce_traceability`, which has eleven, and a transition's
/// action is one of them.
///
/// # ⚠ What widening it exposed, measured and left open
///
/// Two things, both consequences rather than regressions:
///
/// **The unclaimed block dilutes.** On the ISO 13400-2 §12.6 document
/// the table went 27 rows to 32, and its `(none)` block went **2 to
/// 7**. The five new rows are transition actions carrying no
/// `sce:req` — but they are not "behaviour the specification never
/// asked for", which is what that block is supposed to mean.
/// `states.initialized.transitions[0].actions[0]` is the `<cancel>`
/// that implements `3.DoIP-085`, *"the initial inactivity timer shall
/// be stopped"* — asked for, and annotated one level up on the
/// transition.
///
/// **Because a transition's annotation does not inherit onto its
/// actions, while an `<onentry>`'s does.** Measured on the witness
/// fixture: `on_entry_blocks[0][0]` carries `["REQ_LOG_LEAF",
/// "REQ_ONENTRY"]` — the block's id inherited onto the child — while
/// `transitions[0].actions[0]` carries only `["REQ_TRANS_LOG"]`, not
/// the enclosing `REQ_TRANS_GO`. `docs/SCE_ACCEPTED_SUBSET.md` §2.10
/// promises inheritance for `<onentry>` / `<onexit>` and says nothing
/// about transitions, so the behaviour matches the written contract —
/// the asymmetry was simply invisible until these nodes became
/// readable.
///
/// ⚠⚠ Not changed here, deliberately. HOLE-3 was "the annotation on
/// the action is read", and extending inheritance is a different
/// decision: it alters parse semantics and what
/// `sce_annotation_emission.rs` requires every backend to emit. The
/// choice is between annotating such actions document-side and making
/// `<transition>` inherit the way `<onentry>` does, and it wants its
/// own round rather than being folded into this one.
pub fn walk_nodes(model: &SCXMLModel) -> Vec<AnnotatedNode<'_>> {
    let mut out = Vec::new();
    // §scxml-5.3.3: the document's `<datamodel>` is initialised before
    // anything runs, so its variables lead the walk.
    push_variables(&mut out, None, "variables", &model.variables);
    // §scxml-5.8: a top-level `<script>` is executable content the
    // document runs before any state is entered, so it leads the walk.
    //
    // ⚠ It was absent entirely, and that absence was half of a defect
    // whose other half was in the parser: the annotation was dropped at
    // parse AND unreachable here, so repairing either alone still left
    // an author's `sce:req` unread by every consumer of this walk.
    for (index, action) in model.global_scripts.iter().enumerate() {
        out.push(AnnotatedNode {
            record: RequirementRecord {
                node_path: format!("global_scripts[{index}]"),
                node_type: "action",
                action_type: Some(action.action_type.as_str()),
                requirement_ids: refs_of(&action.req),
                spec_provenance: &action.provenance,
                location: action.source_location.as_ref(),
            },
            unresolved: !action.unresolved.is_empty(),
            subject: NodeSubject::GlobalScript { index, action },
        });
    }
    let mut states: Vec<&crate::model::State> = model.states.values().collect();
    states.sort_by_key(|s| s.document_order);
    for state in states {
        out.push(AnnotatedNode {
            record: RequirementRecord {
                node_path: format!("states.{}", state.id),
                node_type: "state",
                action_type: None,
                requirement_ids: refs_of(&state.req),
                spec_provenance: &state.provenance,
                location: state.source_location.as_ref(),
            },
            unresolved: !state.unresolved.is_empty(),
            subject: NodeSubject::State(state),
        });
        // A state's own `<datamodel>`, right after the state that
        // declares it.
        push_variables(
            &mut out,
            Some(state),
            &format!("states.{}.datamodel", state.id),
            &state.datamodel,
        );
        for (i, transition) in state.transitions.iter().enumerate() {
            out.push(AnnotatedNode {
                record: RequirementRecord {
                    node_path: format!("states.{}.transitions[{i}]", state.id),
                    node_type: "transition",
                    action_type: None,
                    requirement_ids: refs_of(&transition.req),
                    spec_provenance: &transition.provenance,
                    location: transition.source_location.as_ref(),
                },
                unresolved: !transition.unresolved.is_empty(),
                subject: NodeSubject::Transition {
                    state,
                    index: i,
                    transition,
                },
            });
            // Immediately after their transition, so the walk stays in
            // document order: a reader following `node_path` down the
            // list meets the transition and then what it does.
            push_actions(
                &mut out,
                state,
                ActionSite::Transition { index: i },
                &format!("states.{}.transitions[{i}].actions", state.id),
                &transition.actions,
            );
        }
        for (i, block) in state.on_entry_blocks.iter().enumerate() {
            push_actions(
                &mut out,
                state,
                ActionSite::Entry,
                &format!("states.{}.on_entry_blocks[{i}]", state.id),
                block,
            );
        }
        for (i, block) in state.on_exit_blocks.iter().enumerate() {
            push_actions(
                &mut out,
                state,
                ActionSite::Exit,
                &format!("states.{}.on_exit_blocks[{i}]", state.id),
                block,
            );
        }
        for (i, invoke) in state.invokes.iter().enumerate() {
            let base = match invoke {
                crate::model::Invoke::Scxml(info) => &info.common.base,
                crate::model::Invoke::Hybrid(info) => &info.common.base,
                crate::model::Invoke::MeshRpc(info) => &info.base,
                crate::model::Invoke::Unsupported(info) => &info.base,
            };
            out.push(AnnotatedNode {
                record: RequirementRecord {
                    node_path: format!("states.{}.invokes[{i}]", state.id),
                    node_type: "invoke",
                    action_type: None,
                    requirement_ids: refs_of(&base.req),
                    spec_provenance: &base.provenance,
                    location: None,
                },
                unresolved: !base.unresolved.is_empty(),
                subject: NodeSubject::Invoke {
                    state,
                    index: i,
                    base,
                },
            });
        }
        push_actions(
            &mut out,
            state,
            ActionSite::Initial,
            &format!("states.{}.initial_transition_actions", state.id),
            &state.initial_transition_actions,
        );
        // From `history_states`, the one place every history's default
        // actions live, whether the history is its parent's initial child
        // or a transition's target.
        for (history, info) in model
            .history_states
            .iter()
            .filter(|(_, info)| info.parent == state.id)
        {
            push_actions(
                &mut out,
                state,
                ActionSite::HistoryDefault { history },
                &format!("history_states.{history}.default_actions"),
                &info.default_actions,
            );
        }
    }
    out
}

/// One row per action in `actions`, and — immediately after each — one
/// per action nested inside it, to any depth.
///
/// The nesting comes from [`crate::model::Action::nested_blocks`], the
/// single definition of what lies inside an action, and the
/// `node_path` segment is that function's field path, so a path walks
/// the serialised model exactly.
fn push_actions<'a>(
    out: &mut Vec<AnnotatedNode<'a>>,
    state: &'a crate::model::State,
    site: ActionSite<'a>,
    prefix: &str,
    actions: &'a [crate::model::Action],
) {
    for (j, action) in actions.iter().enumerate() {
        let node_path = format!("{prefix}[{j}]");
        out.push(AnnotatedNode {
            record: RequirementRecord {
                node_path: node_path.clone(),
                node_type: "action",
                action_type: Some(action.action_type.as_str()),
                requirement_ids: refs_of(&action.req),
                spec_provenance: &action.provenance,
                location: action.source_location.as_ref(),
            },
            unresolved: !action.unresolved.is_empty(),
            subject: NodeSubject::Action {
                state,
                action,
                site,
            },
        });
        for block in action.nested_blocks() {
            push_actions(
                out,
                state,
                site,
                &format!("{node_path}.{}", block.path),
                block.actions,
            );
        }
    }
}

fn refs_of(ids: &[RequirementId]) -> Vec<&str> {
    ids.iter().map(|r| r.0.as_str()).collect()
}
