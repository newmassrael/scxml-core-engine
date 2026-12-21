// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The print diagram's figure MODEL: which figures a statechart is drawn
//! as, what each one shows, and where each transition is described.
//!
//! # Why a model, before any geometry
//!
//! A statechart that goes into a printed specification is split into
//! figures by hierarchy: one figure per compound level, deeper compounds
//! drawn folded and opened in figures of their own. The two properties a
//! reviewer relies on — nothing is missing, and every transition is
//! described exactly once — are properties of that split, not of pixels.
//! So they are decided and tested HERE, on data, and every renderer (the
//! printed SVG, the GUI) draws from this model rather than re-deciding
//! it. A test on a rendered picture could not compare a figure byte for
//! byte; a test on this model can.
//!
//! The split rules come from a prototype built outside the product
//! (2026-09-28): a figure expands a compound down to `depth` levels; a
//! compound deeper than that is folded there and gets its own figure;
//! a transition is described in full only in its source's home figure,
//! and elsewhere appears as a brief arrow naming where it is described.
//!
//! # Determinism
//!
//! Figures, states and transitions are ordered by document order, with
//! the state id as the tie-break. Nothing here reads time, randomness or
//! the machine.
//!
//! # The other kinds
//!
//! A statechart is drawn as boxes and arrows; a table, a formula or a
//! byte layout is not, so a document of any other kind is typeset instead:
//! [`fields`] reads every value it states into tables ([`table`]) set on
//! [`sheet::Sheet`]s, which [`svg::render_sheet`] writes out. A kind's own
//! picture ([`kinds`]) is drawn on a [`canvas::Canvas`] from the same
//! typed model, and is an aid beside that table, never a replacement for
//! it.

use crate::annotation_overlay::NodeKey;
use crate::model::SCXMLModel;

pub mod boxes;
pub mod canvas;
pub mod checklist;
pub mod fields;
pub mod fit;
pub mod json;
pub mod kinds;
pub mod layout;
pub mod metrics;
pub mod route;
pub mod sheet;
pub mod svg;
pub mod table;
pub mod tree;
pub mod words;

/// Which figure — named by the state it opens, never by a number, because a
/// number shifts when a state is added and a specification that says
/// "figure 4" would then point at the wrong picture.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, serde::Serialize)]
#[serde(tag = "kind", content = "state", rename_all = "kebab-case")]
pub enum FigureName {
    /// The document's top level.
    Document,
    /// The inside of this compound or parallel state.
    Inside(String),
}

impl FigureName {
    /// The file name a figure is written under, without extension —
    /// `document`, or `inside-<state>`. Named by state, like the figure,
    /// so adding a state never renames another figure's file.
    ///
    /// `None` for a state id carrying a path separator or a control
    /// character: such a name would write somewhere other than the
    /// directory asked for, so it is refused rather than rewritten into a
    /// name that could collide with another state's.
    pub fn file_stem(&self) -> Option<String> {
        match self {
            FigureName::Document => Some("document".to_string()),
            FigureName::Inside(s)
                if s.chars().any(|c| matches!(c, '/' | '\\') || c.is_control()) =>
            {
                None
            }
            FigureName::Inside(s) => Some(format!("inside-{s}")),
        }
    }
}

/// The key of the state or `<history>` `id`: the one function a drawing
/// keys a box by, and every element that names a box — an arrow's ends, the
/// target of its transitions, the state inside a folded box it leaves — so
/// each names it by the same key.
pub fn element_key(model: &SCXMLModel, id: &str) -> NodeKey {
    if model.history_states.contains_key(id) {
        NodeKey::history(id)
    } else {
        NodeKey::state(id)
    }
}

/// What carries a transition: a state, or a `<history>`, whose one
/// `<transition>` is its default (§scxml-3.10.2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, serde::Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Carrier {
    State,
    History,
}

impl Carrier {
    /// The key of the `index`-th transition `source` carries: a state's
    /// transition by its position, a history's default by the history alone,
    /// since a history holds one transition and `index` is 0.
    pub fn key(self, source: &str, index: usize) -> NodeKey {
        match self {
            Carrier::State => NodeKey::transition(source, index),
            Carrier::History => NodeKey::history_default(source),
        }
    }
}

/// One transition of the document, as the model holds it: the state (or
/// `<history>`) that carries it, its position in that state's list, and one
/// target (a multi-target transition is one arrow per target).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, serde::Serialize)]
pub struct TransitionRef {
    pub carrier: Carrier,
    pub source: String,
    pub index: usize,
    /// The one target this arrow of it reaches, by [`element_key`]; `None`
    /// for a targetless transition, which stays in its state and is
    /// described in that state's body rather than as an arrow.
    pub target: Option<NodeKey>,
}

/// One transition an arrow stands for, as a drawing of the figure names it:
/// the key of the transition ([`NodeKey`], the annotation overlay's own) and
/// the target this arrow of it reaches, since a transition of several
/// targets is one arrow per target.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, serde::Serialize)]
pub struct TransitionKey {
    /// The transition's key: a state's transition, or a history's default.
    pub key: NodeKey,
    /// The target this arrow reaches: a state or a `<history>`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub target: Option<NodeKey>,
}

impl TransitionRef {
    /// The key a drawing of this transition carries: its state and its
    /// position there, or the history it is the default of — the key the
    /// annotation overlay places the same transition's nodes by, so a
    /// requirement it claims joins the arrow that draws it.
    pub fn key(&self) -> NodeKey {
        self.carrier.key(&self.source, self.index)
    }

    /// [`Self::key`] with the target this arrow of the transition reaches.
    pub fn arrow_key(&self) -> TransitionKey {
        TransitionKey {
            key: self.key(),
            target: self.target.clone(),
        }
    }
}

/// One end of an arrow in a figure.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
#[serde(tag = "kind", content = "state", rename_all = "kebab-case")]
pub enum End {
    /// A state drawn in this figure, as itself or folded.
    Shown(String),
    /// A state drawn in another figure, stood in for at the figure's edge.
    Elsewhere(String),
}

/// An arrow in a figure.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct Arrow {
    pub from: End,
    pub to: End,
    /// The transitions this arrow stands for. One, when it is described
    /// here; possibly several, when it is a brief arrow for transitions
    /// described elsewhere that join the same two ends.
    pub transitions: Vec<TransitionRef>,
    /// Where each transition is described, in the order of `transitions`.
    /// Equal to this figure's name exactly when the arrow describes it.
    pub described_in: Vec<FigureName>,
    /// The real source, when the arrow leaves a folded box that contains
    /// it — "from unlocked" — so an arrow drawn from `released` does not
    /// read as leaving `released` itself.
    pub from_inside: Option<NodeKey>,
}

/// One figure of the split.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct Figure {
    pub name: FigureName,
    /// States drawn as themselves here, in document order.
    pub states: Vec<String>,
    /// Compound states drawn folded here, each opened in its own figure.
    pub folded: Vec<String>,
    /// States of other figures an arrow here reaches, in order of first
    /// use — drawn in one column at the figure's edge.
    pub elsewhere: Vec<String>,
    pub arrows: Vec<Arrow>,
    /// Targetless transitions of the states drawn here, described in their
    /// state's body.
    pub in_place: Vec<TransitionRef>,
}

/// The whole split.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct Diagram {
    pub figures: Vec<Figure>,
}

impl Diagram {
    /// The figure where `state` is drawn as itself — what a box standing for
    /// it elsewhere names, so the reader knows which figure to turn to.
    pub fn home_of(&self, state: &str) -> Option<&FigureName> {
        self.figures
            .iter()
            .find(|f| f.states.iter().any(|s| s == state))
            .map(|f| &f.name)
    }
}

/// Split `model` into figures. Every figure is one CONTAINER — the document,
/// or a compound / parallel state — and what lies `depth` levels inside it;
/// a compound deeper than that is folded there and is the container of a
/// figure of its own (`depth >= 1`).
///
/// The document is a container like any state. So at depth 1 every figure
/// is flat — a container and its direct children, compound children folded
/// — and a layout never meets a box nested inside another box it must also
/// draw. The prototype expanded top-level compounds in the document's
/// figure, which needed Graphviz clusters to lay out.
pub fn split(model: &SCXMLModel, depth: usize) -> Diagram {
    let depth = depth.max(1);
    let tree = Tree::of(model);

    // Plan: which states each figure expands and folds, in document order.
    let mut plans: Vec<(FigureName, Vec<String>, Vec<String>)> = Vec::new();
    let mut queue: Vec<FigureName> = vec![FigureName::Document];
    while !queue.is_empty() {
        let name = queue.remove(0);
        let (mut expanded, mut folded) = (Vec::new(), Vec::new());
        let inside = match &name {
            FigureName::Document => tree.roots.clone(),
            FigureName::Inside(container) => {
                // The container is drawn as itself here: its frame, its body,
                // its own transitions.
                expanded.push(container.clone());
                tree.children.get(container).cloned().unwrap_or_default()
            }
        };
        for child in &inside {
            tree.plan(child, 0, depth, &mut expanded, &mut folded);
        }
        for f in &folded {
            queue.push(FigureName::Inside(f.clone()));
        }
        plans.push((name, expanded, folded));
    }

    // Home: the figure where a state is drawn as itself. A folded state is
    // drawn as itself in the figure that opens it, which the plan made the
    // first figure to expand it.
    let mut home: std::collections::BTreeMap<String, FigureName> = Default::default();
    for (name, expanded, _) in &plans {
        for sid in expanded {
            home.entry(sid.clone()).or_insert_with(|| name.clone());
        }
    }

    let figures = plans
        .iter()
        .map(|(name, expanded, folded)| tree.figure(model, name, expanded, folded, &home))
        .collect();
    Diagram { figures }
}

/// The state hierarchy in document order.
struct Tree {
    roots: Vec<String>,
    children: std::collections::BTreeMap<String, Vec<String>>,
    parent: std::collections::BTreeMap<String, String>,
}

impl Tree {
    fn of(model: &SCXMLModel) -> Self {
        let mut ordered: Vec<_> = model.states.values().collect();
        ordered.sort_by(|a, b| (a.document_order, &a.id).cmp(&(b.document_order, &b.id)));
        let mut tree = Tree {
            roots: Vec::new(),
            children: Default::default(),
            parent: Default::default(),
        };
        for s in &ordered {
            tree.children.entry(s.id.clone()).or_default();
            match &s.parent {
                Some(p) => {
                    tree.children
                        .entry(p.clone())
                        .or_default()
                        .push(s.id.clone());
                    tree.parent.insert(s.id.clone(), p.clone());
                }
                None => tree.roots.push(s.id.clone()),
            }
        }
        // §scxml-3.10: a `<history>` sits inside its parent state; it is a
        // transition target, so it is drawn where its parent is opened.
        let mut histories: Vec<_> = model.history_states.iter().collect();
        histories.sort_by(|a, b| a.0.cmp(b.0));
        for (id, h) in histories {
            tree.children
                .entry(h.parent.clone())
                .or_default()
                .push(id.clone());
            tree.children.entry(id.clone()).or_default();
            tree.parent.insert(id.clone(), h.parent.clone());
        }
        tree
    }

    fn has_children(&self, sid: &str) -> bool {
        self.children.get(sid).is_some_and(|c| !c.is_empty())
    }

    /// Place `sid`, which lies `level` levels inside its figure's container
    /// (0 = a direct child): folded when it is a compound at the figure's
    /// depth, otherwise drawn as itself with what lies inside it placed in
    /// turn.
    fn plan(
        &self,
        sid: &str,
        level: usize,
        depth: usize,
        expanded: &mut Vec<String>,
        folded: &mut Vec<String>,
    ) {
        if self.has_children(sid) && level + 1 >= depth {
            folded.push(sid.to_string());
            return;
        }
        expanded.push(sid.to_string());
        for child in self.children.get(sid).into_iter().flatten() {
            self.plan(child, level + 1, depth, expanded, folded);
        }
    }

    /// The nearest of `sid` and its ancestors that `shown` contains.
    fn visible(&self, sid: &str, shown: &std::collections::BTreeSet<&str>) -> Option<String> {
        let mut at = Some(sid.to_string());
        while let Some(s) = at {
            if shown.contains(s.as_str()) {
                return Some(s);
            }
            at = self.parent.get(&s).cloned();
        }
        None
    }

    fn figure(
        &self,
        model: &SCXMLModel,
        name: &FigureName,
        expanded: &[String],
        folded: &[String],
        home: &std::collections::BTreeMap<String, FigureName>,
    ) -> Figure {
        let shown: std::collections::BTreeSet<&str> =
            expanded.iter().chain(folded).map(String::as_str).collect();
        let folded_set: std::collections::BTreeSet<&str> =
            folded.iter().map(String::as_str).collect();
        let mut fig = Figure {
            name: name.clone(),
            states: expanded.to_vec(),
            folded: folded.to_vec(),
            elsewhere: Vec::new(),
            arrows: Vec::new(),
            in_place: Vec::new(),
        };
        for (carrier, source, index, targets) in transitions(model) {
            let owner = &home[source];
            if targets.is_empty() {
                if owner == name {
                    fig.in_place.push(TransitionRef {
                        carrier,
                        source: source.to_string(),
                        index,
                        target: None,
                    });
                }
                continue;
            }
            for target in targets {
                let (src_v, tgt_v) = (self.visible(source, &shown), self.visible(target, &shown));
                if src_v.is_none() && tgt_v.is_none() {
                    continue;
                }
                // Wholly inside one folded box: drawn in that box's figure.
                if src_v.is_some()
                    && src_v == tgt_v
                    && folded_set.contains(src_v.as_deref().unwrap_or(""))
                {
                    continue;
                }
                let end = |v: Option<String>, sid: &str, fig: &mut Figure| match v {
                    Some(v) => End::Shown(v),
                    None => {
                        if !fig.elsewhere.iter().any(|e| e == sid) {
                            fig.elsewhere.push(sid.to_string());
                        }
                        End::Elsewhere(sid.to_string())
                    }
                };
                let from_inside = src_v
                    .as_ref()
                    .filter(|v| v.as_str() != source)
                    .map(|_| element_key(model, source));
                let from = end(src_v, source, &mut fig);
                let to = end(tgt_v, target, &mut fig);
                let r = TransitionRef {
                    carrier,
                    source: source.to_string(),
                    index,
                    target: Some(element_key(model, target)),
                };
                // A brief arrow joins others described elsewhere between
                // the same two ends; a described arrow is always its own.
                if owner != name {
                    if let Some(a) = fig.arrows.iter_mut().find(|a| {
                        a.from == from && a.to == to && a.described_in.iter().all(|d| d != name)
                    }) {
                        a.transitions.push(r);
                        a.described_in.push(owner.clone());
                        continue;
                    }
                }
                fig.arrows.push(Arrow {
                    from,
                    to,
                    transitions: vec![r],
                    described_in: vec![owner.clone()],
                    from_inside,
                });
            }
        }
        fig
    }
}

/// Every transition of the document, as (carrier, source, index, targets):
/// each state's transitions in document order, then each `<history>`'s
/// default transition (§scxml-3.10.2), by history id — the order the page
/// writes them in. A history's default is a transition like any other: it
/// has a source and targets, so it is drawn and described once too; it is
/// the history's one transition, at index 0.
pub fn transitions(model: &SCXMLModel) -> Vec<(Carrier, &str, usize, &[String])> {
    let mut states: Vec<_> = model.states.values().collect();
    states.sort_by(|a, b| (a.document_order, &a.id).cmp(&(b.document_order, &b.id)));
    let mut out: Vec<(Carrier, &str, usize, &[String])> = Vec::new();
    for s in states {
        for (index, t) in s.transitions.iter().enumerate() {
            out.push((Carrier::State, s.id.as_str(), index, t.targets.as_slice()));
        }
    }
    for (id, h) in &model.history_states {
        if !h.default_targets.is_empty() {
            out.push((
                Carrier::History,
                id.as_str(),
                0,
                h.default_targets.as_slice(),
            ));
        }
    }
    out
}

impl TransitionRef {
    /// This transition as the statechart page writes it, in `lexicon` —
    /// a state's transition through [`crate::forge::pseudo::transition_lines`],
    /// a history's default through [`crate::forge::pseudo::history_lines`].
    pub fn page_lines(
        &self,
        model: &SCXMLModel,
        lexicon: &crate::forge::page::Lexicon,
    ) -> Result<Vec<String>, boxes::BoxError> {
        use crate::forge::pseudo::{history_lines, transition_lines};
        let missing = || boxes::BoxError::NotInModel(self.source.clone());
        match self.carrier {
            Carrier::State => {
                let t = model
                    .states
                    .get(&self.source)
                    .and_then(|s| s.transitions.get(self.index))
                    .ok_or_else(missing)?;
                transition_lines(t, lexicon).map_err(boxes::BoxError::Unsupported)
            }
            Carrier::History => match model.history_states.get(&self.source) {
                Some(h) if self.index == 0 => {
                    history_lines(&self.source, h, lexicon).map_err(boxes::BoxError::Unsupported)
                }
                _ => Err(missing()),
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parser::SCXMLParser;

    fn parse(body: &str) -> SCXMLModel {
        SCXMLParser::new()
            .parse_string(body, "diagram")
            .expect("parses")
    }

    const LOCK: &str = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="released">
  <state id="released" initial="unlocked">
    <history id="back"><transition target="unlocked"/></history>
    <state id="unlocked">
      <transition event="lock.request" target="locked"/>
      <transition event="tick"/>
    </state>
    <state id="relocking" initial="waiting">
      <state id="waiting"><transition event="timer" target="armed"/></state>
      <state id="armed"><transition event="expire" target="locked"/></state>
    </state>
    <transition event="speed.high" target="relocking"/>
  </state>
  <state id="locked">
    <transition event="unlock.request" target="unlocked"/>
  </state>
</scxml>"#;

    /// Every transition — targetless included — is described in full in
    /// exactly one figure, and every state is drawn as itself in exactly
    /// one. Swept at every depth the document has, because the split
    /// changes with depth and a rule that holds at one depth can fail at
    /// another.
    #[test]
    fn nothing_is_missing_and_every_transition_is_described_once() {
        let m = parse(LOCK);
        let mut expected: Vec<TransitionRef> = Vec::new();
        for s in m.states.values() {
            for (index, t) in s.transitions.iter().enumerate() {
                if t.targets.is_empty() {
                    expected.push(TransitionRef {
                        carrier: Carrier::State,
                        source: s.id.clone(),
                        index,
                        target: None,
                    });
                }
                for target in &t.targets {
                    expected.push(TransitionRef {
                        carrier: Carrier::State,
                        source: s.id.clone(),
                        index,
                        target: Some(element_key(&m, target)),
                    });
                }
            }
        }
        // §scxml-3.10.2: a history's default transition is a transition
        // too, held apart from the states — derived here from the model's
        // own map, not through `transitions`, so a walk that dropped it
        // would red this test.
        for (id, h) in &m.history_states {
            for target in &h.default_targets {
                expected.push(TransitionRef {
                    carrier: Carrier::History,
                    source: id.clone(),
                    index: 0,
                    target: Some(element_key(&m, target)),
                });
            }
        }
        expected.sort();
        assert!(expected.len() >= 7, "the fixture must exercise the rule");
        assert!(
            expected.iter().any(|t| t.source == "back"),
            "the fixture must carry a history default"
        );

        for depth in 1..=3 {
            let d = split(&m, depth);
            let mut described: Vec<TransitionRef> = Vec::new();
            let mut drawn: std::collections::BTreeMap<&str, usize> = Default::default();
            for fig in &d.figures {
                described.extend(fig.in_place.iter().cloned());
                for a in &fig.arrows {
                    for (t, at) in a.transitions.iter().zip(&a.described_in) {
                        if at == &fig.name {
                            described.push(t.clone());
                        }
                    }
                }
                for s in &fig.states {
                    *drawn.entry(s.as_str()).or_default() += 1;
                }
            }
            described.sort();
            assert_eq!(described, expected, "depth {depth}: {d:#?}");
            for s in m.states.keys().chain(m.history_states.keys()) {
                assert!(
                    drawn.contains_key(s.as_str()),
                    "depth {depth}: {s} is in no figure"
                );
            }
        }
    }

    /// Depth 1 gives flat figures: the document holds `locked` and `released`
    /// folded; `released`'s figure holds `unlocked` and `relocking` folded.
    /// There, the arrow that leaves the `relocking` box for `locked` comes
    /// from `armed` inside it, and says so; it is described in
    /// `relocking`'s own figure.
    #[test]
    fn an_arrow_leaving_a_folded_box_names_its_real_source() {
        let d = split(&parse(LOCK), 1);
        let names: Vec<&FigureName> = d.figures.iter().map(|f| &f.name).collect();
        assert_eq!(
            names,
            [
                &FigureName::Document,
                &FigureName::Inside("released".into()),
                &FigureName::Inside("relocking".into()),
            ]
        );
        assert_eq!(d.figures[0].states, ["locked"]);
        assert_eq!(d.figures[0].folded, ["released"]);

        let released = &d.figures[1];
        assert_eq!(released.states, ["released", "unlocked", "back"]);
        assert_eq!(released.folded, ["relocking"]);
        let leaving: Vec<&Arrow> = released
            .arrows
            .iter()
            .filter(|a| a.from == End::Shown("relocking".into()))
            .collect();
        assert_eq!(leaving.len(), 1, "{released:#?}");
        assert_eq!(leaving[0].from_inside, Some(NodeKey::state("armed")));
        assert_eq!(leaving[0].to, End::Elsewhere("locked".into()));
        assert_eq!(
            leaving[0].described_in,
            [FigureName::Inside("relocking".into())],
            "brief here, described where `armed` is drawn as itself"
        );

        // In `relocking`'s own figure both neighbours are elsewhere: the
        // `released` that enters it (`speed.high`) and the `locked` that
        // `armed` leaves for — gathered in order of first use.
        let inside = &d.figures[2];
        assert_eq!(inside.name, FigureName::Inside("relocking".into()));
        assert_eq!(inside.elsewhere, ["released", "locked"]);
    }

    /// The words a figure puts in a state's box are the page's words: the
    /// lines `action_lines` returns for an `<onentry>` appear, as written,
    /// on the statechart page a reviewer reads — in both lexicons.
    #[test]
    fn a_box_says_what_the_page_says() {
        use crate::forge::model::ForgeDocument;
        use crate::forge::page::{EN, KO};
        let m = parse(
            r##"<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0"
                       initial="idle" datamodel="ecmascript">
  <state id="idle">
    <onentry>
      <send event="indicator.update" target="#_parent"/>
      <assign location="count" expr="count + 1"/>
    </onentry>
  </state>
</scxml>"##,
        );
        let block = &m.states["idle"].on_entry_blocks[0];
        for lexicon in [&EN, &KO] {
            let nodes = crate::forge::pseudo::render_nodes(
                &ForgeDocument::Statechart(Box::new(m.clone())),
                &crate::forge::pseudo::Deployment::default(),
            )
            .expect("the page renders");
            let page = crate::forge::page::write_page(&nodes, &crate::forge::page::Indent, lexicon)
                .expect("indent refuses nothing");
            let page_lines: Vec<&str> = page.lines().map(str::trim).collect();
            let lines = crate::forge::pseudo::action_lines(block, lexicon).expect("renders");
            assert!(lines.len() >= 2, "{lines:?}");
            for line in &lines {
                assert!(
                    page_lines.contains(&line.trim()),
                    "{line:?} is not on the page:\n{page}"
                );
            }
        }
    }

    /// Same input, same split — compared as serialized data, the form a
    /// renderer consumes.
    #[test]
    fn the_split_is_deterministic() {
        let m = parse(LOCK);
        let a = serde_json::to_string(&split(&m, 1)).expect("serializes");
        let b = serde_json::to_string(&split(&parse(LOCK), 1)).expect("serializes");
        assert_eq!(a, b);
    }
}
