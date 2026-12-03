// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! The children the SCXML Recommendation lets each of its elements hold, and
//! the refusal of a child an element does not take.
//!
//! # Why
//!
//! The parsers reach an element's children by asking for them by name: the
//! root for its `<state>`s, a `<state>` for its `<transition>`s, a
//! `<datamodel>` for its `<data>`. A child written where no reader asks for
//! it was never read, and nothing said so. Reported 2026-12-03: a
//! `<transition>` written as a child of `<scxml>` was dropped by
//! `sce-codegen generate` with exit 0, the `<assign>` inside it never ran,
//! and the generated surface listed no input for its event.
//! `schemas/sce-forge.xsd` admits every W3C element laxly, so the grammar
//! could not say so either.
//!
//! # What this is, and is not
//!
//! A conforming document conforms to the schema (the clause
//! `crate::scxml_attributes` rests on), and the schema gives each element its
//! children. [`CONTENT_MODELS`] is the "Children" section the Recommendation
//! writes for each element: which children it takes, how many of each, which
//! two exclude each other, and the order an `<if>`'s partitions keep.
//! [`outside_content_model`] answers with every child that breaks it, and
//! [`refuse_outside_content_model`] refuses the document. Both parsers run it
//! before any reader asks for a child by name, so the refusal names the
//! element written in the wrong place rather than whatever its absence breaks
//! later. `tests/an_scxml_child_outside_its_content_model_is_refused.rs` holds
//! the table to the specification text the ledger keeps.
//!
//! * **The SCXML namespace only.** The schema admits an element of any other
//!   namespace wherever it admits SCXML content (`xs:any namespace="##other"`
//!   in every element's content), and such an element is its own namespace's
//!   to judge: SCE's by the read ledger (`crate::read_ledger`) and by the
//!   reader of executable content, which refuse an `sce:` element nothing
//!   reads; any other is left to the platform, as the Recommendation leaves
//!   it. Nothing under such an element is read here.
//! * **SCE's extensions in the SCXML namespace are marked as SCE's.** A native
//!   host action is written `<script><cpp>…</cpp></script>` or with `<kt>`
//!   (docs/SCE_ACCEPTED_SUBSET.md), in the document's own namespace. Those two
//!   children carry [`Origin::Sce`], so the table stays comparable with the
//!   Recommendation's text and the extension is not mistaken for it.
//! * **A value carried as written is not judged.** The children of `<data>`,
//!   `<assign>` and `<content>` are a value (an XML datamodel's tree, an
//!   inline child machine its own parse judges, an inline forge kind its own
//!   reader judges), not structure.
//! * **What is written, not what is absent.** The table says an `<initial>`
//!   and a `<history>` hold exactly one `<transition>`; a second one is
//!   refused here, and one holding none is a question for the reader that
//!   needs it.

use roxmltree::Node;

use crate::forge::error::{ForgeError, Located, ValidationError};
use crate::model::SCXML_NAMESPACE;
use crate::near_miss::near_misses;

/// The SCXML elements that are executable content, in the order the
/// Recommendation lists them. `<elseif>` and `<else>` are not among them:
/// only an `<if>` takes them.
pub const EXECUTABLE_CONTENT: &[&str] = &[
    "raise", "if", "foreach", "log", "assign", "script", "send", "cancel",
];

/// How many children of one name an element takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Occurs {
    /// Zero or more.
    Any,
    /// Zero or one.
    AtMostOne,
    /// Exactly one. Only the upper bound is judged here (the module header
    /// says why).
    Once,
}

/// Whose vocabulary a child belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Origin {
    /// The Recommendation's "Children" section lists it.
    Recommendation,
    /// SCE admits it, in the SCXML namespace, beyond the Recommendation.
    Sce,
}

/// One child an element takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Child {
    /// Its local name.
    pub name: &'static str,
    pub occurs: Occurs,
    pub origin: Origin,
}

/// What an element's children are.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Children {
    /// These children, and no other element of the SCXML namespace.
    Only(&'static [Child]),
    /// Any number of each element of [`EXECUTABLE_CONTENT`], and these
    /// children beside them.
    ExecutableContentAnd(&'static [Child]),
    /// A value carried as written, which is not structure and is not judged.
    Value,
}

/// The content model of one SCXML element.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ContentModel {
    /// The element's local name.
    pub element: &'static str,
    pub children: Children,
    /// Pairs of children the element takes one of, but not both.
    pub exclusive: &'static [(&'static str, &'static str)],
    /// Pairs `(earlier, later)`: no `earlier` child follows a `later` one.
    pub before: &'static [(&'static str, &'static str)],
}

const fn child(name: &'static str, occurs: Occurs) -> Child {
    Child {
        name,
        occurs,
        origin: Origin::Recommendation,
    }
}

const fn extension(name: &'static str, occurs: Occurs) -> Child {
    Child {
        name,
        occurs,
        origin: Origin::Sce,
    }
}

const fn model(element: &'static str, children: Children) -> ContentModel {
    ContentModel {
        element,
        children,
        exclusive: &[],
        before: &[],
    }
}

/// The content model of every SCXML element, in the order the Recommendation
/// defines the elements, each element's children in the order its "Children"
/// section lists them.
///
/// An element of the SCXML namespace with no entry is one neither the
/// Recommendation nor SCE defines, and its parent refuses it.
pub const CONTENT_MODELS: &[ContentModel] = &[
    model(
        "scxml",
        Children::Only(&[
            child("state", Occurs::Any),
            child("parallel", Occurs::Any),
            child("final", Occurs::Any),
            child("datamodel", Occurs::AtMostOne),
            child("script", Occurs::AtMostOne),
        ]),
    ),
    model(
        "state",
        Children::Only(&[
            child("onentry", Occurs::Any),
            child("onexit", Occurs::Any),
            child("transition", Occurs::Any),
            child("initial", Occurs::AtMostOne),
            child("state", Occurs::Any),
            child("parallel", Occurs::Any),
            child("final", Occurs::Any),
            child("history", Occurs::Any),
            child("datamodel", Occurs::AtMostOne),
            child("invoke", Occurs::Any),
        ]),
    ),
    model(
        "parallel",
        Children::Only(&[
            child("onentry", Occurs::Any),
            child("onexit", Occurs::Any),
            child("transition", Occurs::Any),
            child("state", Occurs::Any),
            child("parallel", Occurs::Any),
            child("history", Occurs::Any),
            child("datamodel", Occurs::AtMostOne),
            child("invoke", Occurs::Any),
        ]),
    ),
    model("transition", Children::ExecutableContentAnd(&[])),
    model(
        "initial",
        Children::Only(&[child("transition", Occurs::Once)]),
    ),
    model(
        "final",
        Children::Only(&[
            child("onentry", Occurs::Any),
            child("onexit", Occurs::Any),
            child("donedata", Occurs::AtMostOne),
        ]),
    ),
    model("onentry", Children::ExecutableContentAnd(&[])),
    model("onexit", Children::ExecutableContentAnd(&[])),
    model(
        "history",
        Children::Only(&[child("transition", Occurs::Once)]),
    ),
    model("raise", Children::Only(&[])),
    ContentModel {
        element: "if",
        children: Children::ExecutableContentAnd(&[
            child("elseif", Occurs::Any),
            child("else", Occurs::AtMostOne),
        ]),
        exclusive: &[],
        before: &[("elseif", "else")],
    },
    model("elseif", Children::Only(&[])),
    model("else", Children::Only(&[])),
    model("foreach", Children::ExecutableContentAnd(&[])),
    model("log", Children::Only(&[])),
    model("datamodel", Children::Only(&[child("data", Occurs::Any)])),
    model("data", Children::Value),
    model("assign", Children::Value),
    ContentModel {
        element: "donedata",
        children: Children::Only(&[
            child("content", Occurs::AtMostOne),
            child("param", Occurs::Any),
        ]),
        exclusive: &[("content", "param")],
        before: &[],
    },
    model("content", Children::Value),
    model("param", Children::Only(&[])),
    ContentModel {
        element: "script",
        children: Children::Only(&[
            extension("cpp", Occurs::AtMostOne),
            extension("kt", Occurs::AtMostOne),
        ]),
        // The reader takes the first native block and stops
        // (`parse_executable_content_single`), so a second one would be
        // dropped.
        exclusive: &[("cpp", "kt")],
        before: &[],
    },
    ContentModel {
        element: "send",
        children: Children::Only(&[
            child("param", Occurs::Any),
            child("content", Occurs::AtMostOne),
        ]),
        exclusive: &[("content", "param")],
        before: &[],
    },
    model("cancel", Children::Only(&[])),
    model(
        "invoke",
        Children::Only(&[
            child("param", Occurs::Any),
            child("finalize", Occurs::AtMostOne),
            child("content", Occurs::AtMostOne),
        ]),
    ),
    model("finalize", Children::ExecutableContentAnd(&[])),
];

/// The content model of the SCXML element named `element`, or `None` for a
/// name the namespace does not define.
pub fn content_model(element: &str) -> Option<&'static ContentModel> {
    CONTENT_MODELS.iter().find(|model| model.element == element)
}

impl ContentModel {
    /// How many children named `name` this element takes, or `None` when it
    /// takes none. A value takes no child as structure.
    pub fn occurs(&self, name: &str) -> Option<Occurs> {
        let listed = |children: &[Child]| {
            children
                .iter()
                .find(|child| child.name == name)
                .map(|child| child.occurs)
        };
        match self.children {
            Children::Value => None,
            Children::Only(children) => listed(children),
            Children::ExecutableContentAnd(children) => listed(children)
                .or_else(|| EXECUTABLE_CONTENT.contains(&name).then_some(Occurs::Any)),
        }
    }

    /// The local name of every child this element takes, executable content
    /// first where it takes it.
    pub fn takes(&self) -> Vec<&'static str> {
        match self.children {
            Children::Value => Vec::new(),
            Children::Only(children) => children.iter().map(|child| child.name).collect(),
            Children::ExecutableContentAnd(children) => EXECUTABLE_CONTENT
                .iter()
                .copied()
                .chain(children.iter().map(|child| child.name))
                .collect(),
        }
    }
}

/// Every SCXML element that takes a child named `name`, in table order.
pub fn taken_by(name: &str) -> Vec<&'static str> {
    CONTENT_MODELS
        .iter()
        .filter(|model| model.occurs(name).is_some())
        .map(|model| model.element)
        .collect()
}

/// How a child breaks its parent's content model.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Breach {
    /// No element of the SCXML namespace has this name. `near` holds the
    /// children the parent takes whose spelling is nearest, by local name.
    Unknown { near: Vec<String> },
    /// An SCXML element the parent does not take. `taken_by` names every
    /// element that does.
    NotTaken { taken_by: Vec<String> },
    /// One more of its name than the parent takes.
    Repeated,
    /// Written beside a sibling the parent takes instead of it.
    Excludes { sibling: String },
    /// Written after a sibling it must precede.
    After { sibling: String },
}

/// An SCXML child its parent's content model does not admit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OutsideContentModel {
    /// The parent's tag as written.
    pub parent: String,
    /// The child's tag as written, its prefix included when the document
    /// writes one: the record's `actual`.
    pub child: String,
    /// 1-based row and column of the child's tag name.
    pub row: u32,
    pub col: u32,
    /// The local name of every child the parent takes.
    pub takes: Vec<String>,
    pub breach: Breach,
}

impl OutsideContentModel {
    /// The child's local name.
    pub fn local(&self) -> &str {
        self.child
            .split_once(':')
            .map_or(self.child.as_str(), |(_, local)| local)
    }

    /// `local` spelled with the prefix the child is written with, so it can
    /// stand where the child's tag stands.
    pub fn spelled_as_written(&self, local: &str) -> String {
        match self.child.split_once(':') {
            Some((prefix, _)) => format!("{prefix}:{local}"),
            None => local.to_string(),
        }
    }

    /// What one record says: the child, its parent, what the parent takes,
    /// and how the child breaks it.
    pub fn message(&self) -> String {
        let (parent, child, local) = (&self.parent, &self.child, self.local());
        let takes = if self.takes.is_empty() {
            "no SCXML element".to_string()
        } else {
            self.takes.join(", ")
        };
        match &self.breach {
            Breach::Unknown { near } => {
                let mut said = format!(
                    "<{child}> is not an element of SCXML, and <{parent}> takes no child of that \
                     name (it takes {takes})"
                );
                if !near.is_empty() {
                    let near: Vec<String> = near
                        .iter()
                        .map(|name| format!("<{}>", self.spelled_as_written(name)))
                        .collect();
                    said.push_str(&format!("; did you mean {}", near.join(" or ")));
                }
                said
            }
            Breach::NotTaken { taken_by } => {
                let under = if taken_by.is_empty() {
                    format!("no SCXML element takes <{local}> as a child")
                } else {
                    format!("SCXML writes <{local}> under {}", tags_listed(taken_by))
                };
                format!("<{child}> is not a child of <{parent}> in SCXML (<{parent}> takes {takes}); {under}")
            }
            Breach::Repeated => {
                format!("<{parent}> takes at most one <{local}>, and this <{child}> is one more")
            }
            Breach::Excludes { sibling } => format!(
                "<{parent}> takes <{local}> or <{sibling}> but not both, and this <{child}> is \
                 written beside a <{sibling}>"
            ),
            Breach::After { sibling } => format!(
                "<{child}> is written after the <{sibling}> of its <{parent}>, and every \
                 <{local}> comes before the <{sibling}>"
            ),
        }
    }
}

/// `<a>`, `<a> or <b>`, `<a>, <b> or <c>`.
fn tags_listed(names: &[String]) -> String {
    let tags: Vec<String> = names.iter().map(|name| format!("<{name}>")).collect();
    match tags.split_last() {
        Some((last, [])) => last.clone(),
        Some((last, rest)) => format!("{} or {last}", rest.join(", ")),
        None => String::new(),
    }
}

/// The one-line message of a list of records: the first record's, and how
/// many follow it.
pub fn summary(records: &[OutsideContentModel]) -> String {
    match records {
        [] => "no SCXML child outside its content model".to_string(),
        [only] => only.message(),
        [first, rest @ ..] => format!(
            "{} (and {} more SCXML child element(s) outside their content model)",
            first.message(),
            rest.len()
        ),
    }
}

/// The SCXML children at and below `root` that their parent's content model
/// does not admit, in document order. Nothing is found under a root outside
/// the SCXML namespace.
pub fn outside_content_model(root: &Node) -> Vec<OutsideContentModel> {
    let mut out = Vec::new();
    if is_scxml(root) {
        collect(root, &mut out);
    }
    out
}

fn is_scxml(node: &Node) -> bool {
    node.is_element() && node.tag_name().namespace() == Some(SCXML_NAMESPACE)
}

/// The tag of `node` as the document writes it, and the byte offset it
/// begins at: just after the `<` that opens the element.
fn tag_as_written<'input>(node: &Node<'_, 'input>) -> (&'input str, usize) {
    let start = node.range().start + 1;
    let input = node.document().input_text();
    let rest = input.get(start..).unwrap_or_default();
    let end = rest
        .find(|c: char| c.is_whitespace() || c == '/' || c == '>')
        .unwrap_or(rest.len());
    (&rest[..end], start)
}

fn collect(node: &Node, out: &mut Vec<OutsideContentModel>) {
    let Some(model) = content_model(node.tag_name().name()) else {
        // An element the namespace does not define: its parent refuses it,
        // and what it holds means nothing.
        return;
    };
    if model.children == Children::Value {
        return;
    }
    let mut seen: Vec<&str> = Vec::new();
    for child in node.children().filter(is_scxml) {
        let name = child.tag_name().name();
        if let Some(breach) = breach(model, name, &seen) {
            let (written, start) = tag_as_written(&child);
            let at = child.document().text_pos_at(start);
            out.push(OutsideContentModel {
                parent: tag_as_written(node).0.to_string(),
                child: written.to_string(),
                row: at.row,
                col: at.col,
                takes: model.takes().into_iter().map(String::from).collect(),
                breach,
            });
        }
        seen.push(name);
        collect(&child, out);
    }
}

/// How a child named `name` breaks `model`, written after the siblings
/// `seen`, or `None` when the model admits it there.
fn breach(model: &ContentModel, name: &str, seen: &[&str]) -> Option<Breach> {
    let Some(occurs) = model.occurs(name) else {
        let holders = taken_by(name);
        return Some(if content_model(name).is_some() || !holders.is_empty() {
            Breach::NotTaken {
                taken_by: holders.into_iter().map(String::from).collect(),
            }
        } else {
            Breach::Unknown {
                near: near_misses(name, model.takes()),
            }
        });
    };
    if occurs != Occurs::Any && seen.contains(&name) {
        return Some(Breach::Repeated);
    }
    let excluded = model.exclusive.iter().find_map(|&(a, b)| {
        if a == name && seen.contains(&b) {
            Some(b)
        } else if b == name && seen.contains(&a) {
            Some(a)
        } else {
            None
        }
    });
    if let Some(sibling) = excluded {
        return Some(Breach::Excludes {
            sibling: sibling.to_string(),
        });
    }
    model
        .before
        .iter()
        .find(|&&(earlier, later)| earlier == name && seen.contains(&later))
        .map(|&(_, later)| Breach::After {
            sibling: later.to_string(),
        })
}

/// Refuse the document when any SCXML element holds a child its content
/// model does not admit. One refusal for the whole list: each fans out to a
/// diagnostic of its own, at the child.
pub(crate) fn refuse_outside_content_model(
    root: &Node,
    doc_name: &str,
) -> Result<(), Located<ForgeError>> {
    let outside = outside_content_model(root);
    let Some(first) = outside.first() else {
        return Ok(());
    };
    let (row, col) = (first.row, first.col);
    Err(Located::new(
        ValidationError::OutsideScxmlContentModel(outside).into(),
        doc_name,
        Some(row),
        Some(col),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    const NS: &str = "http://www.w3.org/2005/07/scxml";

    fn outside(body: &str) -> Vec<OutsideContentModel> {
        let text = format!(
            r#"<scxml xmlns="{NS}" xmlns:sce="http://sce.dev/ext" version="1.0">{body}</scxml>"#
        );
        let document = roxmltree::Document::parse(&text).unwrap();
        outside_content_model(&document.root_element())
    }

    fn strings(names: &[&str]) -> Vec<String> {
        names.iter().map(|name| name.to_string()).collect()
    }

    #[test]
    fn a_transition_under_the_root_is_found_at_its_tag_with_where_it_belongs() {
        let text = "<scxml xmlns=\"http://www.w3.org/2005/07/scxml\" initial=\"a\">\n  \
                    <transition event=\"go\"><assign location=\"n\" expr=\"n + 1\"/></transition>\n  \
                    <state id=\"a\"/>\n</scxml>";
        let document = roxmltree::Document::parse(text).unwrap();
        let found = outside_content_model(&document.root_element());
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!(
            (found[0].parent.as_str(), found[0].child.as_str()),
            ("scxml", "transition")
        );
        assert_eq!((found[0].row, found[0].col), (2, 4));
        assert_eq!(
            found[0].breach,
            Breach::NotTaken {
                taken_by: strings(&["state", "parallel", "initial", "history"])
            }
        );
        let said = found[0].message();
        assert!(
            said.contains("<transition> is not a child of <scxml>")
                && said.contains("takes state, parallel, final, datamodel, script")
                && said.contains("<state>, <parallel>, <initial> or <history>"),
            "{said}"
        );
    }

    #[test]
    fn a_misspelt_child_is_unknown_and_named_the_nearest_the_parent_takes() {
        let found = outside(r#"<state id="a"><trnsition event="e"/></state>"#);
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!(
            found[0].breach,
            Breach::Unknown {
                near: strings(&["transition"])
            }
        );
        assert!(
            found[0].message().contains("did you mean <transition>"),
            "{}",
            found[0].message()
        );
    }

    #[test]
    fn a_second_child_the_parent_takes_once_is_one_more() {
        let found = outside(
            r#"<state id="a"><datamodel/><datamodel/><initial><transition target="b"/><transition target="b"/></initial><state id="b"/></state>"#,
        );
        let breaches: Vec<(&str, &Breach)> = found
            .iter()
            .map(|f| (f.child.as_str(), &f.breach))
            .collect();
        assert_eq!(
            breaches,
            vec![
                ("datamodel", &Breach::Repeated),
                ("transition", &Breach::Repeated)
            ]
        );
    }

    #[test]
    fn content_beside_param_and_an_elseif_after_the_else_are_refused() {
        let found = outside(
            r#"<state id="a"><onentry>
                 <send event="e"><content>x</content><param name="p" expr="1"/></send>
                 <if cond="true"><else/><elseif cond="false"/></if>
               </onentry></state>"#,
        );
        let breaches: Vec<(&str, &Breach)> = found
            .iter()
            .map(|f| (f.child.as_str(), &f.breach))
            .collect();
        assert_eq!(
            breaches,
            vec![
                (
                    "param",
                    &Breach::Excludes {
                        sibling: "content".into()
                    }
                ),
                (
                    "elseif",
                    &Breach::After {
                        sibling: "else".into()
                    }
                ),
            ]
        );
    }

    #[test]
    fn a_script_holds_one_native_block() {
        let found = outside(
            r#"<state id="a"><onentry><script><cpp>a();</cpp></script><script><cpp>a();</cpp><kt>b()</kt></script></onentry></state>"#,
        );
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!(found[0].child, "kt");
        assert_eq!(
            found[0].breach,
            Breach::Excludes {
                sibling: "cpp".into()
            }
        );
    }

    #[test]
    fn what_the_recommendation_admits_is_not_refused() {
        assert_eq!(
            outside(
                r#"<datamodel><data id="d" expr="1"/></datamodel>
                   <script>var x = 1;</script>
                   <state id="a" initial="b">
                     <onentry><raise event="r"/><log expr="1"/><assign location="d" expr="2"/>
                       <if cond="true"><cancel sendid="s"/><elseif cond="false"/><foreach array="d" item="i"><log expr="i"/></foreach><else/><send event="e"><param name="p" expr="1"/></send></if>
                     </onentry>
                     <onexit/>
                     <transition event="e" target="b"><script>x = 2;</script></transition>
                     <state id="b"/>
                     <history id="h"><transition target="b"/></history>
                     <invoke type="scxml"><param name="p" expr="1"/><finalize><assign location="d" expr="3"/></finalize><content><scxml/></content></invoke>
                     <datamodel><data id="e"/></datamodel>
                   </state>
                   <parallel id="p"><state id="r1"/><state id="r2"/><history id="ph"><transition target="r1"/></history></parallel>
                   <final id="f"><onentry/><donedata><param name="q" expr="1"/></donedata></final>"#
            ),
            Vec::new()
        );
    }

    #[test]
    fn another_namespace_and_a_value_carried_as_written_are_not_judged() {
        assert_eq!(
            outside(
                r#"<datamodel><data id="d"><state/><anything/></data></datamodel>
                   <state id="a">
                     <sce:provenance doc="x"/>
                     <onentry>
                       <foreign xmlns="urn:other"><state/></foreign>
                       <sce:foreach item="i" in="xs"><transition/></sce:foreach>
                       <assign location="d"><state/></assign>
                       <send event="e"><content><scxml><transition/></scxml></content></send>
                     </onentry>
                   </state>"#
            ),
            Vec::new()
        );
    }

    #[test]
    fn a_prefixed_document_is_named_and_spelled_as_written() {
        let text = format!(
            r#"<s:scxml xmlns:s="{NS}"><s:state id="a"><s:trnsition event="e"/></s:state></s:scxml>"#
        );
        let document = roxmltree::Document::parse(&text).unwrap();
        let found = outside_content_model(&document.root_element());
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!(
            (found[0].parent.as_str(), found[0].child.as_str()),
            ("s:state", "s:trnsition")
        );
        assert_eq!(found[0].spelled_as_written("transition"), "s:transition");
        assert!(
            found[0].message().contains("did you mean <s:transition>"),
            "{}",
            found[0].message()
        );
    }

    #[test]
    fn every_child_the_table_names_is_an_element_the_table_defines_or_an_extension() {
        for model in CONTENT_MODELS {
            let listed = match model.children {
                Children::Only(children) | Children::ExecutableContentAnd(children) => children,
                Children::Value => &[],
            };
            for child in listed {
                assert!(
                    content_model(child.name).is_some() || child.origin == Origin::Sce,
                    "<{}> takes <{}>, which the table does not define",
                    model.element,
                    child.name
                );
            }
            for (a, b) in model.exclusive.iter().chain(model.before) {
                assert!(
                    model.occurs(a).is_some() && model.occurs(b).is_some(),
                    "<{}> pairs <{a}> with <{b}>, and takes not both",
                    model.element
                );
            }
        }
        for name in EXECUTABLE_CONTENT {
            assert!(content_model(name).is_some(), "<{name}>");
        }
    }
}
