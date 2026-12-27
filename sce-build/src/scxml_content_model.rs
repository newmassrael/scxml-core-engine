// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! The children the SCXML Recommendation lets each of its elements hold, and
//! the refusal of a child an element does not take or lacks.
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
//! could not say so either. A child that is missing went unremarked the same
//! way: an `<initial>` with no `<transition>` was read as no default at all.
//!
//! # One table, two engines
//!
//! A conforming document conforms to the schema (the clause
//! `crate::scxml_attributes` rests on), and the schema gives each element its
//! children. The table is the "Children" section the Recommendation writes
//! for each element: which children it takes, how many of each, which two
//! exclude each other, and the order an `<if>`'s partitions keep. It is data,
//! `sce/src/parsing/scxml_content_model.json`, read here and by the
//! Interpreter's parser (`sce/src/parsing/ScxmlContentModel.cpp`), so the two
//! engines judge a document by one table rather than by two copies of it.
//! [`outside_content_model`] answers with every child that breaks it, and
//! [`refuse_outside_content_model`] refuses the document. Both of this crate's
//! parsers run it before any reader asks for a child by name, so the refusal
//! names the element written in the wrong place rather than whatever its
//! absence breaks later. `tests/an_scxml_child_outside_its_content_model_is_refused.rs`
//! holds the table to the specification text the ledger keeps.
//!
//! * **How many, both ways.** An element takes at most as many children of a
//!   name as the table says, and at least one where it says "Occurs once":
//!   the `<transition>` of an `<initial>` (§scxml-3.6.2) and of a `<history>`
//!   (§scxml-3.10.2). A missing child is reported at the tag of the element
//!   that lacks it.
//! * **A statechart holds a state.** "A conformant SCXML document MUST have
//!   at least one `<state>`, `<parallel>` or `<final>` child" (§scxml-3.2.2):
//!   the table names the three as the root's `holds_one_of`. The rule is the
//!   statechart's ([`Role::Statechart`]); a document of another `sce:kind`
//!   wears the same root and declares no state ([`Role::Declaration`]).
//! * **The schema's minimum, not the prose's.** §scxml-4.6 says a
//!   `<foreach>`'s children "consist of one or more items of executable
//!   content", while the schema gives that content `minOccurs="0"` and the
//!   W3C conformance documents write an empty `<foreach>` (tests 150 and 151).
//!   The schema is what a conforming document conforms to, so the table gives
//!   `<foreach>` no minimum.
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
//!   Recommendation's text and the extension is not mistaken for it. A
//!   `<script>` holds one of them: the reader takes the first native block and
//!   stops (`parse_executable_content_single`), so a second would be dropped.
//! * **A value carried as written is not judged.** The children of `<data>`,
//!   `<assign>` and `<content>` are a value (an XML datamodel's tree, an
//!   inline child machine its own parse judges, an inline forge kind its own
//!   reader judges), not structure.

use crate::rows::Placed as _;
use std::sync::LazyLock;

use roxmltree::Node;
use serde::Deserialize;

use crate::forge::error::{ForgeError, Located, ValidationError};
use crate::model::SCXML_NAMESPACE;
use crate::near_miss::near_misses;

/// The table as both engines read it, compiled in from the build directory's
/// copy of the checkout (`checkout_file!`, which the generator witness
/// names).
pub const CONTENT_MODEL_SOURCE: &str = checkout_file!("sce/src/parsing/scxml_content_model.json");

/// The whole table: the executable content, and every element's model.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Table {
    executable_content: Vec<String>,
    elements: Vec<ContentModel>,
}

static TABLE: LazyLock<Table> = LazyLock::new(|| {
    serde_json::from_str(CONTENT_MODEL_SOURCE).expect(
        "sce/src/parsing/scxml_content_model.json is held to its shape by this module's tests",
    )
});

/// The SCXML elements that are executable content, in the order the
/// Recommendation lists them. `<elseif>` and `<else>` are not among them:
/// only an `<if>` takes them.
pub fn executable_content() -> &'static [String] {
    &TABLE.executable_content
}

/// How many children of one name an element takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Occurs {
    /// Zero or more.
    Any,
    /// Zero or one.
    AtMostOne,
    /// Exactly one.
    Once,
}

/// Whose vocabulary a child belongs to.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Origin {
    /// The Recommendation's "Children" section lists it.
    #[default]
    Recommendation,
    /// SCE admits it, in the SCXML namespace, beyond the Recommendation.
    Sce,
}

/// One child an element takes.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Child {
    /// Its local name.
    pub name: String,
    pub occurs: Occurs,
    #[serde(default)]
    pub origin: Origin,
}

/// What an element's children are.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Children {
    /// These children, and no other element of the SCXML namespace.
    Only(Vec<Child>),
    /// Any number of each element of [`executable_content`], and these
    /// children beside them.
    ExecutableContentAnd(Vec<Child>),
    /// A value carried as written, which is not structure and is not judged.
    Value,
}

/// The content model of one SCXML element.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ContentModel {
    /// The element's local name.
    pub element: String,
    pub children: Children,
    /// Pairs of children the element takes one of, but not both.
    #[serde(default)]
    pub exclusive: Vec<(String, String)>,
    /// Pairs `(earlier, later)`: no `earlier` child follows a `later` one.
    #[serde(default)]
    pub before: Vec<(String, String)>,
    /// Children of which a statechart's element holds at least one; empty
    /// when the element states no such minimum.
    #[serde(default)]
    pub holds_one_of: Vec<String>,
}

/// The content model of every SCXML element, in the order the Recommendation
/// defines the elements, each element's children in the order its "Children"
/// section lists them.
///
/// An element of the SCXML namespace with no entry is one neither the
/// Recommendation nor SCE defines, and its parent refuses it.
pub fn content_models() -> &'static [ContentModel] {
    &TABLE.elements
}

/// The content model of the SCXML element named `element`, or `None` for a
/// name the namespace does not define.
pub fn content_model(element: &str) -> Option<&'static ContentModel> {
    content_models()
        .iter()
        .find(|model| model.element == element)
}

impl ContentModel {
    /// The children the model names, beside any executable content it takes.
    pub fn listed(&self) -> &[Child] {
        match &self.children {
            Children::Only(children) | Children::ExecutableContentAnd(children) => children,
            Children::Value => &[],
        }
    }

    /// How many children named `name` this element takes, or `None` when it
    /// takes none. A value takes no child as structure.
    pub fn occurs(&self, name: &str) -> Option<Occurs> {
        let listed = self
            .listed()
            .iter()
            .find(|child| child.name == name)
            .map(|child| child.occurs);
        match &self.children {
            Children::ExecutableContentAnd(_) => listed.or_else(|| {
                executable_content()
                    .iter()
                    .any(|executable| executable == name)
                    .then_some(Occurs::Any)
            }),
            Children::Only(_) | Children::Value => listed,
        }
    }

    /// The local name of every child this element takes, executable content
    /// first where it takes it.
    pub fn takes(&self) -> Vec<&str> {
        let mut takes: Vec<&str> = Vec::new();
        if matches!(self.children, Children::ExecutableContentAnd(_)) {
            takes.extend(executable_content().iter().map(String::as_str));
        }
        takes.extend(self.listed().iter().map(|child| child.name.as_str()));
        takes
    }
}

/// Every SCXML element that takes a child named `name`, in table order.
pub fn taken_by(name: &str) -> Vec<&'static str> {
    content_models()
        .iter()
        .filter(|model| model.occurs(name).is_some())
        .map(|model| model.element.as_str())
        .collect()
}

/// What the document's root is, which decides whether it holds states.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    /// A statechart: its root holds at least one of its `holds_one_of`.
    Statechart,
    /// A document of another `sce:kind`, which wears the `<scxml>` root and
    /// declares no state.
    Declaration,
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
    /// The parent holds no child of this local name, and takes exactly one.
    Absent { child: String },
    /// The parent holds none of these children, and a statechart's holds at
    /// least one of them.
    NoneOf { children: Vec<String> },
}

/// A breach of an SCXML element's content model: a child it does not admit,
/// or one it lacks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OutsideContentModel {
    /// The parent's tag as written.
    pub parent: String,
    /// The child's tag as written, its prefix included when the document
    /// writes one: the record's `actual`. `None` when what breaks the model
    /// is a child the parent lacks ([`Breach::Absent`], [`Breach::NoneOf`]).
    pub child: Option<String>,
    /// 1-based row and column of the tag the record stands at: the child's,
    /// or the parent's when the child is absent.
    pub row: u32,
    pub col: u32,
    /// The local name of every child the parent takes.
    pub takes: Vec<String>,
    pub breach: Breach,
}

impl OutsideContentModel {
    /// The tag the record stands at: the child's, or the parent's.
    fn tag(&self) -> &str {
        self.child.as_deref().unwrap_or(&self.parent)
    }

    /// `local` spelled with the prefix of the tag the record stands at, so
    /// it can stand where that tag's child stands.
    pub fn spelled_as_written(&self, local: &str) -> String {
        match self.tag().split_once(':') {
            Some((prefix, _)) => format!("{prefix}:{local}"),
            None => local.to_string(),
        }
    }

    /// What one record says: the child, its parent, what the parent takes,
    /// and how the child breaks it.
    pub fn message(&self) -> String {
        let parent = &self.parent;
        let child = self.child.as_deref().unwrap_or_default();
        let local = child.split_once(':').map_or(child, |(_, local)| local);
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
            Breach::Absent { child: absent } => format!(
                "<{parent}> holds no <{}>, and it takes exactly one",
                self.spelled_as_written(absent)
            ),
            Breach::NoneOf { children } => {
                let spelled: Vec<String> = children
                    .iter()
                    .map(|name| self.spelled_as_written(name))
                    .collect();
                format!(
                    "<{parent}> holds no {}, and a statechart's <{parent}> holds at least one of them",
                    tags_listed(&spelled)
                )
            }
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

/// The breaches of the content model at and below `root`, in document order,
/// for a document whose root plays `role`. Nothing is found under a root
/// outside the SCXML namespace.
pub fn outside_content_model(root: &Node, role: Role) -> Vec<OutsideContentModel> {
    let mut out = Vec::new();
    if is_scxml(root) {
        collect(root, role, &mut out);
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

/// The record of `breach` under `parent`, standing at `child`'s tag, or at
/// the parent's when the breach is a child it lacks.
fn record<'a, 'input>(
    parent: &Node<'a, 'input>,
    child: Option<&Node<'a, 'input>>,
    model: &ContentModel,
    breach: Breach,
) -> OutsideContentModel {
    let at = child.unwrap_or(parent);
    let (written, start) = tag_as_written(at);
    let pos = at.document().place_at(start);
    OutsideContentModel {
        parent: tag_as_written(parent).0.to_string(),
        child: child.map(|_| written.to_string()),
        row: pos.row,
        col: pos.col,
        takes: model.takes().into_iter().map(String::from).collect(),
        breach,
    }
}

fn collect(node: &Node, role: Role, out: &mut Vec<OutsideContentModel>) {
    let Some(model) = content_model(node.tag_name().name()) else {
        // An element the namespace does not define: its parent refuses it,
        // and what it holds means nothing.
        return;
    };
    if matches!(model.children, Children::Value) {
        return;
    }
    let children: Vec<Node> = node.children().filter(is_scxml).collect();
    let names: Vec<&str> = children
        .iter()
        .map(|child| child.tag_name().name())
        .collect();

    // What the element lacks, at its own tag, before what it holds: the
    // records stay in the order their tags are written.
    for listed in model.listed() {
        if listed.occurs == Occurs::Once && !names.contains(&listed.name.as_str()) {
            let absent = Breach::Absent {
                child: listed.name.clone(),
            };
            out.push(record(node, None, model, absent));
        }
    }
    if role == Role::Statechart
        && !model.holds_one_of.is_empty()
        && !model
            .holds_one_of
            .iter()
            .any(|name| names.contains(&name.as_str()))
    {
        let none_of = Breach::NoneOf {
            children: model.holds_one_of.clone(),
        };
        out.push(record(node, None, model, none_of));
    }

    let mut seen: Vec<&str> = Vec::new();
    for child in &children {
        let name = child.tag_name().name();
        if let Some(breach) = breach(model, name, &seen) {
            out.push(record(node, Some(child), model, breach));
        }
        seen.push(name);
        collect(child, role, out);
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
    let excluded = model.exclusive.iter().find_map(|(a, b)| {
        if a == name && seen.contains(&b.as_str()) {
            Some(b)
        } else if b == name && seen.contains(&a.as_str()) {
            Some(a)
        } else {
            None
        }
    });
    if let Some(sibling) = excluded {
        return Some(Breach::Excludes {
            sibling: sibling.clone(),
        });
    }
    model
        .before
        .iter()
        .find(|(earlier, later)| earlier == name && seen.contains(&later.as_str()))
        .map(|(_, later)| Breach::After {
            sibling: later.clone(),
        })
}

/// Refuse the document when any SCXML element holds a child its content
/// model does not admit, or lacks one it requires. One refusal for the whole
/// list: each fans out to a diagnostic of its own, at its tag.
pub(crate) fn refuse_outside_content_model(
    root: &Node,
    doc_name: &str,
    role: Role,
) -> Result<(), Located<ForgeError>> {
    let outside = outside_content_model(root, role);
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
        let document = crate::nesting::document(&text).unwrap();
        outside_content_model(&document.root_element(), Role::Statechart)
    }

    fn strings(names: &[&str]) -> Vec<String> {
        names.iter().map(|name| name.to_string()).collect()
    }

    fn breaches(found: &[OutsideContentModel]) -> Vec<(Option<&str>, &Breach)> {
        found
            .iter()
            .map(|f| (f.child.as_deref(), &f.breach))
            .collect()
    }

    #[test]
    fn the_table_reads_whole_from_the_file_both_engines_read() {
        let elements: Vec<&str> = content_models()
            .iter()
            .map(|model| model.element.as_str())
            .collect();
        assert_eq!(
            elements,
            vec![
                "scxml",
                "state",
                "parallel",
                "transition",
                "initial",
                "final",
                "onentry",
                "onexit",
                "history",
                "raise",
                "if",
                "elseif",
                "else",
                "foreach",
                "log",
                "datamodel",
                "data",
                "assign",
                "donedata",
                "content",
                "param",
                "script",
                "send",
                "cancel",
                "invoke",
                "finalize",
            ]
        );
        assert_eq!(
            executable_content(),
            strings(&["raise", "if", "foreach", "log", "assign", "script", "send", "cancel"])
        );
    }

    #[test]
    fn a_transition_under_the_root_is_found_at_its_tag_with_where_it_belongs() {
        let text = "<scxml xmlns=\"http://www.w3.org/2005/07/scxml\" initial=\"a\">\n  \
                    <transition event=\"go\"><assign location=\"n\" expr=\"n + 1\"/></transition>\n  \
                    <state id=\"a\"/>\n</scxml>";
        let document = crate::nesting::document(text).unwrap();
        let found = outside_content_model(&document.root_element(), Role::Statechart);
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!(
            (found[0].parent.as_str(), found[0].child.as_deref()),
            ("scxml", Some("transition"))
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
        assert_eq!(
            breaches(&found),
            vec![
                (Some("datamodel"), &Breach::Repeated),
                (Some("transition"), &Breach::Repeated)
            ]
        );
    }

    #[test]
    fn an_initial_and_a_history_with_no_transition_are_refused_at_their_own_tags() {
        let text = format!(
            "<scxml xmlns=\"{NS}\" version=\"1.0\">\n<state id=\"a\">\n  <initial/>\n  \
             <state id=\"b\"/>\n  <history id=\"h\">\n  </history>\n</state>\n</scxml>"
        );
        let document = crate::nesting::document(&text).unwrap();
        let found = outside_content_model(&document.root_element(), Role::Statechart);
        let absent = Breach::Absent {
            child: "transition".into(),
        };
        assert_eq!(breaches(&found), vec![(None, &absent), (None, &absent)]);
        let at: Vec<(&str, u32, u32)> = found
            .iter()
            .map(|f| (f.parent.as_str(), f.row, f.col))
            .collect();
        assert_eq!(at, vec![("initial", 3, 4), ("history", 5, 4)]);
        assert_eq!(
            found[0].message(),
            "<initial> holds no <transition>, and it takes exactly one"
        );
    }

    #[test]
    fn a_statechart_root_with_no_state_is_refused_and_a_declaration_root_is_not() {
        let text = format!("<scxml xmlns=\"{NS}\" version=\"1.0\"><datamodel/></scxml>");
        let document = crate::nesting::document(&text).unwrap();
        let root = document.root_element();
        let found = outside_content_model(&root, Role::Statechart);
        let none_of = Breach::NoneOf {
            children: strings(&["state", "parallel", "final"]),
        };
        assert_eq!(breaches(&found), vec![(None, &none_of)]);
        assert_eq!(
            (found[0].parent.as_str(), found[0].row, found[0].col),
            ("scxml", 1, 2)
        );
        assert_eq!(
            found[0].message(),
            "<scxml> holds no <state>, <parallel> or <final>, and a statechart's <scxml> \
             holds at least one of them"
        );
        assert_eq!(outside_content_model(&root, Role::Declaration), Vec::new());
    }

    #[test]
    fn a_root_holding_only_a_final_holds_a_state() {
        assert_eq!(outside(r#"<final id="f"/>"#), Vec::new());
        assert_eq!(outside(r#"<parallel id="p"/>"#), Vec::new());
    }

    #[test]
    fn content_beside_param_and_an_elseif_after_the_else_are_refused() {
        let found = outside(
            r#"<state id="a"><onentry>
                 <send event="e"><content>x</content><param name="p" expr="1"/></send>
                 <if cond="true"><else/><elseif cond="false"/></if>
               </onentry></state>"#,
        );
        assert_eq!(
            breaches(&found),
            vec![
                (
                    Some("param"),
                    &Breach::Excludes {
                        sibling: "content".into()
                    }
                ),
                (
                    Some("elseif"),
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
        assert_eq!(found[0].child.as_deref(), Some("kt"));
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
                   <state id="c"><initial><transition target="c1"/></initial><state id="c1"/><onentry><foreach array="d" item="i"/></onentry></state>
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
                r#"<datamodel><data id="d"><state/><anything/><initial/></data></datamodel>
                   <state id="a">
                     <sce:provenance doc="x"/>
                     <onentry>
                       <foreign xmlns="urn:other"><state/><initial/></foreign>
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
            r#"<s:scxml xmlns:s="{NS}"><s:state id="a"><s:trnsition event="e"/><s:initial/></s:state></s:scxml>"#
        );
        let document = crate::nesting::document(&text).unwrap();
        let found = outside_content_model(&document.root_element(), Role::Statechart);
        assert_eq!(found.len(), 2, "{found:?}");
        assert_eq!(
            (found[0].parent.as_str(), found[0].child.as_deref()),
            ("s:state", Some("s:trnsition"))
        );
        assert_eq!(found[0].spelled_as_written("transition"), "s:transition");
        assert!(
            found[0].message().contains("did you mean <s:transition>"),
            "{}",
            found[0].message()
        );
        // The absent child is spelled with the prefix of the element that
        // lacks it, where it would be written.
        assert_eq!(
            found[1].message(),
            "<s:initial> holds no <s:transition>, and it takes exactly one"
        );
    }

    #[test]
    fn every_child_the_table_names_is_an_element_the_table_defines_or_an_extension() {
        for model in content_models() {
            for child in model.listed() {
                assert!(
                    content_model(&child.name).is_some() || child.origin == Origin::Sce,
                    "<{}> takes <{}>, which the table does not define",
                    model.element,
                    child.name
                );
            }
            for (a, b) in model.exclusive.iter().chain(&model.before) {
                assert!(
                    model.occurs(a).is_some() && model.occurs(b).is_some(),
                    "<{}> pairs <{a}> with <{b}>, and takes not both",
                    model.element
                );
            }
            for name in &model.holds_one_of {
                assert!(
                    model.occurs(name).is_some(),
                    "<{}> holds one of <{name}>, which it does not take",
                    model.element
                );
            }
        }
        for name in executable_content() {
            assert!(content_model(name).is_some(), "<{name}>");
        }
    }

    #[test]
    fn only_the_root_states_a_minimum_of_one_among_several() {
        let holding: Vec<(&str, &[String])> = content_models()
            .iter()
            .filter(|model| !model.holds_one_of.is_empty())
            .map(|model| (model.element.as_str(), model.holds_one_of.as_slice()))
            .collect();
        let root = strings(&["state", "parallel", "final"]);
        assert_eq!(holding, vec![("scxml", root.as_slice())]);
    }
}
