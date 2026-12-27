// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A JSON text as the list of its values, and that list as the text again: the
//! two directions of `sce:std/json/json_node.scxml` (docs/adr/0238, "Decided
//! while building step 8", item 3).
//!
//! A document reads a JSON text no schema describes - its names are no
//! identifiers, or are given at run time - as a bounded list of typed rows, each
//! a value with its path from the root, a container before what it holds. The
//! host that takes such a text in hands the document this list, and writes the
//! text of the list the document answers.
//!
//! The two are one bijection up to white space and the spelling of an escape:
//! what [`read`] answers [`write()`] writes back to a text of the same value, and
//! every list [`write()`] takes is the one [`read`] answers for the text it wrote.
//! So [`write()`] refuses a list that is no text's, rather than guess what it was
//! to say.
//!
//! `std` only, like the reader and the writer of [`crate::json`] it stands on.

#![cfg(feature = "std")]

use core::fmt;
use std::collections::BTreeSet;

use crate::json::{self, JsonError, Value};

/// The most containers a text nests here. A `path` of the library's record holds
/// as many steps, so every value of such a text has one.
pub const MAX_DEPTH: usize = 16;

/// The kind of one value: the enum `sce:std/json/json_kind.scxml` declares.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NodeKind {
    /// An object; its members are the nodes under its path.
    Object,
    /// An array; its items are the nodes under its path.
    List,
    /// A string, its escapes read.
    Text,
    /// A number, as it was written.
    Number,
    /// `true` or `false`.
    Boolean,
    /// `null`.
    Null,
}

impl NodeKind {
    /// Every kind, in the order of its number.
    pub const ALL: [NodeKind; 6] = [
        NodeKind::Object,
        NodeKind::List,
        NodeKind::Text,
        NodeKind::Number,
        NodeKind::Boolean,
        NodeKind::Null,
    ];

    /// The name the library's enum declares for it, which is how an event's data
    /// carries a value of an enum.
    pub fn name(self) -> &'static str {
        match self {
            NodeKind::Object => "object",
            NodeKind::List => "list",
            NodeKind::Text => "text",
            NodeKind::Number => "number",
            NodeKind::Boolean => "boolean",
            NodeKind::Null => "json_null",
        }
    }

    /// The kind declared as `name`.
    pub fn from_name(name: &str) -> Option<NodeKind> {
        Self::ALL.into_iter().find(|kind| kind.name() == name)
    }
}

/// One value of a JSON text: `sce:std/json/json_node.scxml`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Node {
    /// Where it stands, from the root down: a member's name, or an item's place
    /// in decimal digits.
    pub path: Vec<String>,
    /// What it is.
    pub kind: NodeKind,
    /// A scalar's value; empty for a container and for `null`.
    pub text: String,
}

/// What a list of nodes may hold: the bounds of the library's record as the
/// build of the machine that takes the list set them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Bounds {
    /// The most nodes of the list.
    pub nodes: usize,
    /// The most bytes of one step of a path (`json_name`).
    pub name: usize,
    /// The most bytes of a scalar's text (`json_text`).
    pub text: usize,
}

/// Why a text has no list of nodes. The enum `sce:std/json/json_read.scxml`
/// declares these beside `none` and `complete`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unread {
    /// The text is not one JSON value, or holds an object that gives a name
    /// twice or the character U+0000.
    Malformed,
    /// It nests more than [`MAX_DEPTH`] containers.
    TooDeep,
    /// It has more values, or a longer name or scalar, than [`Bounds`] holds.
    TooLarge,
}

impl Unread {
    /// Every reason, in the order of its number.
    pub const ALL: [Unread; 3] = [Unread::Malformed, Unread::TooDeep, Unread::TooLarge];

    /// The name the library's enum declares for it.
    pub fn name(self) -> &'static str {
        match self {
            Unread::Malformed => "malformed",
            Unread::TooDeep => "too_deep",
            Unread::TooLarge => "too_large",
        }
    }
}

/// The name `sce:std/json/json_read.scxml` declares for a request without a
/// text, which has no list of nodes and is no [`Unread`] either.
pub const READ_NONE: &str = "none";

/// The name `sce:std/json/json_read.scxml` declares for a text whose nodes the
/// list holds.
pub const READ_COMPLETE: &str = "complete";

/// Why a list of nodes is no text's.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NoText {
    /// The place in the list of the node at fault, from 0.
    pub at: usize,
    /// What is wrong with it.
    pub reason: &'static str,
}

impl fmt::Display for NoText {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "node {}: {}", self.at, self.reason)
    }
}

/// The nodes of `text`, or why it has none within `bounds`. The reading ends
/// where it passes a bound, so a text costs what its bounds allow and not what
/// its length would.
pub fn read(text: &str, bounds: &Bounds) -> Result<Vec<Node>, Unread> {
    let value = json::parse_within(text, MAX_DEPTH, bounds.nodes).map_err(|error| match error {
        JsonError::Malformed(_) | JsonError::Trailing => Unread::Malformed,
        JsonError::TooDeep { .. } => Unread::TooDeep,
        JsonError::TooMany { .. } => Unread::TooLarge,
    })?;
    let mut nodes = Vec::new();
    list(value, &mut Vec::new(), bounds, &mut nodes)?;
    Ok(nodes)
}

/// `value`, which stands at `path`, and what it holds, appended to `nodes`.
fn list(
    value: Value,
    path: &mut Vec<String>,
    bounds: &Bounds,
    nodes: &mut Vec<Node>,
) -> Result<(), Unread> {
    let mut node = |kind: NodeKind, text: String| {
        nodes.push(Node {
            path: path.clone(),
            kind,
            text,
        });
    };
    match value {
        Value::Null => node(NodeKind::Null, String::new()),
        Value::Bool(truth) => node(NodeKind::Boolean, truth.to_string()),
        Value::Number(spelling) => node(NodeKind::Number, within(spelling, bounds.text)?),
        Value::Text(text) => node(NodeKind::Text, within(text, bounds.text)?),
        Value::Array(items) => {
            node(NodeKind::List, String::new());
            for (place, item) in items.into_iter().enumerate() {
                path.push(within(place.to_string(), bounds.name)?);
                list(item, path, bounds, nodes)?;
                path.pop();
            }
        }
        Value::Object(members) => {
            node(NodeKind::Object, String::new());
            for (name, member) in members {
                path.push(within(name, bounds.name)?);
                list(member, path, bounds, nodes)?;
                path.pop();
            }
        }
    }
    Ok(())
}

/// `text` as a text of SCE of at most `bound` bytes.
fn within(text: String, bound: usize) -> Result<String, Unread> {
    if text.contains('\0') {
        return Err(Unread::Malformed);
    }
    if text.len() > bound {
        return Err(Unread::TooLarge);
    }
    Ok(text)
}

/// The JSON text `nodes` are the values of: `None` for an empty list, which is
/// no text, and the first node at fault where the list is none's.
pub fn write(nodes: &[Node]) -> Result<Option<String>, NoText> {
    let Some(root) = nodes.first() else {
        return Ok(None);
    };
    if !root.path.is_empty() {
        return Err(NoText {
            at: 0,
            reason: "the first node is the root, whose path is empty",
        });
    }
    let mut next = 0;
    let value = value_at(nodes, &mut next)?;
    if next < nodes.len() {
        return Err(NoText {
            at: next,
            reason: "its path is under no container that is open",
        });
    }
    Ok(Some(json::write(&value)))
}

/// The value of the node at `next`, with what the nodes after it put under it;
/// `next` is then the first node that stands elsewhere.
fn value_at(nodes: &[Node], next: &mut usize) -> Result<Value, NoText> {
    let at = *next;
    let node = &nodes[at];
    let fault = |reason: &'static str| Err(NoText { at, reason });
    *next += 1;
    match node.kind {
        NodeKind::Object | NodeKind::List if node.path.len() >= MAX_DEPTH => {
            fault("it nests deeper than a text here does")
        }
        NodeKind::Object | NodeKind::List | NodeKind::Null if !node.text.is_empty() => {
            fault("a container or a null has no text")
        }
        NodeKind::Object => {
            let mut members = Vec::new();
            let mut names = BTreeSet::new();
            while let Some(name) = step_under(node, nodes.get(*next)) {
                if !names.insert(name) {
                    return Err(NoText {
                        at: *next,
                        reason: "its name was given in this object already",
                    });
                }
                members.push((name.to_string(), value_at(nodes, next)?));
            }
            Ok(Value::Object(members))
        }
        NodeKind::List => {
            let mut items = Vec::new();
            while let Some(place) = step_under(node, nodes.get(*next)) {
                if place != items.len().to_string() {
                    return Err(NoText {
                        at: *next,
                        reason: "its place is not the next one of its list",
                    });
                }
                items.push(value_at(nodes, next)?);
            }
            Ok(Value::Array(items))
        }
        NodeKind::Text => Ok(Value::Text(node.text.clone())),
        NodeKind::Number => match json::parse(&node.text) {
            Ok(Value::Number(spelling)) if spelling == node.text => Ok(Value::Number(spelling)),
            _ => fault("its text is no JSON number"),
        },
        NodeKind::Boolean => match node.text.as_str() {
            "true" => Ok(Value::Bool(true)),
            "false" => Ok(Value::Bool(false)),
            _ => fault("its text is neither true nor false"),
        },
        NodeKind::Null => Ok(Value::Null),
    }
}

/// The last step of `node`'s path where it stands right under `container`.
fn step_under<'a>(container: &Node, node: Option<&'a Node>) -> Option<&'a str> {
    let (step, above) = node?.path.split_last()?;
    (above == container.path.as_slice()).then_some(step.as_str())
}

/// `nodes` as an event's data carries a list of the library's record: each with
/// the fields the record declares, in its order.
pub fn to_data(nodes: Vec<Node>) -> Value {
    Value::Array(
        nodes
            .into_iter()
            .map(|node| {
                Value::Object(vec![
                    (
                        "path".to_string(),
                        Value::Array(node.path.into_iter().map(Value::Text).collect()),
                    ),
                    (
                        "kind".to_string(),
                        Value::Text(node.kind.name().to_string()),
                    ),
                    ("text".to_string(), Value::Text(node.text)),
                ])
            })
            .collect(),
    )
}

/// The nodes a list of the library's record holds in an event's data.
pub fn from_data(data: &Value) -> Result<Vec<Node>, NoText> {
    let Value::Array(items) = data else {
        return Err(NoText {
            at: 0,
            reason: "the nodes are no list",
        });
    };
    items
        .iter()
        .enumerate()
        .map(|(at, item)| {
            node_of(item).ok_or(NoText {
                at,
                reason: "it is no node of the library's record",
            })
        })
        .collect()
}

/// The node `item` is, or `None` where it is not one.
fn node_of(item: &Value) -> Option<Node> {
    let text_of = |value: &Value| match value {
        Value::Text(text) => Some(text.clone()),
        _ => None,
    };
    let Value::Array(steps) = item.member("path")? else {
        return None;
    };
    Some(Node {
        path: steps.iter().map(text_of).collect::<Option<_>>()?,
        kind: NodeKind::from_name(&text_of(item.member("kind")?)?)?,
        text: text_of(item.member("text")?)?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const BOUNDS: Bounds = Bounds {
        nodes: 64,
        name: 16,
        text: 32,
    };

    /// A node of `path`, its steps divided by `/`, the root's the empty text.
    fn node(path: &str, kind: NodeKind, text: &str) -> Node {
        Node {
            path: path
                .split('/')
                .filter(|step| !step.is_empty())
                .map(str::to_string)
                .collect(),
            kind,
            text: text.to_string(),
        }
    }

    /// The text of the library's document `file`.
    fn library(file: &str) -> String {
        let path = format!("{}/../../../stdlib/json/{file}", env!("CARGO_MANIFEST_DIR"));
        std::fs::read_to_string(&path).expect("a document of the library")
    }

    /// The names of the variants a library enumeration declares, in the order
    /// of their numbers, which begin at 0.
    fn declared(file: &str) -> Vec<String> {
        library(file)
            .split("<sce:variant name=\"")
            .skip(1)
            .enumerate()
            .map(|(number, rest)| {
                let (name, rest) = rest.split_once('"').expect("a closed name");
                assert!(
                    rest.starts_with(&format!(" value=\"{number}\"")),
                    "{file}: {name} is not number {number}"
                );
                name.to_string()
            })
            .collect()
    }

    /// The names an event's data carries are the ones the library declares.
    /// Red if a variant is added, renamed or renumbered on one side alone.
    #[test]
    fn the_names_are_those_the_library_declares() {
        assert_eq!(
            declared("json_kind.scxml"),
            NodeKind::ALL.map(NodeKind::name)
        );
        for kind in NodeKind::ALL {
            assert_eq!(NodeKind::from_name(kind.name()), Some(kind));
        }
        let mut read = vec![READ_NONE, READ_COMPLETE];
        read.extend(Unread::ALL.map(Unread::name));
        assert_eq!(declared("json_read.scxml"), read);
    }

    /// A node's data holds the fields the library's record declares, in the
    /// order it declares them, as the data of every record does. Red if a field
    /// is added, renamed or moved on one side alone.
    #[test]
    fn the_fields_of_a_node_are_those_the_library_declares() {
        let document = library("json_node.scxml");
        let fields: Vec<&str> = document
            .split("<data id=\"")
            .skip(1)
            .map(|rest| rest.split_once('"').expect("a closed name").0)
            .collect();
        let Value::Array(items) = to_data(vec![node("a", NodeKind::Text, "x")]) else {
            panic!("a list of nodes");
        };
        let [Value::Object(members)] = items.as_slice() else {
            panic!("the one node: {items:?}");
        };
        let written: Vec<&str> = members.iter().map(|(name, _)| name.as_str()).collect();
        assert_eq!(written, fields);
    }

    /// A container stands before what it holds, a member by its name as it is
    /// written, an item by its place, and a number keeps its spelling.
    #[test]
    fn a_text_is_the_list_of_its_values_each_with_its_path() {
        let text = r#" {"urn:x:User": {"$ref": "a\/b"}, "emails": [{"primary": true}, 1.50],
                        "": null, "0": []} "#;
        let expected = vec![
            node("", NodeKind::Object, ""),
            node("urn:x:User", NodeKind::Object, ""),
            node("urn:x:User/$ref", NodeKind::Text, "a/b"),
            node("emails", NodeKind::List, ""),
            node("emails/0", NodeKind::Object, ""),
            node("emails/0/primary", NodeKind::Boolean, "true"),
            node("emails/1", NodeKind::Number, "1.50"),
            Node {
                path: vec![String::new()],
                kind: NodeKind::Null,
                text: String::new(),
            },
            node("0", NodeKind::List, ""),
        ];
        assert_eq!(read(text, &BOUNDS), Ok(expected));
    }

    /// The two directions undo each other, through an event's data too: the text
    /// is the compact one of the same value, and the list is the same list.
    #[test]
    fn a_text_read_is_written_back_and_a_list_written_is_read_back() {
        for text in [
            "null",
            "-0.5e+3",
            r#""""#,
            r#""\u0001 \" \\ é""#,
            "[]",
            "{}",
            r#"{"":{"":[[],{}]},"a":[0,[1,[2]],"3"],"b":false}"#,
        ] {
            let nodes = read(text, &BOUNDS).expect(text);
            assert_eq!(from_data(&to_data(nodes.clone())), Ok(nodes.clone()));
            let written = write(&nodes).expect(text).expect("a text");
            assert_eq!(json::parse(&written), json::parse(text), "{text}");
            assert_eq!(read(&written, &BOUNDS), Ok(nodes), "{text}");
        }
        assert_eq!(write(&[]), Ok(None), "no value is no text");
    }

    /// Every way a text has no list, each told by its own name, and each bound
    /// kept at itself.
    #[test]
    fn a_text_without_a_list_says_why() {
        let deep = |depth: usize| "[".repeat(depth) + &"]".repeat(depth);
        assert_eq!(read(&deep(MAX_DEPTH), &BOUNDS).map(|n| n.len()), Ok(16));
        assert_eq!(read(&deep(MAX_DEPTH + 1), &BOUNDS), Err(Unread::TooDeep));

        for text in [
            "",
            " ",
            "{",
            "1 2",
            r#"{"a":1,"a":2}"#,
            r#""\u0000""#,
            r#"{"\u0000":1}"#,
        ] {
            assert_eq!(read(text, &BOUNDS), Err(Unread::Malformed), "{text:?}");
        }

        let many = |count: usize| format!("[{}]", vec!["1"; count].join(","));
        assert_eq!(read(&many(63), &BOUNDS).map(|n| n.len()), Ok(64));
        assert_eq!(read(&many(64), &BOUNDS), Err(Unread::TooLarge));

        let text = |length: usize| format!("\"{}\"", "x".repeat(length));
        assert!(read(&text(32), &BOUNDS).is_ok());
        assert_eq!(read(&text(33), &BOUNDS), Err(Unread::TooLarge));
        assert_eq!(read(&"1".repeat(33), &BOUNDS), Err(Unread::TooLarge));

        let name = |length: usize| format!("{{\"{}\":1}}", "x".repeat(length));
        assert!(read(&name(16), &BOUNDS).is_ok());
        assert_eq!(read(&name(17), &BOUNDS), Err(Unread::TooLarge));
    }

    /// A list that is no text's is refused at the node at fault, and never
    /// written as the text of another list.
    #[test]
    fn a_list_that_is_no_texts_is_refused_at_its_node() {
        use NodeKind::{Boolean, List, Null, Number, Object, Text};
        let deepest = (0..=MAX_DEPTH)
            .map(|depth| Node {
                path: vec!["0".to_string(); depth],
                kind: List,
                text: String::new(),
            })
            .collect();
        let cases: Vec<(Vec<Node>, usize)> = vec![
            // The root is not first.
            (vec![node("a", Text, "x")], 0),
            // A second root.
            (vec![node("", Text, "x"), node("", Text, "y")], 1),
            // Under a scalar, and under a container that is not in the list.
            (vec![node("", Text, "x"), node("a", Text, "y")], 1),
            (vec![node("", Object, ""), node("a/b", Text, "y")], 1),
            // Under a container that was left.
            (
                vec![
                    node("", Object, ""),
                    node("a", Object, ""),
                    node("b", Text, "x"),
                    node("a/c", Text, "y"),
                ],
                3,
            ),
            // A name twice, a place that is not the next, a place spelled
            // otherwise.
            (
                vec![
                    node("", Object, ""),
                    node("a", Null, ""),
                    node("a", Null, ""),
                ],
                2,
            ),
            (vec![node("", List, ""), node("1", Null, "")], 1),
            (vec![node("", List, ""), node("00", Null, "")], 1),
            // A text its kind does not have.
            (vec![node("", Object, "x")], 0),
            (vec![node("", List, "x")], 0),
            (vec![node("", Null, "null")], 0),
            (vec![node("", Number, "01")], 0),
            (vec![node("", Number, " 1")], 0),
            (vec![node("", Number, "\"1\"")], 0),
            (vec![node("", Boolean, "True")], 0),
            // Deeper than a text here nests.
            (deepest, MAX_DEPTH),
        ];
        for (nodes, at) in cases {
            assert_eq!(
                write(&nodes).map_err(|refusal| refusal.at),
                Err(at),
                "{nodes:?}"
            );
        }
    }

    /// Data that is no list of the library's record is refused, not read as far
    /// as it goes.
    #[test]
    fn data_that_is_no_list_of_nodes_is_refused() {
        for (data, at) in [
            ("{}", 0),
            (r#"[{"kind":"text","path":[],"text":"x"},1]"#, 1),
            (r#"[{"kind":"date","path":[],"text":"x"}]"#, 0),
            (r#"[{"kind":"text","path":[1],"text":"x"}]"#, 0),
            (r#"[{"kind":"text","path":[]}]"#, 0),
        ] {
            let data = json::parse(data).expect("JSON");
            assert_eq!(from_data(&data).map_err(|refusal| refusal.at), Err(at));
        }
    }
}
