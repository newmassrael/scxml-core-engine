// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A document as a tree of elements, each `<xi:include>` of it replaced by
//! what it includes.
//!
//! The export expands a suite and its test components before it reads them
//! (docs/SCE_ACCEPTED_SUBSET.md §2.7), so this reader does too, on its own:
//! it is written from XInclude 1.0 and from that section, and works on the
//! elements the XML reader gives, where XInclude defines an inclusion, and
//! not on the text. An element therefore keeps the row and the file it is
//! written in ([`Row`]) through any number of inclusions.
//!
//! What is accepted is what the section accepts, and nothing beside it:
//!
//! - an include is replaced by the children of the root of the file its
//!   `href` names; the root itself is left out;
//! - the file is looked for beside the file that includes it, then, for an
//!   include of the suite, in the include directories in their order, and
//!   last in the working directory ([`super::Files::included`]);
//! - an included file may include others, [`INCLUDED`] of them one inside
//!   another at most, and none that is being read;
//! - an element of an included file that is in no namespace is in the default
//!   namespace of the place that includes it, whose text it becomes part of;
//! - `parse="text"`, an `xpointer`, an `<xi:fallback>`, a missing `href`
//!   and a file whose root holds nothing are refused by name.
//!
//! The export expands no other document: it refuses one that holds an
//! include, and this reader does. An `<sce:use>` is not read anywhere.

use super::{Files, SCE_NAMESPACE};
use crate::InputError;

/// The XInclude namespace, of `<xi:include>`.
const XINCLUDE_NAMESPACE: &str = "http://www.w3.org/2001/XInclude";

/// How many files may be included one inside another.
const INCLUDED: usize = 9;

/// How many levels deep the elements of a document may stand, its root the
/// first, once its includes are expanded (docs/SCE_ACCEPTED_SUBSET.md §3.10).
const DEEPEST: usize = 256;

/// Where an element is written: the row of its start tag, and the file, by
/// its path relative to the suite's directory, where that is not the
/// document the element is part of.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Row {
    pub line: u32,
    pub file: Option<String>,
}

impl std::fmt::Display for Row {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "row {}", self.line)?;
        match &self.file {
            Some(file) => write!(f, " of {file}"),
            None => Ok(()),
        }
    }
}

/// An attribute of an element.
#[derive(Debug)]
struct Attribute {
    namespace: Option<String>,
    name: String,
    value: String,
}

/// An element of a document, its includes expanded.
#[derive(Debug)]
pub(super) struct Element {
    namespace: Option<String>,
    name: String,
    attributes: Vec<Attribute>,
    children: Vec<Element>,
    row: Row,
}

impl Element {
    /// Its name without its namespace.
    pub(super) fn name(&self) -> &str {
        &self.name
    }

    pub(super) fn namespace(&self) -> Option<&str> {
        self.namespace.as_deref()
    }

    /// Where it is written.
    pub(super) fn row(&self) -> &Row {
        &self.row
    }

    /// Whether it is the element `local` of `namespace`.
    pub(super) fn is(&self, namespace: &str, local: &str) -> bool {
        self.namespace() == Some(namespace) && self.name == local
    }

    /// The elements it holds, in document order.
    pub(super) fn children(&self) -> impl Iterator<Item = &Element> {
        self.children.iter()
    }

    /// The value of its attribute `name` of `namespace`, as written.
    pub(super) fn attribute(&self, namespace: Option<&str>, name: &str) -> Option<&str> {
        self.attributes
            .iter()
            .find(|held| held.namespace.as_deref() == namespace && held.name == name)
            .map(|held| held.value.as_str())
    }

    /// The first element, itself or one below it, that `holds` is true of.
    pub(super) fn find(&self, holds: &impl Fn(&Element) -> bool) -> Option<&Element> {
        if holds(self) {
            return Some(self);
        }
        self.children().find_map(|child| child.find(holds))
    }
}

/// Whether a document's includes are expanded.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Expanded {
    /// A suite's, an include looked for in the include directories too.
    Searched,
    /// A test component's, which the export reads with no include directory.
    Beside,
    /// No other document's.
    Refused,
}

impl Expanded {
    /// The rule of the document whose root is `root`, by its `sce:kind`.
    fn of(root: roxmltree::Node<'_, '_>) -> Self {
        match root.attribute((SCE_NAMESPACE, "kind")).map(str::trim) {
            Some("test-suite") => Expanded::Searched,
            Some("test-component") => Expanded::Beside,
            _ => Expanded::Refused,
        }
    }
}

/// An element the generator's preprocessors replace.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Directive {
    Include,
    Use,
}

impl Directive {
    /// The directive `node` is. An `<include>` in no namespace is one: the
    /// export reads it as an `<xi:include>`.
    fn of(node: roxmltree::Node<'_, '_>) -> Option<Self> {
        let name = node.tag_name();
        match (name.namespace(), name.name()) {
            (Some(XINCLUDE_NAMESPACE) | None, "include") => Some(Directive::Include),
            (Some(SCE_NAMESPACE), "use") => Some(Directive::Use),
            _ => None,
        }
    }
}

/// The document `name`, its includes expanded: its root.
pub(super) fn read(files: &impl Files, name: &str) -> Result<Element, InputError> {
    let text = files.text(name).map_err(|error| InputError::Read {
        path: name.to_string(),
        reason: error.to_string(),
    })?;
    let xml = parsed(name, &text)?;
    let root = xml.root_element();
    let mut reader = Reader {
        files,
        document: name,
        expanded: Expanded::of(root),
        open: vec![files.identity(name)],
    };
    if let Some(directive) = Directive::of(root) {
        return Err(reader.refused(
            &Source {
                name,
                default: None,
            }
            .row(name, root),
            match directive {
                Directive::Include => "the root of a document is no <xi:include>",
                Directive::Use => "the root of a document is no <sce:use>",
            },
        ));
    }
    reader.element(
        root,
        &Source {
            name,
            default: None,
        },
        1,
    )
}

/// The XML `text` of the file `name` is.
fn parsed<'t>(name: &str, text: &'t str) -> Result<roxmltree::Document<'t>, InputError> {
    roxmltree::Document::parse(text).map_err(|error| InputError::Xml {
        document: name.to_string(),
        reason: error.to_string(),
    })
}

/// The file elements are read from.
struct Source<'s> {
    /// Its path relative to the suite's directory.
    name: &'s str,
    /// The namespace of an element of it that is in none: the default one of
    /// the place that includes the file, where it is included.
    default: Option<&'s str>,
}

impl Source<'_> {
    /// Where `node`, read as part of the document `document`, is written.
    fn row(&self, document: &str, node: roxmltree::Node<'_, '_>) -> Row {
        Row {
            line: node.document().text_pos_at(node.range().start).row,
            file: (self.name != document).then(|| self.name.to_string()),
        }
    }
}

struct Reader<'r, F> {
    files: &'r F,
    /// The document read, which every element becomes part of.
    document: &'r str,
    expanded: Expanded,
    /// The identity of each file being read, the document's first.
    open: Vec<String>,
}

impl<F: Files> Reader<'_, F> {
    /// The document is not read, for what stands on `row`.
    fn refused(&self, row: &Row, why: &str) -> InputError {
        InputError::Document {
            document: self.document.to_string(),
            reason: format!("on {row}, {why}"),
        }
    }

    /// The element `node` of `source`, `level` levels deep.
    fn element(
        &mut self,
        node: roxmltree::Node<'_, '_>,
        source: &Source<'_>,
        level: usize,
    ) -> Result<Element, InputError> {
        let row = source.row(self.document, node);
        if level > DEEPEST {
            return Err(self.refused(
                &row,
                &format!("an element stands more than {DEEPEST} levels deep"),
            ));
        }
        Ok(Element {
            namespace: node
                .tag_name()
                .namespace()
                .or(source.default)
                .map(str::to_string),
            name: node.tag_name().name().to_string(),
            attributes: node
                .attributes()
                .map(|attribute| Attribute {
                    namespace: attribute.namespace().map(str::to_string),
                    name: attribute.name().to_string(),
                    value: attribute.value().to_string(),
                })
                .collect(),
            children: self.children(node, source, level + 1)?,
            row,
        })
    }

    /// The elements `parent` of `source` holds, `level` levels deep, each
    /// include among them replaced by what it includes.
    fn children(
        &mut self,
        parent: roxmltree::Node<'_, '_>,
        source: &Source<'_>,
        level: usize,
    ) -> Result<Vec<Element>, InputError> {
        let mut held = Vec::new();
        for node in parent.children().filter(roxmltree::Node::is_element) {
            match Directive::of(node) {
                None => held.push(self.element(node, source, level)?),
                Some(Directive::Include) => held.extend(self.included(node, source, level)?),
                Some(Directive::Use) => {
                    return Err(self.refused(
                        &source.row(self.document, node),
                        "it holds an <sce:use>, which the export expands before it reads the \
                         document and this validator does not",
                    ))
                }
            }
        }
        Ok(held)
    }

    /// The elements the `<xi:include>` `node` of `source` stands for,
    /// `level` levels deep.
    fn included(
        &mut self,
        node: roxmltree::Node<'_, '_>,
        source: &Source<'_>,
        level: usize,
    ) -> Result<Vec<Element>, InputError> {
        let row = source.row(self.document, node);
        if self.expanded == Expanded::Refused {
            return Err(self.refused(
                &row,
                "it holds an <xi:include>, and the export expands one in a test-suite and in a \
                 test-component alone",
            ));
        }
        let href = self.href(node, &row)?;
        if self.open.len() > INCLUDED {
            return Err(self.refused(
                &row,
                &format!(
                    "an <xi:include> stands in the last of {INCLUDED} files included one inside \
                     another, which is the most that are read"
                ),
            ));
        }
        let found = self
            .files
            .included(source.name, href, self.expanded == Expanded::Searched)
            .map_err(|error| {
                self.refused(
                    &row,
                    &format!("the file '{href}' of an <xi:include> cannot be read: {error}"),
                )
            })?;
        let identity = self.files.identity(&found.name);
        if self.open.contains(&identity) {
            return Err(self.refused(
                &row,
                &format!("an <xi:include> includes '{href}', which includes it"),
            ));
        }
        let xml = parsed(&found.name, &found.text)?;
        let root = xml.root_element();
        // XML's white space, which Unicode's is more than.
        let blank = |text: &str| text.chars().all(|c| matches!(c, ' ' | '\t' | '\r' | '\n'));
        let holds = |child: roxmltree::Node<'_, '_>| {
            child.is_element() || (child.is_text() && !child.text().map_or(true, blank))
        };
        if !root.children().any(holds) {
            return Err(self.refused(
                &row,
                &format!(
                    "an <xi:include> includes the children of the root of '{href}', <{}>, which \
                     holds none",
                    root.tag_name().name()
                ),
            ));
        }
        self.open.push(identity);
        let held = self.children(
            root,
            &Source {
                name: &found.name,
                default: node.default_namespace().or(source.default),
            },
            level,
        );
        self.open.pop();
        held
    }

    /// The `href` of the `<xi:include>` `node`, written on `row`, where it
    /// writes nothing beside it that the subset does not accept.
    fn href<'n>(&self, node: roxmltree::Node<'n, '_>, row: &Row) -> Result<&'n str, InputError> {
        if let Some(parse) = node.attribute("parse").filter(|parse| *parse != "xml") {
            return Err(self.refused(
                row,
                &format!("an <xi:include> has parse=\"{parse}\", and only XML is included"),
            ));
        }
        if node.attribute("xpointer").is_some() {
            return Err(self.refused(
                row,
                "an <xi:include> has an xpointer, and only a whole file is included",
            ));
        }
        let within = node.children().find(|child| {
            child.is_element()
                && matches!(
                    child.tag_name().namespace(),
                    Some(XINCLUDE_NAMESPACE) | None
                )
                && matches!(child.tag_name().name(), "fallback" | "include")
        });
        if let Some(within) = within {
            return Err(self.refused(
                row,
                &format!(
                    "an <xi:include> holds an <xi:{}>, which is not read",
                    within.tag_name().name()
                ),
            ));
        }
        node.attribute("href")
            .filter(|href| !href.is_empty())
            .ok_or_else(|| self.refused(row, "an <xi:include> has no href"))
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::Memory;
    use super::*;
    use std::collections::BTreeMap;

    /// A component whose root holds `held`.
    fn component(held: &str) -> String {
        format!(
            "<scxml xmlns=\"http://www.w3.org/2005/07/scxml\" xmlns:sce=\"{SCE_NAMESPACE}\"\n\
             xmlns:xi=\"{XINCLUDE_NAMESPACE}\" sce:kind=\"test-component\">\n{held}\n</scxml>"
        )
    }

    fn tree(files: &[(&'static str, String)]) -> Result<Element, InputError> {
        read(
            &Memory(files.iter().cloned().collect::<BTreeMap<_, _>>()),
            "c.scxml",
        )
    }

    /// `levels` states one inside another.
    fn nested(levels: usize) -> String {
        format!("{}{}", "<state>".repeat(levels), "</state>".repeat(levels))
    }

    /// The children of an included root take the place of the include, among
    /// what stands around it, each with the row and the file it is written
    /// in; one in no namespace takes the default one of the place.
    #[test]
    fn an_include_is_replaced_by_the_children_of_the_root_it_names() {
        let root = tree(&[
            (
                "c.scxml",
                component("<state id=\"a\"/>\n<xi:include href=\"p/x.xml\"/>\n<state id=\"d\"/>"),
            ),
            (
                "p/x.xml",
                "<f xmlns:xi=\"http://www.w3.org/2001/XInclude\"><state id=\"b\"/>\n\
                 <xi:include href=\"y.xml\"/></f>"
                    .to_string(),
            ),
            ("p/y.xml", "<f>\n\n<state id=\"c\"/></f>".to_string()),
        ])
        .expect("a tree");
        let held: Vec<(Option<&str>, String)> = root
            .children()
            .map(|child| {
                assert!(child.is("http://www.w3.org/2005/07/scxml", "state"));
                (child.attribute(None, "id"), child.row().to_string())
            })
            .collect();
        let written = |id, row: &str| (Some(id), row.to_string());
        assert_eq!(
            held,
            [
                written("a", "row 3"),
                written("b", "row 1 of p/x.xml"),
                written("c", "row 3 of p/y.xml"),
                written("d", "row 5"),
            ]
        );
    }

    /// The levels are those of the document once expanded: 256 are read, the
    /// root the first, and one more is refused, whichever file it is in.
    #[test]
    fn the_levels_of_a_document_are_counted_with_its_includes() {
        let include = "<xi:include href=\"x.xml\"/>";
        let part = |levels| ("x.xml", format!("<f>{}</f>", nested(levels)));
        for (held, levels) in [(nested(255), 1), (include.to_string(), 255)] {
            assert!(tree(&[("c.scxml", component(&held)), part(levels)]).is_ok());
        }
        for (held, levels, row) in [
            (nested(256), 1, "on row 3,"),
            (include.to_string(), 256, "on row 1 of x.xml,"),
        ] {
            let refused = tree(&[("c.scxml", component(&held)), part(levels)])
                .expect_err("one level too many")
                .to_string();
            assert!(
                refused.contains(row) && refused.contains("more than 256 levels deep"),
                "{refused}"
            );
        }
    }
}
