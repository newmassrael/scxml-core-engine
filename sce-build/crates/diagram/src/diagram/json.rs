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
//! [`NodeKey`], the annotation overlay's own key, written as the same object
//! the overlay writes: a box by the state or `<history>` it stands for; an
//! arrow by each transition it stands for — a state's by the state and its
//! position there in document order, a history's default by the history —
//! with the target this arrow reaches; a table row by the transition it
//! describes. Every other element an arrow names is named by its key too:
//! each end by the key of the box it is drawn to, taken from that box, the
//! target of each transition and the state inside a folded box it leaves by
//! the key [`super::element_key`] gives the boxes. The SVG writes the same
//! keys on the same elements. A key names one element of the document, so a
//! host joins a requirement to what draws it by finding the overlay node whose
//! `key` (or, for an action, whose `within`) is equal to the element's key.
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
use super::fit::Printed;
use super::layout::{Laid, Node, Placed};
use super::metrics::Face;
use super::route::Point;
use super::svg::coordinate;
use super::{Arrow, Diagram, Figure, FigureName, TransitionKey};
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

/// The keys of an arrow: each transition it stands for, with the target it
/// reaches, in the arrow's own order.
pub fn arrow_keys(arrow: &Arrow) -> Vec<TransitionKey> {
    arrow
        .transitions
        .iter()
        .map(super::TransitionRef::arrow_key)
        .collect()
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
    /// What the box stands for: a state, or a `<history>`.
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

/// Whether the box an arrow end reaches is drawn in this figure, as itself or
/// folded, or stands at the figure's edge for one drawn in another.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum EndKind {
    Shown,
    Elsewhere,
}

/// One end of an arrow: the box it reaches, by that box's own key.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct EndJson {
    pub kind: EndKind,
    pub key: NodeKey,
}

/// One arrow.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ArrowJson {
    pub transitions: Vec<ArrowTransition>,
    pub from: EndJson,
    pub to: EndJson,
    /// The state (or `<history>`) inside a folded box the arrow really
    /// leaves.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub from_inside: Option<NodeKey>,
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
    /// `key` and `target`, written inline.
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
    /// The transition it describes.
    pub key: NodeKey,
    /// The transition as the statechart page writes it.
    pub lines: Vec<String>,
    /// Where the row starts, below `table_top`.
    pub top: f64,
}

/// The document of the figures `printed`, drawn for `paper` and written by the
/// generator whose sources have the digest `generator`.
pub fn document(generator: &'static str, printed: &[Printed], paper: Paper) -> DiagramDocument {
    let split = Diagram {
        figures: printed.iter().map(|p| p.figure.clone()).collect(),
    };
    DiagramDocument {
        v: DIAGRAM_VERSION,
        generator,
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

/// The key of a placed box, which the box and every arrow end that reaches
/// it write.
fn box_key(placed: &Placed) -> NodeKey {
    placed.sized.key.clone()
}

/// An arrow end, as the box the layout reached it with: an end is the key of
/// the box it is drawn to, never a name of its own.
fn end(laid: &Laid, node: Node) -> EndJson {
    EndJson {
        kind: match node {
            Node::Frame | Node::Inner(_) => EndKind::Shown,
            Node::Edge(_) => EndKind::Elsewhere,
        },
        key: box_key(laid.placed(node)),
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
            key: box_key(frame),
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
            key: box_key(placed),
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
    // `figure.arrows`, `arrows` and `laid.ends` are one list in one order:
    // the routed arrow and the two boxes of each arrow the split made.
    let arrows = p
        .figure
        .arrows
        .iter()
        .zip(&p.arrows)
        .zip(&laid.ends)
        .map(|((arrow, routed), &(from, to))| ArrowJson {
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
            from: end(laid, from),
            to: end(laid, to),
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
                key: r.key(),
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

    const SCHEMA: &str = include_str!("../../../../../schemas/sce-diagram.v1.schema.json");
    const OVERLAY_SCHEMA: &str =
        include_str!("../../../../../schemas/sce-annotation-overlay.v2.schema.json");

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

    /// The generator the documents of these tests are written by.
    const WRITER: &str = "00112233445566778899aabbccddeeff00112233445566778899aabbccddeeff";

    fn parse(body: &str) -> SCXMLModel {
        SCXMLParser::new()
            .parse_string(body, "diagram-json")
            .expect("parses")
    }

    /// The main test component of the test profile's fixtures: a statechart
    /// read through the statechart's pipeline.
    fn job_tester() -> SCXMLModel {
        let path = format!(
            "{}/tests/fixtures/test_profile/job_tester.scxml",
            crate::PACKAGE_DIR
        );
        SCXMLParser::new().parse_file(&path).expect("parses")
    }

    fn drawn(model: &SCXMLModel) -> DiagramDocument {
        let page = Page::named(PAGE, 7.0).expect("a page of the list");
        let printed = print(model, &EN, page).expect("fits");
        document(
            WRITER,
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
            assert_eq!(doc["generator"], WRITER);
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
                .any(|t| t["key"]["history_id"] == "back"),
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
            changed("a box without its key", &|d| {
                d["figures"][sf]["boxes"][sb]
                    .as_object_mut()
                    .expect("a box")
                    .remove("key");
            }),
            changed("a box keyed as an invoke", &|d| {
                let id = d["figures"][sf]["boxes"][sb]["key"]["state_id"].clone();
                d["figures"][sf]["boxes"][sb]["key"] =
                    serde_json::json!({"state_id": id, "invoke_index": 0});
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
            changed("an arrow's transition keyed as a state", &|d| {
                d["figures"][af]["arrows"][aa]["transitions"][0]["key"]
                    .as_object_mut()
                    .expect("a key")
                    .remove("transition_index");
            }),
            changed("an arrow's transition without its target", &|d| {
                d["figures"][af]["arrows"][aa]["transitions"][0]
                    .as_object_mut()
                    .expect("a transition")
                    .remove("target");
            }),
            changed("an arrow end named by an id", &|d| {
                let id = d["figures"][af]["arrows"][aa]["from"]["key"]["state_id"].clone();
                d["figures"][af]["arrows"][aa]["from"] =
                    serde_json::json!({"kind": "shown", "state": id});
            }),
            changed("an arrow end keyed as a transition", &|d| {
                d["figures"][af]["arrows"][aa]["to"]["key"]["transition_index"] =
                    serde_json::json!(0);
            }),
            changed("an arrow of one point", &|d| {
                let first = d["figures"][af]["arrows"][aa]["path"][0].clone();
                d["figures"][af]["arrows"][aa]["path"] = serde_json::json!([first]);
            }),
            changed("a point of three numbers", &|d| {
                d["figures"][af]["arrows"][aa]["label_at"] = serde_json::json!([1.0, 2.0, 3.0])
            }),
            changed("a row without its key", &|d| {
                d["figures"][rf]["rows"][rr]
                    .as_object_mut()
                    .expect("a row")
                    .remove("key");
            }),
            changed("a row keyed as a history", &|d| {
                d["figures"][rf]["rows"][rr]["key"] = serde_json::json!({"history_id": "back"})
            }),
        ];
        for (what, instance) in changes {
            assert!(
                !violations(&instance).is_empty(),
                "the schema accepted {what}"
            );
        }
    }

    /// The keys the overlay places its nodes by: each node's `key`, and the
    /// `within` of each node that sits in an element.
    fn overlay_keys(
        overlay: &crate::annotation_overlay::AnnotationOverlay,
    ) -> (Vec<NodeKey>, BTreeSet<NodeKey>) {
        use crate::annotation_overlay::Place;
        let mut is = Vec::new();
        let mut within = BTreeSet::new();
        for node in &overlay.nodes {
            match &node.place {
                Some(Place::Is(key)) => is.push(key.clone()),
                Some(Place::Within(key)) => {
                    within.insert(key.clone());
                }
                None => {}
            }
        }
        (is, within)
    }

    /// The keys a document's figures draw: every box's, and every
    /// transition's an arrow, a row or a box's own lines stand for.
    fn drawn_keys(doc: &DiagramDocument) -> (BTreeSet<NodeKey>, BTreeSet<NodeKey>) {
        let mut boxes = BTreeSet::new();
        let mut transitions = BTreeSet::new();
        for figure in &doc.figures {
            for b in &figure.boxes {
                boxes.insert(b.key.clone());
                transitions.extend(b.in_place.iter().cloned());
            }
            for a in &figure.arrows {
                transitions.extend(a.transitions.iter().map(|t| t.key.key.clone()));
            }
            transitions.extend(figure.rows.iter().map(|r| r.key.clone()));
        }
        (boxes, transitions)
    }

    /// Every element is keyed as the annotation overlay keys the node it
    /// draws: the states the figures box and the transitions the arrows, the
    /// rows and the boxes' own lines stand for are exactly the overlay's
    /// keys — compared as keys, with no filter on what kind of node each is —
    /// so a requirement a node claims joins the element that draws it.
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
        let overlay = crate::annotation_overlay::overlay(WRITER, &model);
        let (is, _) = overlay_keys(&overlay);
        let (boxes, transitions) = drawn_keys(&drawn(&model));
        let drawn: BTreeSet<NodeKey> = boxes.union(&transitions).cloned().collect();
        assert_eq!(drawn, is.iter().cloned().collect::<BTreeSet<NodeKey>>());

        let claimed: Vec<&crate::annotation_overlay::OverlayNode> = overlay
            .nodes
            .iter()
            .filter(|n| !n.requirements.is_empty())
            .collect();
        assert_eq!(claimed.len(), 4, "{claimed:?}");
        for node in claimed {
            let Some(crate::annotation_overlay::Place::Is(key)) = &node.place else {
                panic!("{node:?} is no element");
            };
            assert!(
                drawn.contains(key),
                "{node:?} joins nothing the figures draw"
            );
        }
    }

    /// No two different elements of a document share a key, in the overlay
    /// or in the figures: an invoke and a transition of the same state, a
    /// `<history>` and its default transition, a state and its transitions
    /// are each told apart by the key alone. And the keys of the two outputs
    /// are one key: the history's default the figures draw is the element the
    /// overlay places the default's content in.
    #[test]
    fn no_two_elements_of_a_document_share_a_key() {
        let model = parse(
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" initial="idle">
  <state id="idle">
    <transition event="go" target="busy" sce:req="REQ-T"/>
    <invoke type="scxml" src="child.scxml" sce:req="REQ-I"/>
  </state>
  <state id="busy" initial="work">
    <history id="back"><transition target="work"><raise event="resumed"/></transition></history>
    <state id="work"><transition event="pause" target="back"/></state>
  </state>
</scxml>"#,
        );
        let overlay = crate::annotation_overlay::overlay(WRITER, &model);
        let (is, within) = overlay_keys(&overlay);
        let unique: BTreeSet<&NodeKey> = is.iter().collect();
        assert_eq!(
            unique.len(),
            is.len(),
            "two overlay nodes share a key: {is:?}"
        );
        let invoke = NodeKey::invoke("idle", 0);
        let transition = NodeKey::transition("idle", 0);
        assert!(is.contains(&invoke) && is.contains(&transition), "{is:?}");
        for (key, claim) in [(&invoke, "REQ-I"), (&transition, "REQ-T")] {
            let claims: Vec<&Vec<String>> = overlay
                .nodes
                .iter()
                .filter(|n| n.place == Some(crate::annotation_overlay::Place::Is(key.clone())))
                .map(|n| &n.requirements)
                .collect();
            assert_eq!(claims, [&vec![claim.to_string()]], "{key:?}");
        }

        let doc = drawn(&model);
        for figure in &doc.figures {
            let boxes: Vec<&NodeKey> = figure.boxes.iter().map(|b| &b.key).collect();
            let rows: Vec<&NodeKey> = figure.rows.iter().map(|r| &r.key).collect();
            let arrows: Vec<&TransitionKey> = figure
                .arrows
                .iter()
                .flat_map(|a| a.transitions.iter().map(|t| &t.key))
                .collect();
            for (what, count, distinct) in [
                (
                    "boxes",
                    boxes.len(),
                    boxes.iter().collect::<BTreeSet<_>>().len(),
                ),
                (
                    "rows",
                    rows.len(),
                    rows.iter().collect::<BTreeSet<_>>().len(),
                ),
                (
                    "arrows",
                    arrows.len(),
                    arrows.iter().collect::<BTreeSet<_>>().len(),
                ),
            ] {
                assert_eq!(count, distinct, "{:?}: two {what} share a key", figure.name);
            }
        }
        let (boxes, transitions) = drawn_keys(&doc);
        assert!(
            boxes.is_disjoint(&transitions),
            "a box and a transition share a key: {:?}",
            boxes.intersection(&transitions).collect::<Vec<_>>()
        );
        let history = NodeKey::history("back");
        let default = NodeKey::history_default("back");
        assert!(boxes.contains(&history), "{boxes:?}");
        assert!(transitions.contains(&default), "{transitions:?}");
        assert!(
            within.contains(&default),
            "the default's content is placed in the default the figures draw: {within:?}"
        );
        // Every element the figures draw that the overlay holds a node for
        // is that node's key; a history, which the model keeps no
        // requirement on, is the one element no overlay node is.
        for key in boxes.iter().chain(&transitions) {
            match key {
                NodeKey::History { .. } | NodeKey::HistoryDefault { .. } => {
                    assert!(!is.contains(key), "{key:?}")
                }
                _ => assert!(is.contains(key), "{key:?} is no overlay node"),
            }
        }
    }

    /// Every arrow end is the key of exactly one box of its figure, of the
    /// role its kind says — a box of this figure for `shown`, one of the
    /// edge column for `elsewhere` — swept over ends that reach a
    /// `<history>` both ways, where a key built from the end's id as a
    /// state's would reach no box.
    #[test]
    fn every_arrow_end_is_the_key_of_one_box_of_its_figure() {
        let doc = drawn(&parse(
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="a">
  <state id="a" initial="a1">
    <history id="ha"><transition target="a1"/></history>
    <state id="a1"><transition event="out" target="b"/></state>
  </state>
  <state id="b" initial="b1">
    <state id="b1"><transition event="resume" target="ha"/></state>
  </state>
</scxml>"#,
        ));
        let mut reached = BTreeSet::new();
        for figure in &doc.figures {
            for arrow in &figure.arrows {
                for end in [&arrow.from, &arrow.to] {
                    let boxes: Vec<&BoxJson> = figure
                        .boxes
                        .iter()
                        .filter(|b| b.key == end.key)
                        .filter(|b| match end.kind {
                            EndKind::Shown => b.role != BoxRole::Elsewhere,
                            EndKind::Elsewhere => b.role == BoxRole::Elsewhere,
                        })
                        .collect();
                    assert_eq!(
                        boxes.len(),
                        1,
                        "{:?}: {end:?} is the key of {} box(es)",
                        figure.name,
                        boxes.len()
                    );
                    reached.insert((end.kind, end.key.clone()));
                }
            }
        }
        let history = NodeKey::history("ha");
        assert!(
            reached.contains(&(EndKind::Shown, history.clone()))
                && reached.contains(&(EndKind::Elsewhere, history)),
            "the sweep reaches a history drawn here and drawn elsewhere: {reached:?}"
        );
    }

    /// The overlay and the figures write one key: each kind of key the
    /// figures draw is defined in the diagram's schema exactly as the
    /// overlay's schema defines it.
    #[test]
    fn the_diagram_and_the_overlay_schemas_define_one_key() {
        let overlay: serde_json::Value =
            serde_json::from_str(OVERLAY_SCHEMA).expect("the overlay schema is JSON");
        let diagram = schema();
        for kind in [
            "state_key",
            "transition_key",
            "history_key",
            "history_default_key",
        ] {
            assert!(
                diagram["definitions"][kind].is_object(),
                "the diagram schema has no {kind}"
            );
            assert_eq!(
                diagram["definitions"][kind], overlay["definitions"][kind],
                "{kind}"
            );
        }
    }
}
