// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The print figures as one JSON document, for a host that draws them itself
//! (`sce-codegen diagram --format json`, `schemas/sce-diagram.v1.schema.json`).
//!
//! # Why a second output of the same figures
//!
//! The SVG is a picture for paper. A host that draws the figures in its own
//! theme, or lights up on them the states and transitions a run went
//! through, needs what the picture is made of instead: every figure of the
//! split, and in each its boxes, arrow paths, label places, folded
//! compounds, the boxes standing for states drawn in other figures, and the
//! table of transitions — each element named by the part of the document it
//! draws.
//!
//! Nothing is decided here. Every number and word is copied from the
//! [`Printed`] figures [`super::svg::render`] draws, at the precision it
//! writes them (`svg::coordinate`), so the two outputs of one run
//! cannot disagree about a figure, and a host's drawing is the printed one in
//! another theme. The page split, the fit and the routing are the print
//! pipeline's, once.
//!
//! # Keys
//!
//! Every element is keyed by the document's identifiers through
//! [`NodeKey`], the annotation overlay's own key: a box by the id of the
//! state it stands for; an arrow by each transition it stands for, the id of
//! the state (or `<history>`) that carries it and its position there in
//! document order, with the target this arrow reaches; a table row by the
//! transition it describes. The SVG writes the same keys on the same
//! elements, from the functions below. A host joins a requirement to what
//! draws it by matching an overlay node of `node_type` `state` or
//! `transition` on `state_id` and `transition_index`.
//!
//! # Coordinates
//!
//! Points, in the frames [`Printed`] keeps: a figure's size, its title, its
//! table and its rows from the figure's top-left corner; its boxes, arrows,
//! labels and initial marker in the drawing's own coordinates, which
//! `drawing_at` moves onto the figure (the translation the SVG writes on
//! its drawing group).

use serde::Serialize;

use super::boxes::{BoxKind, Line, Outline, Style};
use super::fit::{Printed, Row};
use super::metrics::Face;
use super::route::Point;
use super::svg::coordinate;
use super::{Arrow, Diagram, End, Figure, FigureName, TransitionKey};
use crate::annotation_overlay::NodeKey;

/// The stability status of `schemas/sce-diagram.v1.schema.json`, held to the
/// schema file's own header by `schema_file_declares_status`.
/// `SCE_WIRE_CONTRACTS.md` requires one commit to move both.
pub const DIAGRAM_SCHEMA_STATUS: &str = "pre-release";

/// The version of the document's shape, which its `v` states.
pub const DIAGRAM_VERSION: u32 = 1;

/// The file a run of `diagram --format json` writes into its directory.
pub const FILE_NAME: &str = "diagram.json";

/// The paper a run drew its figures for: the page each figure fits, the
/// smallest type on it, and the paper kept around each figure, which the SVG
/// writes around its picture and a host keeps around its own.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Paper {
    pub page: String,
    pub min_pt: f64,
    pub margin_pt: f64,
}

/// The whole document: every figure of one run, in the order the SVG set
/// writes them.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct DiagramDocument {
    /// Always [`DIAGRAM_VERSION`].
    pub v: u32,
    /// The digest of the sources of the generator that drew it.
    pub generator: &'static str,
    pub paper: Paper,
    pub figures: Vec<FigureJson>,
}

/// What a box is in its figure.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BoxRole {
    /// The container the figure opens, drawn as the frame round the others.
    Frame,
    /// A state drawn as itself, a `<history>` among them.
    State,
    /// A compound drawn folded, opened in a figure of its own.
    Folded,
    /// A state drawn in another figure, stood in for at this figure's edge.
    Elsewhere,
}

impl BoxRole {
    /// The role of a box of the ranks or the edge column; the frame is named
    /// by where it is drawn, not by its kind.
    pub fn of(kind: &BoxKind) -> Self {
        match kind {
            BoxKind::State(_) => BoxRole::State,
            BoxKind::Folded(_) => BoxRole::Folded,
            BoxKind::Elsewhere(_) => BoxRole::Elsewhere,
        }
    }

    /// The one spelling of the role, in the JSON and on the SVG's group.
    pub fn as_str(self) -> &'static str {
        match self {
            BoxRole::Frame => "frame",
            BoxRole::State => "state",
            BoxRole::Folded => "folded",
            BoxRole::Elsewhere => "elsewhere",
        }
    }
}

impl Serialize for BoxRole {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.as_str())
    }
}

/// The key of a box: the state it stands for.
pub fn box_key(kind: &BoxKind) -> NodeKey {
    NodeKey::state(kind.state())
}

/// The keys of an arrow: each transition it stands for, with the target it
/// reaches, in the arrow's own order.
pub fn arrow_keys(arrow: &Arrow) -> Vec<TransitionKey> {
    arrow
        .transitions
        .iter()
        .map(super::TransitionRef::arrow_key)
        .collect()
}

/// The key of a table row: the transition it describes.
pub fn row_key(row: &Row) -> NodeKey {
    NodeKey::transition(&row.source, row.index)
}

/// Type sizes and spacing of a figure, in points.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct StyleJson {
    pub title_pt: f64,
    pub body_pt: f64,
    pub leading: f64,
    pub padding: f64,
}

/// One figure: one page of the set, one SVG file.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct FigureJson {
    /// Which figure, named by the state it opens.
    pub name: FigureName,
    pub title: String,
    pub width: f64,
    pub height: f64,
    pub style: StyleJson,
    /// Where the drawing's origin lies in the figure.
    pub drawing_at: Point,
    /// The frame first, when the figure opens a state, then the ranked
    /// boxes and the edge column, in the SVG's drawing order.
    pub boxes: Vec<BoxJson>,
    /// In the figure's arrow order.
    pub arrows: Vec<ArrowJson>,
    /// The dot and the short arrow to the container's default entry.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub initial: Option<MarkerJson>,
    /// Where the table of transitions starts, and its three columns:
    /// number, source, the transition's lines.
    pub table_top: f64,
    pub columns: [f64; 3],
    pub rows: Vec<RowJson>,
}

/// One box.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct BoxJson {
    pub role: BoxRole,
    /// The state the box stands for, as `state_id`.
    #[serde(flatten)]
    pub key: NodeKey,
    pub outline: Outline,
    /// The outline's rectangle; for the frame, the whole container.
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    /// The frame's header — the container's own box at the top of the
    /// frame, a rule under it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub header_height: Option<f64>,
    /// The box's lines, set from its top-left corner a padding in, one
    /// under another at `size_pt` times the figure's leading.
    pub lines: Vec<LineJson>,
    /// The targetless transitions described in the box's lines.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub in_place: Vec<NodeKey>,
    /// A folded box: the figure that opens it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub opens: Option<FigureName>,
    /// A box of the edge column: the figure where its state is drawn.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub home: Option<FigureName>,
}

/// One line of a box.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct LineJson {
    pub text: String,
    pub face: Face,
    pub size_pt: f64,
}

/// One arrow.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ArrowJson {
    pub transitions: Vec<ArrowTransition>,
    pub from: End,
    pub to: End,
    /// The state inside a folded box the arrow really leaves.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub from_inside: Option<String>,
    /// Whether the arrow is brief: its transitions are described in another
    /// figure, which its label names.
    pub brief: bool,
    /// From the source box's border to the target's; the head is on the
    /// last point.
    pub path: Vec<Point>,
    /// The label's lines, in the body face, and its block's top-left
    /// corner and size.
    pub label: Vec<String>,
    pub label_at: Point,
    pub label_size: Point,
}

/// One transition an arrow stands for.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ArrowTransition {
    /// `state_id`, `transition_index` and `target`, written inline.
    #[serde(flatten)]
    pub key: TransitionKey,
    /// The figure whose table describes it.
    pub described_in: FigureName,
    /// Its row's number, when this figure describes it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub row: Option<usize>,
}

/// The initial marker.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct MarkerJson {
    pub dot: Point,
    pub radius: f64,
    pub path: Vec<Point>,
}

/// One row of the table under a figure.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct RowJson {
    /// The number its arrows carry.
    pub number: usize,
    /// The transition it describes, as `state_id` and `transition_index`.
    #[serde(flatten)]
    pub key: NodeKey,
    /// The transition as the statechart page writes it.
    pub lines: Vec<String>,
    /// Where the row starts, below `table_top`.
    pub top: f64,
}

/// The document of the figures `printed`, drawn for `paper`.
pub fn document(printed: &[Printed], paper: Paper) -> DiagramDocument {
    let split = Diagram {
        figures: printed.iter().map(|p| p.figure.clone()).collect(),
    };
    DiagramDocument {
        v: DIAGRAM_VERSION,
        generator: crate::GENERATOR_SOURCE_DIGEST,
        paper,
        figures: printed.iter().map(|p| figure(p, &split)).collect(),
    }
}

fn point((x, y): Point) -> Point {
    (coordinate(x), coordinate(y))
}

fn lines(lines: &[Line]) -> Vec<LineJson> {
    lines
        .iter()
        .map(|l| LineJson {
            text: l.text.clone(),
            face: l.face,
            size_pt: coordinate(l.size_pt),
        })
        .collect()
}

/// The targetless transitions of `state` that `figure` describes in its box.
fn in_place(figure: &Figure, state: &str) -> Vec<NodeKey> {
    figure
        .in_place
        .iter()
        .filter(|t| t.source == state)
        .map(super::TransitionRef::key)
        .collect()
}

fn style(s: &Style) -> StyleJson {
    StyleJson {
        title_pt: coordinate(s.title_pt),
        body_pt: coordinate(s.body_pt),
        leading: coordinate(s.leading),
        padding: coordinate(s.padding),
    }
}

fn figure(p: &Printed, split: &Diagram) -> FigureJson {
    let laid = &p.laid;
    let mut boxes = Vec::new();
    if let Some(frame) = &laid.frame {
        let kind = &frame.sized.kind;
        // The SVG draws the frame's outline round the whole container, from
        // the drawing's origin, and the container's own box as its header.
        boxes.push(BoxJson {
            role: BoxRole::Frame,
            key: box_key(kind),
            outline: frame.sized.outline,
            x: coordinate(frame.x),
            y: coordinate(frame.y),
            width: coordinate(laid.body_width),
            height: coordinate(laid.body_height),
            header_height: Some(coordinate(frame.sized.height)),
            lines: lines(&frame.sized.lines),
            in_place: in_place(&p.figure, kind.state()),
            opens: None,
            home: None,
        });
    }
    for placed in laid.inner.iter().chain(&laid.edge) {
        let kind = &placed.sized.kind;
        let role = BoxRole::of(kind);
        boxes.push(BoxJson {
            role,
            key: box_key(kind),
            outline: placed.sized.outline,
            x: coordinate(placed.x),
            y: coordinate(placed.y),
            width: coordinate(placed.sized.width),
            height: coordinate(placed.sized.height),
            header_height: None,
            lines: lines(&placed.sized.lines),
            in_place: match role {
                BoxRole::State => in_place(&p.figure, kind.state()),
                _ => Vec::new(),
            },
            opens: match kind {
                BoxKind::Folded(s) => Some(FigureName::Inside(s.clone())),
                _ => None,
            },
            home: match kind {
                BoxKind::Elsewhere(s) => split.home_of(s).cloned(),
                _ => None,
            },
        });
    }
    // `figure.arrows` and `arrows` are one list in one order: the routed
    // arrow of each arrow the split made.
    let arrows = p
        .figure
        .arrows
        .iter()
        .zip(&p.arrows)
        .map(|(arrow, routed)| ArrowJson {
            transitions: arrow
                .transitions
                .iter()
                .zip(&arrow.described_in)
                .map(|(t, at)| ArrowTransition {
                    key: t.arrow_key(),
                    described_in: at.clone(),
                    row: if at == &p.figure.name {
                        p.table.iter().find(|r| r.describes(t)).map(|r| r.number)
                    } else {
                        None
                    },
                })
                .collect(),
            from: arrow.from.clone(),
            to: arrow.to.clone(),
            from_inside: arrow.from_inside.clone(),
            brief: routed.brief,
            path: routed.path.iter().copied().map(point).collect(),
            label: routed.label.clone(),
            label_at: point(routed.label_at),
            label_size: point(routed.label_size),
        })
        .collect();
    FigureJson {
        name: p.figure.name.clone(),
        title: p.title.clone(),
        width: coordinate(p.width),
        height: coordinate(p.height),
        style: style(&p.style),
        drawing_at: point(p.drawing_at),
        boxes,
        arrows,
        initial: p.marker.as_ref().map(|m| MarkerJson {
            dot: point(m.dot),
            radius: coordinate(m.radius),
            path: m.path.iter().copied().map(point).collect(),
        }),
        table_top: coordinate(p.table_top),
        columns: p.columns.map(coordinate),
        rows: p
            .table
            .iter()
            .map(|r| RowJson {
                number: r.number,
                key: row_key(r),
                lines: r.lines.clone(),
                top: coordinate(r.top),
            })
            .collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::diagram::fit::{print, Page, PAGES};
    use crate::forge::page::EN;
    use crate::model::SCXMLModel;
    use crate::parser::SCXMLParser;
    use std::collections::BTreeSet;

    const SCHEMA: &str = include_str!("../../../schemas/sce-diagram.v1.schema.json");

    /// A machine whose figures reach every role a box has, a brief arrow, a
    /// box describing a targetless transition, a `<history>` and its
    /// default, and the initial marker.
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

    const PAGE: &str = "a3-landscape";

    fn parse(body: &str) -> SCXMLModel {
        SCXMLParser::new()
            .parse_string(body, "diagram-json")
            .expect("parses")
    }

    /// The main test component of the test profile's fixtures: a statechart
    /// read through the statechart's pipeline.
    fn job_tester() -> SCXMLModel {
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/fixtures/test_profile/job_tester.scxml"
        );
        SCXMLParser::new().parse_file(path).expect("parses")
    }

    fn drawn(model: &SCXMLModel) -> DiagramDocument {
        let page = Page::named(PAGE, 7.0).expect("a page of the list");
        let printed = print(model, &EN, page).expect("fits");
        document(
            &printed,
            Paper {
                page: PAGE.to_string(),
                min_pt: 7.0,
                margin_pt: 0.0,
            },
        )
    }

    fn wire(model: &SCXMLModel) -> serde_json::Value {
        serde_json::to_value(drawn(model)).expect("serialises")
    }

    fn schema() -> serde_json::Value {
        serde_json::from_str(SCHEMA).expect("the diagram schema is JSON")
    }

    fn violations(instance: &serde_json::Value) -> Vec<String> {
        let schema = schema();
        let validator = jsonschema::JSONSchema::options()
            .with_draft(jsonschema::Draft::Draft7)
            .compile(&schema)
            .expect("the diagram schema compiles");
        let outcome = validator.validate(instance);
        match outcome {
            Ok(()) => Vec::new(),
            Err(errors) => errors.map(|e| e.to_string()).collect(),
        }
    }

    fn boxes(doc: &serde_json::Value) -> impl Iterator<Item = &serde_json::Value> {
        doc["figures"]
            .as_array()
            .expect("figures")
            .iter()
            .flat_map(|f| f["boxes"].as_array().expect("boxes"))
    }

    #[test]
    fn schema_file_declares_status() {
        assert_eq!(
            schema()["x-sce-schema-status"].as_str(),
            Some(DIAGRAM_SCHEMA_STATUS),
            "schemas/sce-diagram.v1.schema.json x-sce-schema-status disagrees with \
             DIAGRAM_SCHEMA_STATUS; SCE_WIRE_CONTRACTS.md requires one commit to move both",
        );
    }

    /// The version, the pages and the roles the schema names are the
    /// producer's own.
    #[test]
    fn the_schema_names_what_the_producer_writes() {
        let schema = schema();
        assert_eq!(
            schema["properties"]["v"]["const"].as_u64(),
            Some(u64::from(DIAGRAM_VERSION))
        );
        let pages: Vec<&str> = schema["properties"]["paper"]["properties"]["page"]["enum"]
            .as_array()
            .expect("an enum of pages")
            .iter()
            .map(|p| p.as_str().expect("a page name"))
            .collect();
        let listed: Vec<&str> = PAGES.iter().map(|(name, _, _)| *name).collect();
        assert_eq!(pages, listed);
        let roles: Vec<&str> = schema["definitions"]["box"]["properties"]["role"]["enum"]
            .as_array()
            .expect("an enum of roles")
            .iter()
            .map(|r| r.as_str().expect("a role"))
            .collect();
        let own: Vec<&str> = [
            BoxRole::Frame,
            BoxRole::State,
            BoxRole::Folded,
            BoxRole::Elsewhere,
        ]
        .map(BoxRole::as_str)
        .to_vec();
        assert_eq!(roles, own);
    }

    #[test]
    fn every_document_the_product_writes_validates_against_the_wire_schema() {
        for (name, model) in [("lock", parse(LOCK)), ("job_tester", job_tester())] {
            let doc = wire(&model);
            assert_eq!(violations(&doc), Vec::<String>::new(), "{name}: {doc:#}");
            assert_eq!(doc["generator"], crate::GENERATOR_SOURCE_DIGEST);
        }

        // The sweep is only as wide as what the documents reach.
        let doc = wire(&parse(LOCK));
        let roles: BTreeSet<&str> = boxes(&doc)
            .map(|b| b["role"].as_str().expect("a role"))
            .collect();
        assert_eq!(
            roles,
            BTreeSet::from(["elsewhere", "folded", "frame", "state"])
        );
        assert!(boxes(&doc).any(|b| b.get("in_place").is_some()), "{doc:#}");
        assert!(boxes(&doc).any(|b| b.get("home").is_some()), "{doc:#}");
        let arrows: Vec<&serde_json::Value> = doc["figures"]
            .as_array()
            .expect("figures")
            .iter()
            .flat_map(|f| f["arrows"].as_array().expect("arrows"))
            .collect();
        assert!(arrows.iter().any(|a| a["brief"] == true), "{doc:#}");
        assert!(arrows.iter().any(|a| a.get("from_inside").is_some()));
        assert!(
            arrows
                .iter()
                .flat_map(|a| a["transitions"].as_array().expect("transitions"))
                .any(|t| t["state_id"] == "back"),
            "a history's default is an arrow too"
        );
        assert!(doc["figures"][0].get("initial").is_some());
    }

    #[test]
    fn the_wire_schema_rejects_what_the_producer_does_not_write() {
        let doc = wire(&parse(LOCK));
        assert_eq!(violations(&doc), Vec::<String>::new(), "{doc:#}");

        // Where each kind of element sits in the document: (figure, box) of
        // the first frame, folded box and state box, and (figure, arrow) of
        // the first arrow, (figure, row) of the first row.
        let figures = doc["figures"].as_array().expect("figures");
        let find_box = |role: &str| {
            figures
                .iter()
                .enumerate()
                .find_map(|(f, figure)| {
                    figure["boxes"]
                        .as_array()
                        .expect("boxes")
                        .iter()
                        .position(|b| b["role"] == role)
                        .map(|b| (f, b))
                })
                .unwrap_or_else(|| panic!("no {role} box: {doc:#}"))
        };
        let (ff, fb) = find_box("frame");
        let (of, ob) = find_box("folded");
        let (sf, sb) = find_box("state");
        let first = |list: &str| {
            figures
                .iter()
                .position(|f| f[list].as_array().is_some_and(|l| !l.is_empty()))
                .unwrap_or_else(|| panic!("no figure has {list}: {doc:#}"))
        };
        let (af, aa) = (first("arrows"), 0);
        let (rf, rr) = (first("rows"), 0);

        let changed = |what: &str, change: &dyn Fn(&mut serde_json::Value)| {
            let mut d = doc.clone();
            change(&mut d);
            (what.to_string(), d)
        };
        let changes = [
            changed("a generator that names no generator", &|d| {
                d["generator"] = serde_json::json!("0.1.0")
            }),
            changed("another version", &|d| d["v"] = serde_json::json!(2)),
            changed("a page the diagram does not have", &|d| {
                d["paper"]["page"] = serde_json::json!("a5")
            }),
            changed("a document of no figure", &|d| {
                d["figures"] = serde_json::json!([])
            }),
            changed("a box without its state", &|d| {
                d["figures"][sf]["boxes"][sb]
                    .as_object_mut()
                    .expect("a box")
                    .remove("state_id");
            }),
            changed("a box of a role the diagram does not have", &|d| {
                d["figures"][sf]["boxes"][sb]["role"] = serde_json::json!("junction")
            }),
            changed("a frame without its header", &|d| {
                d["figures"][ff]["boxes"][fb]
                    .as_object_mut()
                    .expect("a box")
                    .remove("header_height");
            }),
            changed("a folded box that opens no figure", &|d| {
                d["figures"][of]["boxes"][ob]
                    .as_object_mut()
                    .expect("a box")
                    .remove("opens");
            }),
            changed("a state box drawn in another figure", &|d| {
                d["figures"][sf]["boxes"][sb]["home"] = serde_json::json!({"kind": "document"})
            }),
            changed("a figure named by a number", &|d| {
                d["figures"][0]["name"] = serde_json::json!({"kind": "figure", "state": "4"})
            }),
            changed("an arrow's transition without its position", &|d| {
                d["figures"][af]["arrows"][aa]["transitions"][0]
                    .as_object_mut()
                    .expect("a transition")
                    .remove("transition_index");
            }),
            changed("an arrow's transition without its target", &|d| {
                d["figures"][af]["arrows"][aa]["transitions"][0]
                    .as_object_mut()
                    .expect("a transition")
                    .remove("target");
            }),
            changed("an arrow of one point", &|d| {
                let first = d["figures"][af]["arrows"][aa]["path"][0].clone();
                d["figures"][af]["arrows"][aa]["path"] = serde_json::json!([first]);
            }),
            changed("a point of three numbers", &|d| {
                d["figures"][af]["arrows"][aa]["label_at"] = serde_json::json!([1.0, 2.0, 3.0])
            }),
            changed("a row without its state", &|d| {
                d["figures"][rf]["rows"][rr]
                    .as_object_mut()
                    .expect("a row")
                    .remove("state_id");
            }),
        ];
        for (what, instance) in changes {
            assert!(
                !violations(&instance).is_empty(),
                "the schema accepted {what}"
            );
        }
    }

    /// Every element is keyed as the annotation overlay keys the node it
    /// draws: the states the figures box are the overlay's state nodes, and
    /// the transitions the arrows, the rows and the boxes' own lines stand
    /// for are its transition nodes — so a requirement a node claims joins
    /// the element that draws it.
    #[test]
    fn every_key_joins_the_annotation_overlay() {
        let model = parse(
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" initial="idle">
  <state id="idle" sce:req="REQ-1">
    <transition event="go" target="busy" sce:req="REQ-2"/>
    <transition event="tick" sce:req="REQ-3"/>
  </state>
  <state id="busy" initial="a">
    <state id="a"><transition event="next" target="b" sce:req="REQ-4"/></state>
    <state id="b"><transition event="back" target="idle"/></state>
  </state>
</scxml>"#,
        );
        let overlay = crate::annotation_overlay::overlay(&model);
        let of_type = |t: &str| -> BTreeSet<NodeKey> {
            overlay
                .nodes
                .iter()
                .filter(|n| n.node_type == t)
                .map(|n| n.key.clone())
                .collect()
        };
        let doc = drawn(&model);
        let mut states = BTreeSet::new();
        let mut transitions = BTreeSet::new();
        for figure in &doc.figures {
            for b in &figure.boxes {
                states.insert(b.key.clone());
                transitions.extend(b.in_place.iter().cloned());
            }
            for a in &figure.arrows {
                transitions.extend(a.transitions.iter().map(|t| t.key.key.clone()));
            }
            transitions.extend(figure.rows.iter().map(|r| r.key.clone()));
        }
        assert_eq!(states, of_type("state"));
        assert_eq!(transitions, of_type("transition"));

        let claimed: Vec<&crate::annotation_overlay::OverlayNode> = overlay
            .nodes
            .iter()
            .filter(|n| !n.requirements.is_empty())
            .collect();
        assert_eq!(claimed.len(), 4, "{claimed:?}");
        for node in claimed {
            assert!(
                states.contains(&node.key) || transitions.contains(&node.key),
                "{node:?} joins nothing the figures draw"
            );
        }
    }
}
