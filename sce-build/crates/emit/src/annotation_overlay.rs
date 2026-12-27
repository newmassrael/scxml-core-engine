// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! What a diagram must be told in order to draw the annotation family —
//! NL→IR closure ledger row G2.
//!
//! The visualizer renders no annotation today, so the picture a reviewer
//! reads cannot say which element a requirement claims and which is
//! unclaimed. It cannot be fixed inside the browser, and the reason is
//! recorded rather than assumed (Requirement-closure RFC, Atomic C, Q1):
//!
//! > **E cannot come first.** The visualizer builds its graph in the
//! > browser from its own `DOMParser` walk and lays it out with a
//! > constraint solver; `sce-build-wasm` exports only codegen. Its output
//! > is not bytes a test can compare, and it is a second walk. So E later
//! > draws the SAME closure C derives, not the other way round.
//!
//! ## ⛔ The one thing this module exists to prevent
//!
//! A requirement's evidence is NOT "the nodes carrying its id". It is the
//! dependency closure of those nodes — the arming `<send>`, the `<cancel>`
//! naming it, the target's entry actions, the source's exit actions.
//! Measured over the real pair, **39 of 72 (requirement, dependency)
//! pairs lie on nodes that do not carry the id** ([`crate::acceptance_report`]).
//!
//! A browser that picked nodes by `sce:req` would therefore draw a
//! *different* answer from the one the acceptance report derives, and
//! nobody would find out: a rendered diagram is not bytes a test can
//! diff. So the closure is computed HERE, by calling
//! [`crate::acceptance_report::fragment`] — the report's own function,
//! not a copy of it — and shipped to the browser as data.
//!
//! ⭐ That is why this module has no walk and no traversal of its own. It
//! composes two existing answers: [`crate::requirements_report::walk_nodes`]
//! for what nodes exist and what each claims, and `fragment` for what each
//! requirement depends on. If either moves, this moves with it, because
//! there is nothing here to move independently.
//!
//! ## Why the coordinates travel beside the path
//!
//! `node_path` is SCE's identity for a node (`states.armed.transitions[0]`).
//! The browser's graph is keyed by state id, so something has to bridge
//! the two — and if the browser bridges it by PARSING the path, the path
//! grammar becomes a second implementation living in JavaScript, free to
//! fall behind the one that writes it.
//!
//! So the bridge is published from the side that owns the identity: every
//! node carries the coordinates the browser already has ([`NodeKey`]) next
//! to the path SCE knows it by. The browser matches on those and never
//! parses a path. The print diagram's JSON form (`sce_gen_diagram::diagram::json`)
//! keys its boxes, arrows and rows by the same type, so a host joins a
//! requirement to the element that draws it by comparing keys alone.
//!
//! ## A key names one thing
//!
//! A node that IS an element a drawing shows — a state, a transition, an
//! invoke — carries that element's key as `key`, and no two of them share
//! one: the kind of the element is part of its key, so the first invoke of
//! a state and its first transition are told apart by the key itself, never
//! by a filter on `node_type`. A node that sits INSIDE such an element — an
//! action, a `<data>` — carries the key of the element it sits in as
//! `within`, which is where a drawing shows it.

use serde::Serialize;

use crate::acceptance_report::{fragment, Relation};
use crate::model::SCXMLModel;
use crate::requirements_report::{walk_nodes, ActionSite, NodeSubject};

/// Wire version of the overlay envelope.
///
/// The browser and the CLI read the same producer, so this exists to tell
/// a CACHED page that it is looking at an overlay shape it does not know —
/// a deployed visualizer outlives the build that produced its data.
pub const OVERLAY_WIRE_VERSION: u32 = 2;

/// The stability status of `schemas/sce-annotation-overlay.v2.schema.json`,
/// held to the schema file's own header by `schema_file_declares_status`.
/// `SCE_WIRE_CONTRACTS.md` requires one commit to move both.
pub const OVERLAY_SCHEMA_STATUS: &str = "pre-release";

/// Why a node is in a requirement's fragment, as the wire spells it.
///
/// A projection of [`Relation`], not a second enumeration: the match
/// below is exhaustive, so a relation added to the report cannot reach
/// the browser as a silent omission — it stops the build here instead.
fn relation_slug(relation: Relation) -> &'static str {
    match relation {
        Relation::Cited => "cited",
        Relation::ArmingSend => "arming-send",
        Relation::CancelOfArmingSend => "cancel-of-arming-send",
        Relation::TargetEntry => "target-entry",
        Relation::SourceExit => "source-exit",
        Relation::TransitionAction => "transition-action",
    }
}

/// One element of a document, in the document's own identifiers: the key a
/// drawing of the document names what it draws by.
///
/// The one key every drawing of a document shares. The overlay writes it on
/// each node it ships; the print diagram's JSON form writes it on each box,
/// arrow and table row it draws, and its SVG form on the same elements. A
/// host that holds two of them joins them by comparing keys, so a second
/// spelling of the key, in any of them, would be a join that silently
/// matches nothing.
///
/// Written as an object whose fields name the kind of element: two keys are
/// equal when they have the same fields with the same values. The kind is in
/// the key, so no two different elements of a document share one.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[serde(untagged)]
pub enum NodeKey {
    /// A `<state>`, `<parallel>` or `<final>`, by its id.
    State { state_id: String },
    /// A `<transition>` of the state `state_id`, by its position among the
    /// state's transitions in document order.
    Transition {
        state_id: String,
        transition_index: usize,
    },
    /// An `<invoke>` of the state `state_id`, by its position among the
    /// state's invokes in document order.
    Invoke {
        state_id: String,
        invoke_index: usize,
    },
    /// A `<history>`, by its id.
    History { history_id: String },
    /// The default transition of the `<history>` `history_id`: the one
    /// `<transition>` the history holds, so `transition_index` is always 0.
    HistoryDefault {
        history_id: String,
        transition_index: usize,
    },
}

impl NodeKey {
    /// The key of the state `id`.
    pub fn state(id: &str) -> Self {
        NodeKey::State {
            state_id: id.to_string(),
        }
    }

    /// The key of the `index`-th transition of the state `id`.
    pub fn transition(id: &str, index: usize) -> Self {
        NodeKey::Transition {
            state_id: id.to_string(),
            transition_index: index,
        }
    }

    /// The key of the `index`-th invoke of the state `id`.
    pub fn invoke(id: &str, index: usize) -> Self {
        NodeKey::Invoke {
            state_id: id.to_string(),
            invoke_index: index,
        }
    }

    /// The key of the history `id`.
    pub fn history(id: &str) -> Self {
        NodeKey::History {
            history_id: id.to_string(),
        }
    }

    /// The id of the state or `<history>` the key names, or `None` for a key
    /// of an element that has no id of its own.
    pub fn element_id(&self) -> Option<&str> {
        match self {
            NodeKey::State { state_id } => Some(state_id),
            NodeKey::History { history_id } => Some(history_id),
            NodeKey::Transition { .. }
            | NodeKey::Invoke { .. }
            | NodeKey::HistoryDefault { .. } => None,
        }
    }

    /// The key of the default transition of the history `id`.
    pub fn history_default(id: &str) -> Self {
        NodeKey::HistoryDefault {
            history_id: id.to_string(),
            transition_index: 0,
        }
    }
}

/// Where a drawing shows a node: as the element the key names, or inside it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub enum Place {
    /// The node is the element: a state, a transition, an invoke. Written as
    /// `key`; no two nodes of a document carry the same one.
    #[serde(rename = "key")]
    Is(NodeKey),
    /// The node sits in the element: an action in the transition or state
    /// that runs it, or in a history's default transition, and a `<data>` in
    /// the state that declares it. Written as `within`.
    #[serde(rename = "within")]
    Within(NodeKey),
}

/// One node of the diagram, and what it claims.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct OverlayNode {
    /// SCE's identity for the node.
    pub node_path: String,
    /// `state` / `transition` / `action` / `invoke` — the short tag the
    /// requirements report routes on.
    pub node_type: &'static str,
    /// Where a drawing shows the node, written as `key` or `within`;
    /// `None` for a top-level `<script>` or `<data>`, which no element of a
    /// drawing holds.
    #[serde(flatten)]
    pub place: Option<Place>,
    /// Requirement ids the node claims, verbatim and in document order.
    ///
    /// ⚠ Empty is the POINT of this field, not a missing value: an
    /// element no requirement claims is what the reviewer is looking for,
    /// and the row is emitted so the diagram can mark it rather than
    /// leave it indistinguishable from an element nobody drew.
    pub requirements: Vec<String>,
}

impl OverlayNode {
    /// Whether no requirement claims this node.
    pub fn is_unclaimed(&self) -> bool {
        self.requirements.is_empty()
    }
}

/// One node a requirement's evidence depends on.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct OverlayDependency {
    pub node_path: String,
    /// Why it is in the fragment — see [`relation_slug`].
    pub relation: &'static str,
}

/// One requirement, and the closure its evidence depends on.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct OverlayFragment {
    /// The id, verbatim. SCE never normalises one.
    pub requirement: String,
    /// The dependency closure, exactly as [`crate::acceptance_report::fragment`]
    /// derives it.
    ///
    /// ⚠ Contains nodes that do NOT carry the id — that is the whole
    /// reason this ships instead of being recomputed in the browser.
    pub dependencies: Vec<OverlayDependency>,
}

/// Everything a diagram needs to draw the annotation family.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AnnotationOverlay {
    /// Always [`OVERLAY_WIRE_VERSION`].
    pub v: u32,
    /// The digest of the sources of the generator that wrote it.
    pub generator: &'static str,
    /// Every node the shared walk yields, claimed or not.
    pub nodes: Vec<OverlayNode>,
    /// One per requirement the document claims, in sorted order.
    pub fragments: Vec<OverlayFragment>,
}

impl AnnotationOverlay {
    /// Requirement ids the document claims anywhere.
    pub fn claimed_requirements(&self) -> Vec<&str> {
        self.fragments
            .iter()
            .map(|f| f.requirement.as_str())
            .collect()
    }

    /// Nodes no requirement claims.
    pub fn unclaimed(&self) -> impl Iterator<Item = &OverlayNode> {
        self.nodes.iter().filter(|n| n.is_unclaimed())
    }
}

/// Where a drawing shows a node, in the coordinates the browser's graph
/// already has.
///
/// Derived from the walk's own [`NodeSubject`], so this is a projection of
/// the shared walk rather than a second opinion about where a node is.
fn place(subject: &NodeSubject<'_>) -> Option<Place> {
    Some(match subject {
        NodeSubject::State(state) => Place::Is(NodeKey::state(&state.id)),
        NodeSubject::Transition { state, index, .. } => {
            Place::Is(NodeKey::transition(&state.id, *index))
        }
        NodeSubject::Invoke { state, index, .. } => Place::Is(NodeKey::invoke(&state.id, *index)),
        NodeSubject::Action { state, site, .. } => Place::Within(match site {
            // A transition's own content is drawn with the transition.
            ActionSite::Transition { index } => NodeKey::transition(&state.id, *index),
            // Entry and exit content, and the content of an `<initial>`'s
            // transition, which has no key of its own, belong to the state.
            ActionSite::Entry | ActionSite::Exit | ActionSite::Initial => NodeKey::state(&state.id),
            // A history's default content runs on the history's default
            // transition, which the print diagram draws as an arrow.
            ActionSite::HistoryDefault { history } => NodeKey::history_default(history),
        }),
        // A top-level <script> sits in no element.
        NodeSubject::GlobalScript { .. } => return None,
        // A <data> belongs to the state whose <datamodel> declares it, and
        // to no element at the document's top level.
        NodeSubject::Variable { state, .. } => Place::Within(NodeKey::state(&(*state)?.id)),
    })
}

/// The overlay for this document, written by the generator whose sources have
/// the digest `generator`.
///
/// Composes the shared walk with the acceptance report's closure. There
/// is deliberately no third source of truth here — see the module header.
pub fn overlay(generator: &'static str, model: &SCXMLModel) -> AnnotationOverlay {
    let walked = walk_nodes(model);

    let mut nodes: Vec<OverlayNode> = Vec::with_capacity(walked.len());
    let mut claimed: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();

    for node in &walked {
        let place = place(&node.subject);
        for id in &node.record.requirement_ids {
            claimed.insert((*id).to_string());
        }
        nodes.push(OverlayNode {
            node_path: node.record.node_path.clone(),
            node_type: node.record.node_type,
            place,
            requirements: node
                .record
                .requirement_ids
                .iter()
                .map(|id| (*id).to_string())
                .collect(),
        });
    }

    // The closure, per requirement, from the report's own function.
    let fragments = claimed
        .into_iter()
        .map(|requirement| {
            let dependencies = fragment(model, &requirement)
                .into_iter()
                .map(|dep| OverlayDependency {
                    node_path: dep.node_path,
                    relation: relation_slug(dep.relation),
                })
                .collect();
            OverlayFragment {
                requirement,
                dependencies,
            }
        })
        .collect();

    AnnotationOverlay {
        v: OVERLAY_WIRE_VERSION,
        generator,
        nodes,
        fragments,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parser::SCXMLParser;

    const SCHEMA: &str = include_str!("../../../../schemas/sce-annotation-overlay.v2.schema.json");

    /// The generator the overlay of these tests is written by.
    const WRITER: &str = "00112233445566778899aabbccddeeff00112233445566778899aabbccddeeff";

    /// A statechart reaching every kind of node the walk yields and every
    /// place an overlay node can have: a state, a transition and an invoke on
    /// the same state, actions in a transition, in entry content and in a
    /// history's default transition, a `<data>` of a state and one of the
    /// document, and a top-level `<script>`.
    const DOC: &str = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" initial="idle" datamodel="ecmascript">
  <datamodel><data id="count" expr="0"/></datamodel>
  <script>var ready = true;</script>
  <state id="idle" sce:req="REQ-1">
    <datamodel><data id="local" expr="1"/></datamodel>
    <onentry><raise event="arm"/></onentry>
    <transition event="go" target="busy" sce:req="REQ-2"><raise event="went"/></transition>
    <invoke type="scxml" src="child.scxml" sce:req="REQ-3"/>
  </state>
  <state id="busy" initial="work">
    <history id="back"><transition target="work"><raise event="resumed"/></transition></history>
    <state id="work"><transition event="pause" target="idle"/></state>
  </state>
</scxml>"#;

    fn wire() -> serde_json::Value {
        let model = SCXMLParser::new()
            .parse_string(DOC, "overlay")
            .expect("parses");
        serde_json::to_value(overlay(WRITER, &model)).expect("serialises")
    }

    fn schema() -> serde_json::Value {
        serde_json::from_str(SCHEMA).expect("the overlay schema is JSON")
    }

    fn violations(instance: &serde_json::Value) -> Vec<String> {
        let schema = schema();
        let validator = jsonschema::JSONSchema::options()
            .with_draft(jsonschema::Draft::Draft7)
            .compile(&schema)
            .expect("the overlay schema compiles");
        let outcome = validator.validate(instance);
        match outcome {
            Ok(()) => Vec::new(),
            Err(errors) => errors.map(|e| e.to_string()).collect(),
        }
    }

    /// The position of the first node of `node_type` in `doc`.
    fn first(doc: &serde_json::Value, node_type: &str) -> usize {
        doc["nodes"]
            .as_array()
            .expect("nodes")
            .iter()
            .position(|n| n["node_type"] == node_type)
            .unwrap_or_else(|| panic!("no {node_type} node: {doc:#}"))
    }

    #[test]
    fn schema_file_declares_status() {
        assert_eq!(
            schema()["x-sce-schema-status"].as_str(),
            Some(OVERLAY_SCHEMA_STATUS),
            "schemas/sce-annotation-overlay.v2.schema.json x-sce-schema-status disagrees \
             with OVERLAY_SCHEMA_STATUS; SCE_WIRE_CONTRACTS.md requires one commit to move both",
        );
        assert_eq!(
            schema()["properties"]["v"]["const"].as_u64(),
            Some(u64::from(OVERLAY_WIRE_VERSION))
        );
    }

    #[test]
    fn every_overlay_the_product_writes_validates_against_the_wire_schema() {
        let doc = wire();
        assert_eq!(violations(&doc), Vec::<String>::new(), "{doc:#}");
        assert_eq!(doc["generator"], WRITER);

        // The sweep is only as wide as what the document reaches: every
        // kind of key a node is, and every kind of element a node sits in.
        let nodes = doc["nodes"].as_array().expect("nodes");
        let fields = |place: &str| -> std::collections::BTreeSet<String> {
            nodes
                .iter()
                .filter_map(|n| n.get(place))
                .map(|k| {
                    let mut names: Vec<&str> = k
                        .as_object()
                        .expect("a key is an object")
                        .keys()
                        .map(String::as_str)
                        .collect();
                    names.sort_unstable();
                    names.join("+")
                })
                .collect()
        };
        assert_eq!(
            fields("key"),
            std::collections::BTreeSet::from(
                [
                    "invoke_index+state_id",
                    "state_id",
                    "state_id+transition_index"
                ]
                .map(String::from)
            ),
            "{doc:#}"
        );
        assert_eq!(
            fields("within"),
            std::collections::BTreeSet::from(
                [
                    "history_id+transition_index",
                    "state_id",
                    "state_id+transition_index"
                ]
                .map(String::from)
            ),
            "{doc:#}"
        );
        assert!(
            nodes
                .iter()
                .any(|n| n.get("key").is_none() && n.get("within").is_none()),
            "a top-level script or data sits in no element: {doc:#}"
        );
    }

    #[test]
    fn the_wire_schema_rejects_what_the_producer_does_not_write() {
        let doc = wire();
        assert_eq!(violations(&doc), Vec::<String>::new(), "{doc:#}");
        let (state, invoke) = (first(&doc, "state"), first(&doc, "invoke"));
        // The first action placed in an element: a top-level `<script>`,
        // which leads the walk, sits in none.
        let action = doc["nodes"]
            .as_array()
            .expect("nodes")
            .iter()
            .position(|n| n["node_type"] == "action" && n.get("within").is_some())
            .unwrap_or_else(|| panic!("no action sits in an element: {doc:#}"));
        let history_default = doc["nodes"]
            .as_array()
            .expect("nodes")
            .iter()
            .position(|n| n["within"].get("history_id").is_some())
            .unwrap_or_else(|| panic!("no node sits in a history's default: {doc:#}"));

        let changed = |what: &str, change: &dyn Fn(&mut serde_json::Value)| {
            let mut d = doc.clone();
            change(&mut d);
            (what.to_string(), d)
        };
        let changes = [
            changed("a generator that names no generator", &|d| {
                d["generator"] = serde_json::json!("0.1.0")
            }),
            changed("the version before invokes had keys of their own", &|d| {
                d["v"] = serde_json::json!(1)
            }),
            changed("an invoke keyed as its state's transition", &|d| {
                let id = d["nodes"][invoke]["key"]["state_id"].clone();
                d["nodes"][invoke]["key"] =
                    serde_json::json!({"state_id": id, "transition_index": 0});
            }),
            changed("a state without its key", &|d| {
                d["nodes"][state]
                    .as_object_mut()
                    .expect("a node")
                    .remove("key");
            }),
            changed("a state that also sits in an element", &|d| {
                let key = d["nodes"][state]["key"].clone();
                d["nodes"][state]["within"] = key;
            }),
            changed("an action keyed as the element it sits in", &|d| {
                let within = d["nodes"][action]
                    .as_object_mut()
                    .expect("a node")
                    .remove("within")
                    .expect("an action sits in an element");
                d["nodes"][action]["key"] = within;
            }),
            changed("a key naming a state and a history at once", &|d| {
                d["nodes"][state]["key"]["history_id"] = serde_json::json!("back")
            }),
            changed("a history's default transition at another position", &|d| {
                d["nodes"][history_default]["within"]["transition_index"] = serde_json::json!(1)
            }),
            changed("a node of a type the walk does not yield", &|d| {
                d["nodes"][action]["node_type"] = serde_json::json!("history")
            }),
            changed(
                "a dependency of a relation the report does not have",
                &|d| d["fragments"][0]["dependencies"][0]["relation"] = serde_json::json!("nearby"),
            ),
        ];
        for (what, instance) in changes {
            assert!(
                !violations(&instance).is_empty(),
                "the schema accepted {what}"
            );
        }
    }
}
