// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The sizes, the depth and the JSON Schema of a value of a member of an
//! inductive document (docs/adr/0164, D4): `J`, `C` and `depth` of
//! `union:U[B]` and `record:R[B, depth D]` are the largest over the terms of
//! at most `B` nodes and `D` levels, computed by the build over the node
//! count.
//!
//! The build's answers are held to the terms themselves: every term of at most
//! seven nodes of the inductive documents under
//! `sce-build/tests/fixtures/inductive/` (a self-recursive record of a list of
//! children, a self-recursive record of an optional child, a recursive union
//! with lists of children, and members recursing through each other) is
//! enumerated here from a reading of each document written beside it, each
//! written at its largest leaves as JSON by `serde_json` and as CBOR by a writer
//! of this file, and the largest of them is the answer, for every node bound up
//! to seven and every depth bound. Where CBOR's heads widen, at a list of 24
//! elements and of 256, and past 255 nodes and levels, the answers are held to
//! closed forms. The JSON Schema of a use is a `$ref` to its member's
//! definition with its bounds beside it, and every term of at most five nodes
//! is valid against it.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use sce_build::forge::import_source::type_scope;
use sce_build::forge::inductive;
use sce_build::forge::model::ParsedForge;
use sce_build::forge::parser::parse_forge_with_imports;
use sce_build::forge::value_type::{
    cbor_max_len, codec_cbor_max_len, container_depth, gbnf_of, json_max_len, json_schema_of,
    Bound, GbnfRules, GrammarError, Keyword, MemberSort, SchemaDefs, SizeError, TypeOf, TypeScope,
    ValueType,
};
use sce_build::DocumentLabel;
use serde_json::Value;

const HOLDER: &str = "sized_holder.scxml";

fn fixture_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/inductive")
}

/// The fixture `name`, parsed as a forge document under its own stem.
fn parse_fixture(name: &str) -> ParsedForge {
    let text = std::fs::read_to_string(fixture_dir().join(name)).expect("the fixture reads");
    let label = DocumentLabel {
        identifier: name.trim_end_matches(".scxml"),
        diagnostic_label: name,
    };
    parse_forge_with_imports(&text, label)
        .unwrap_or_else(|e| panic!("{name} parses: {e:?}"))
        .expect("a forge document")
}

/// The scope of the event schema that imports a member of each inductive
/// fixture, every use of which the build accepts.
fn scope() -> TypeScope {
    let parsed = parse_fixture(HOLDER);
    inductive::check(&parsed, &fixture_dir(), HOLDER)
        .unwrap_or_else(|e| panic!("the holder is accepted: {e:?}"));
    type_scope(&parsed.imports, &fixture_dir())
}

/// `record:<alias>[nodes]` or `union:<alias>[nodes, depth D]`.
fn use_of(sort: MemberSort, alias: &str, nodes: u32, depth: Option<u32>) -> ValueType {
    TypeOf::Inductive {
        sort,
        alias: alias.to_string(),
        nodes: Box::new(Bound::of(nodes)),
        depth: depth.map(|depth| Box::new(Bound::of(depth))),
    }
}

// ── A reading of each fixture ───────────────────────────────────────────────

/// A value of a field that holds no member, written at its largest.
#[derive(Debug, Clone, Copy)]
enum Leaf {
    /// `uint8`: 255.
    Uint8,
    /// `int64`: the least, whose text and whose CBOR head are the longest.
    Int64,
    /// `string[16]`: sixteen U+0001, each six bytes of JSON.
    Text16,
}

/// A field of a member's node.
#[derive(Debug, Clone, Copy)]
enum Slot {
    Leaf(Leaf),
    /// A member, always present.
    Child(usize),
    /// `optional<member>`.
    Optional(usize),
    /// `list<member>[min..max]`.
    List {
        member: usize,
        min: usize,
        max: usize,
    },
    /// `list<optional<member>>[max]`.
    ListOfOptional {
        member: usize,
        max: usize,
    },
}

type Fields = &'static [(&'static str, Slot)];

/// A union member's case: its variant's name and number, and the fields of
/// the record it holds in its own node.
struct Case {
    variant: &'static str,
    number: u64,
    fields: Fields,
}

/// A member of a fixture, as this file reads it.
enum Shape {
    Record(Fields),
    Union {
        tag: &'static str,
        cases: &'static [Case],
    },
}

/// `labelled_tree.scxml`: `Node`, a label and at most four children.
const LABELLED_NODE: Fields = &[
    ("label", Slot::Leaf(Leaf::Uint8)),
    (
        "children",
        Slot::List {
            member: 0,
            min: 0,
            max: 4,
        },
    ),
];
const LABELLED_TREE: &[Shape] = &[Shape::Record(LABELLED_NODE)];

/// `chain.scxml`: `Link`, a label and the next link or none.
const LINK: Fields = &[
    ("label", Slot::Leaf(Leaf::Uint8)),
    ("next", Slot::Optional(0)),
];
const CHAIN: &[Shape] = &[Shape::Record(LINK)];

/// `tree_value.scxml`: `Value`, `Array`, `Object` and `Member`; the case
/// `number` holds the imported record `number.scxml`.
const NUMBER: Fields = &[("value", Slot::Leaf(Leaf::Int64))];
const ARRAY: Fields = &[(
    "items",
    Slot::List {
        member: 0,
        min: 0,
        max: 8,
    },
)];
const OBJECT: Fields = &[(
    "members",
    Slot::List {
        member: 3,
        min: 0,
        max: 8,
    },
)];
const MEMBER: Fields = &[("key", Slot::Leaf(Leaf::Text16)), ("value", Slot::Child(0))];
const TREE_VALUE: &[Shape] = &[
    Shape::Union {
        tag: "kind",
        cases: &[
            Case {
                variant: "none",
                number: 0,
                fields: &[],
            },
            Case {
                variant: "number",
                number: 1,
                fields: NUMBER,
            },
            Case {
                variant: "array",
                number: 2,
                fields: ARRAY,
            },
            Case {
                variant: "object",
                number: 3,
                fields: OBJECT,
            },
        ],
    },
    Shape::Record(ARRAY),
    Shape::Record(OBJECT),
    Shape::Record(MEMBER),
];

/// `pair_tree.scxml`: `Tree`, a leaf or a pair, and `Pair`, two trees.
const PAIR: Fields = &[("left", Slot::Child(0)), ("right", Slot::Child(0))];
const PAIR_TREE: &[Shape] = &[
    Shape::Union {
        tag: "kind",
        cases: &[
            Case {
                variant: "leaf",
                number: 0,
                fields: &[],
            },
            Case {
                variant: "pair",
                number: 1,
                fields: PAIR,
            },
        ],
    },
    Shape::Record(PAIR),
];

/// `expr_tree.scxml`: `Expr`, a leaf or a branch, and `Branch`, one to
/// three children and two places, each a child or none.
const BRANCH: Fields = &[
    (
        "items",
        Slot::List {
            member: 0,
            min: 1,
            max: 3,
        },
    ),
    ("holes", Slot::ListOfOptional { member: 0, max: 2 }),
];
const EXPR_TREE: &[Shape] = &[
    Shape::Union {
        tag: "kind",
        cases: &[
            Case {
                variant: "leaf",
                number: 0,
                fields: &[],
            },
            Case {
                variant: "branch",
                number: 1,
                fields: BRANCH,
            },
        ],
    },
    Shape::Record(BRANCH),
];

/// Each member the holder imports: its alias, its sort, its document as this
/// file reads it, and its position there.
const ROOTS: &[(&str, MemberSort, &[Shape], usize)] = &[
    ("Labelled", MemberSort::Record, LABELLED_TREE, 0),
    ("Chain", MemberSort::Record, CHAIN, 0),
    ("Value", MemberSort::Union, TREE_VALUE, 0),
    ("Array", MemberSort::Record, TREE_VALUE, 1),
    ("Object", MemberSort::Record, TREE_VALUE, 2),
    ("Member", MemberSort::Record, TREE_VALUE, 3),
    ("Tree", MemberSort::Union, PAIR_TREE, 0),
    ("Pair", MemberSort::Record, PAIR_TREE, 1),
    ("Expr", MemberSort::Union, EXPR_TREE, 0),
    ("Branch", MemberSort::Record, EXPR_TREE, 1),
];

// ── Every term ──────────────────────────────────────────────────────────────

/// A term: the form of its root node (a union's case, 0 for a record), the
/// value of each of its fields, and how many levels it is deep.
struct Term {
    form: usize,
    slots: Vec<Filled>,
    levels: usize,
}

/// The value of a field of a term's root node.
#[derive(Clone)]
enum Filled {
    Leaf(Leaf),
    Child(usize, Rc<Term>),
    Absent,
    Present(usize, Rc<Term>),
    /// A list's elements.
    List(usize, Elements),
}

impl Filled {
    fn levels(&self) -> usize {
        match self {
            Self::Leaf(_) | Self::Absent => 0,
            Self::Child(_, term) | Self::Present(_, term) => term.levels,
            Self::List(_, elements) => elements
                .iter()
                .flatten()
                .map(|term| term.levels)
                .max()
                .unwrap_or(0),
        }
    }
}

/// The terms of one member of one count of nodes.
type TermsOf = Rc<Vec<Rc<Term>>>;

/// The elements of a list, each a term or, in a list of optional values, none.
type Elements = Vec<Option<Rc<Term>>>;

/// The terms of a document's members, each by its member and its count of
/// nodes.
struct Terms {
    shapes: &'static [Shape],
    known: HashMap<(usize, usize), TermsOf>,
}

impl Terms {
    fn new(shapes: &'static [Shape]) -> Self {
        Self {
            shapes,
            known: HashMap::new(),
        }
    }

    /// Every term rooted at `member` of exactly `nodes` nodes.
    fn of(&mut self, member: usize, nodes: usize) -> TermsOf {
        if let Some(known) = self.known.get(&(member, nodes)) {
            return Rc::clone(known);
        }
        let mut out = Vec::new();
        if nodes > 0 {
            let forms: Vec<Fields> = match &self.shapes[member] {
                Shape::Record(fields) => vec![*fields],
                Shape::Union { cases, .. } => cases.iter().map(|case| case.fields).collect(),
            };
            for (form, fields) in forms.into_iter().enumerate() {
                for slots in self.fill(fields, nodes - 1) {
                    let levels = 1 + slots.iter().map(Filled::levels).max().unwrap_or(0);
                    out.push(Rc::new(Term {
                        form,
                        slots,
                        levels,
                    }));
                }
            }
        }
        let out = Rc::new(out);
        self.known.insert((member, nodes), Rc::clone(&out));
        out
    }

    /// Every way `fields` hold exactly `nodes` nodes between them.
    fn fill(&mut self, fields: Fields, nodes: usize) -> Vec<Vec<Filled>> {
        let Some(((_, slot), rest)) = fields.split_first() else {
            return if nodes == 0 {
                vec![Vec::new()]
            } else {
                Vec::new()
            };
        };
        let mut out = Vec::new();
        for here in 0..=nodes {
            let options = self.slot(*slot, here);
            if options.is_empty() {
                continue;
            }
            let tails = self.fill(rest, nodes - here);
            for option in &options {
                for tail in &tails {
                    let mut filled = vec![option.clone()];
                    filled.extend(tail.iter().cloned());
                    out.push(filled);
                }
            }
        }
        out
    }

    /// Every value of `slot` of exactly `nodes` nodes.
    fn slot(&mut self, slot: Slot, nodes: usize) -> Vec<Filled> {
        match slot {
            Slot::Leaf(leaf) if nodes == 0 => vec![Filled::Leaf(leaf)],
            Slot::Leaf(_) => Vec::new(),
            Slot::Child(member) => self
                .of(member, nodes)
                .iter()
                .map(|term| Filled::Child(member, Rc::clone(term)))
                .collect(),
            Slot::Optional(_) if nodes == 0 => vec![Filled::Absent],
            Slot::Optional(member) => self
                .of(member, nodes)
                .iter()
                .map(|term| Filled::Present(member, Rc::clone(term)))
                .collect(),
            Slot::List { member, min, max } => self
                .sequences(member, min, max, nodes, false)
                .into_iter()
                .map(|elements| Filled::List(member, elements))
                .collect(),
            Slot::ListOfOptional { member, max } => self
                .sequences(member, 0, max, nodes, true)
                .into_iter()
                .map(|elements| Filled::List(member, elements))
                .collect(),
        }
    }

    /// Every sequence of at least `min` and at most `max` elements of
    /// `member` of exactly `nodes` nodes between them, an element of no node
    /// being none where `holes` admits one.
    fn sequences(
        &mut self,
        member: usize,
        min: usize,
        max: usize,
        nodes: usize,
        holes: bool,
    ) -> Vec<Elements> {
        let mut out = Vec::new();
        if min == 0 && nodes == 0 {
            out.push(Vec::new());
        }
        if max == 0 {
            return out;
        }
        for first in 0..=nodes {
            let heads: Elements = if first == 0 {
                if !holes {
                    continue;
                }
                vec![None]
            } else {
                self.of(member, first).iter().cloned().map(Some).collect()
            };
            if heads.is_empty() {
                continue;
            }
            let tails =
                self.sequences(member, min.saturating_sub(1), max - 1, nodes - first, holes);
            for head in &heads {
                for tail in &tails {
                    let mut sequence = vec![head.clone()];
                    sequence.extend(tail.iter().cloned());
                    out.push(sequence);
                }
            }
        }
        out
    }
}

// ── Every term written ─────────────────────────────────────────────────────

/// A union member's tag and the case a term's root node takes.
type CaseOf = Option<(&'static str, &'static Case)>;

/// The fields of `term`'s root node, and its case where its member is a
/// union.
fn node_of(shapes: &'static [Shape], member: usize, term: &Term) -> (Fields, CaseOf) {
    match &shapes[member] {
        Shape::Record(fields) => (*fields, None),
        Shape::Union { tag, cases } => {
            let case = &cases[term.form];
            (case.fields, Some((*tag, case)))
        }
    }
}

fn json_leaf(leaf: Leaf) -> Value {
    match leaf {
        Leaf::Uint8 => Value::from(255u8),
        // A 64-bit integer crosses as the quoted text of its digits.
        Leaf::Int64 => Value::from(i64::MIN.to_string()),
        Leaf::Text16 => Value::from("\u{1}".repeat(16)),
    }
}

/// `term` as the JSON wire writes it: a union's tag beside its case's
/// fields, an absent value `null` under its key.
fn json(shapes: &'static [Shape], member: usize, term: &Term) -> Value {
    let (fields, case) = node_of(shapes, member, term);
    let mut object = serde_json::Map::new();
    if let Some((tag, case)) = case {
        object.insert(tag.to_string(), Value::from(case.variant));
    }
    for ((id, _), filled) in fields.iter().zip(&term.slots) {
        let value = match filled {
            Filled::Leaf(leaf) => json_leaf(*leaf),
            Filled::Absent => Value::Null,
            Filled::Child(child, term) | Filled::Present(child, term) => json(shapes, *child, term),
            Filled::List(child, elements) => Value::Array(
                elements
                    .iter()
                    .map(|element| {
                        element
                            .as_ref()
                            .map_or(Value::Null, |term| json(shapes, *child, term))
                    })
                    .collect(),
            ),
        };
        object.insert(id.to_string(), value);
    }
    Value::Object(object)
}

/// How deep the deepest container of `value` is, the outermost at 1.
fn nesting(value: &Value) -> u64 {
    match value {
        Value::Object(members) => 1 + members.values().map(nesting).max().unwrap_or(0),
        Value::Array(elements) => 1 + elements.iter().map(nesting).max().unwrap_or(0),
        _ => 0,
    }
}

/// How a CBOR encoding writes a union's case: its tag's number under the
/// tag's key beside its fields (the signed form), or a map of one entry keyed
/// by its variant's name (a codec's).
#[derive(Debug, Clone, Copy)]
enum UnionCbor {
    TagBeside,
    OneEntry,
}

/// The shortest head of major type `major` and argument `n` (RFC 8949,
/// section 3 and 4.2.1).
fn head(out: &mut Vec<u8>, major: u8, n: u64) {
    let major = major << 5;
    match n {
        0..=23 => out.push(major | n as u8),
        24..=0xff => out.extend([major | 24, n as u8]),
        0x100..=0xffff => {
            out.push(major | 25);
            out.extend((n as u16).to_be_bytes());
        }
        0x1_0000..=0xffff_ffff => {
            out.push(major | 26);
            out.extend((n as u32).to_be_bytes());
        }
        _ => {
            out.push(major | 27);
            out.extend(n.to_be_bytes());
        }
    }
}

fn text(out: &mut Vec<u8>, value: &str) {
    head(out, 3, value.len() as u64);
    out.extend_from_slice(value.as_bytes());
}

/// `term` in deterministic CBOR, a union's case as `form` writes it, a
/// record's absent field left out with its key, an absent list element
/// `0xf6`.
fn cbor(shapes: &'static [Shape], member: usize, term: &Term, form: UnionCbor, out: &mut Vec<u8>) {
    let (fields, case) = node_of(shapes, member, term);
    let written: Vec<(&str, &Filled)> = fields
        .iter()
        .zip(&term.slots)
        .filter(|(_, filled)| !matches!(filled, Filled::Absent))
        .map(|((id, _), filled)| (*id, filled))
        .collect();
    let count = written.len() as u64;
    match (case, form) {
        (None, _) => head(out, 5, count),
        (Some((tag, case)), UnionCbor::TagBeside) => {
            head(out, 5, 1 + count);
            text(out, tag);
            head(out, 0, case.number);
        }
        (Some((_, case)), UnionCbor::OneEntry) => {
            head(out, 5, 1);
            text(out, case.variant);
            head(out, 5, count);
        }
    }
    for (id, filled) in written {
        text(out, id);
        match filled {
            Filled::Leaf(Leaf::Uint8) => head(out, 0, 255),
            // -1 - (2^63 - 1), the least `int64`.
            Filled::Leaf(Leaf::Int64) => head(out, 1, i64::MAX as u64),
            Filled::Leaf(Leaf::Text16) => text(out, &"\u{1}".repeat(16)),
            Filled::Absent => out.push(0xf6),
            Filled::Child(child, term) | Filled::Present(child, term) => {
                cbor(shapes, *child, term, form, out)
            }
            Filled::List(child, elements) => {
                head(out, 4, elements.len() as u64);
                for element in elements {
                    match element {
                        Some(term) => cbor(shapes, *child, term, form, out),
                        None => out.push(0xf6),
                    }
                }
            }
        }
    }
}

/// What one term is: its nodes, its levels, and its four answers.
#[derive(Debug, Clone, Copy)]
struct Measured {
    nodes: usize,
    levels: usize,
    json: u64,
    signed: u64,
    codec: u64,
    depth: u64,
}

/// Every term of at most `most` nodes rooted at the member `member` of
/// `shapes`, measured.
fn measured(shapes: &'static [Shape], member: usize, most: usize) -> Vec<Measured> {
    let mut terms = Terms::new(shapes);
    let mut out = Vec::new();
    for nodes in 1..=most {
        for term in terms.of(member, nodes).iter() {
            let value = json(shapes, member, term);
            let mut signed = Vec::new();
            cbor(shapes, member, term, UnionCbor::TagBeside, &mut signed);
            let mut codec = Vec::new();
            cbor(shapes, member, term, UnionCbor::OneEntry, &mut codec);
            out.push(Measured {
                nodes,
                levels: term.levels,
                json: serde_json::to_string(&value).expect("a term writes").len() as u64,
                signed: signed.len() as u64,
                codec: codec.len() as u64,
                depth: nesting(&value),
            });
        }
    }
    out
}

// ── The answers ─────────────────────────────────────────────────────────────

/// Red without docs/adr/0164 D4's computation: each fold refuses a member's
/// type as one that holds itself (`SizeError::ContainsItself`), naming its
/// cycle.
#[test]
fn every_answer_is_the_largest_over_the_terms_of_at_most_seven_nodes() {
    let scope = scope();
    for &(alias, sort, shapes, member) in ROOTS {
        let terms = measured(shapes, member, 7);
        assert!(
            !terms.is_empty(),
            "{alias} has a term of at most seven nodes"
        );
        for nodes in 1..=7u32 {
            for depth in std::iter::once(None).chain((1..=nodes).map(Some)) {
                let ty = use_of(sort, alias, nodes, depth);
                let fits: Vec<Measured> = terms
                    .iter()
                    .filter(|term| term.nodes <= nodes as usize)
                    .filter(|term| depth.is_none_or(|depth| term.levels <= depth as usize))
                    .copied()
                    .collect();
                let largest = |of: fn(&Measured) -> u64| fits.iter().map(of).max();
                let Some(j) = largest(|term| term.json) else {
                    // A bound no term fits leaves the type no value, which
                    // the import refuses first.
                    assert!(
                        matches!(json_max_len(&ty, &scope), Err(SizeError::NoValue { .. })),
                        "{ty} has no value"
                    );
                    assert!(
                        matches!(container_depth(&ty, &scope), Err(SizeError::NoValue { .. })),
                        "{ty} has no value"
                    );
                    continue;
                };
                assert_eq!(json_max_len(&ty, &scope), Ok(j), "J({ty})");
                assert_eq!(
                    cbor_max_len(&ty, &scope),
                    Ok(largest(|term| term.signed).expect("a term fits")),
                    "C({ty}), the signed form"
                );
                assert_eq!(
                    codec_cbor_max_len(&ty, &scope),
                    Ok(largest(|term| term.codec).expect("a term fits")),
                    "C({ty}), a codec's form"
                );
                let deepest = largest(|term| term.depth).expect("a term fits");
                assert_eq!(
                    container_depth(&ty, &scope),
                    Ok(u32::try_from(deepest).expect("a small depth")),
                    "depth({ty})"
                );
            }
        }
    }
}

/// A star of `n` leaves under a depth bound of two levels, a root and its
/// leaves: each node is a map of two entries (1), `label` (6) and its 255 (2),
/// `children` (9) and a list head, so `C = 18 + h(n) + 19 n`, the head `h(n)`
/// one byte below 24 elements, two below 256 and three from 256 on; its JSON
/// is `{"label":255,"children":[...]}`, 25 bytes and the list, so
/// `J = 26 + 28 n`; its depth is the root, its list, a leaf and the leaf's
/// list.
#[test]
fn a_star_is_sized_where_its_list_head_widens() {
    let scope = scope();
    let star = |nodes: u32| use_of(MemberSort::Record, "Star", nodes, Some(2));
    for (leaves, c) in [(23u32, 456u64), (24, 476), (255, 4865), (256, 4885)] {
        let ty = star(leaves + 1);
        assert_eq!(codec_cbor_max_len(&ty, &scope), Ok(c), "C({ty})");
        assert_eq!(cbor_max_len(&ty, &scope), Ok(c), "C({ty}), the signed form");
        assert_eq!(
            json_max_len(&ty, &scope),
            Ok(26 + 28 * u64::from(leaves)),
            "J({ty})"
        );
        assert_eq!(container_depth(&ty, &scope), Ok(4), "depth({ty})");
    }
    // With no depth bound a term of 25 nodes gains its wider head only as a
    // star, the one node 24 children can hang from; one of 257 gains more
    // from ten nodes of at least 24 children each than from one of 256:
    // 18 bytes a node, a byte of head a node and ten more.
    let unbounded = |nodes: u32| use_of(MemberSort::Record, "Star", nodes, None);
    assert_eq!(codec_cbor_max_len(&unbounded(25), &scope), Ok(476));
    assert_eq!(
        codec_cbor_max_len(&unbounded(257), &scope),
        Ok(18 * 257 + 257 + 10)
    );
}

/// A chain of `n` links, past 255 nodes and 255 levels: each link but the
/// last is a map of two entries, `label` and `next` (1 + 6 + 2 + 5 = 14
/// bytes before the next), and the last leaves its absent `next` out (9), so
/// `C = 14 n - 5`; its JSON writes `{"label":255,"next":...}` and the last
/// `null`, so `J = 21 n + 4`; each link is one level.
#[test]
fn a_chain_of_three_hundred_links_is_three_hundred_levels_deep() {
    let scope = scope();
    for n in [1u32, 255, 256, 300] {
        let ty = use_of(MemberSort::Record, "Chain", n, None);
        let links = u64::from(n);
        assert_eq!(
            codec_cbor_max_len(&ty, &scope),
            Ok(14 * links - 5),
            "C({ty})"
        );
        assert_eq!(cbor_max_len(&ty, &scope), Ok(14 * links - 5), "C({ty})");
        assert_eq!(json_max_len(&ty, &scope), Ok(21 * links + 4), "J({ty})");
        assert_eq!(container_depth(&ty, &scope), Ok(n), "depth({ty})");
    }
}

// ── The JSON Schema ─────────────────────────────────────────────────────────

/// The schema of `ty` with its definitions beside it, as JSON, and the names
/// of its definitions.
fn whole_schema(ty: &ValueType, scope: &TypeScope) -> (Value, Vec<String>) {
    let mut defs = SchemaDefs::default();
    let mut schema = json_schema_of(ty, scope, &mut defs).expect("a JSON Schema");
    schema.insert(
        Keyword::Defs,
        defs.into_node().expect("a member is defined"),
    );
    let whole: Value = serde_json::from_str(&schema.text()).expect("a schema is JSON");
    let names = whole["$defs"]
        .as_object()
        .expect("definitions")
        .keys()
        .cloned()
        .collect();
    (whole, names)
}

/// Red without docs/adr/0164 D4's grammar: the JSON Schema of a member's type
/// is refused as one that holds itself.
#[test]
fn a_use_refers_to_its_member_by_ref_with_its_bounds_beside_it() {
    let scope = scope();
    let ty = use_of(MemberSort::Union, "Value", 7, Some(5));
    let mut defs = SchemaDefs::default();
    let schema = json_schema_of(&ty, &scope, &mut defs).expect("a JSON Schema");
    assert_eq!(
        schema.text(),
        r##"{"$ref":"#/$defs/tree_value~1Value","x-sce-max-nodes":7,"x-sce-max-depth":5}"##
    );
    // A member a `$ref` reaches is defined once, under its lineage; a union
    // member's case writes its record member's fields inline, as a union's
    // case writes its record's.
    let (whole, names) = whole_schema(&ty, &scope);
    assert_eq!(names, ["tree_value/Member", "tree_value/Value"]);
    let value = &whole["$defs"]["tree_value/Value"];
    let array = &value["oneOf"][2];
    assert_eq!(array["properties"]["kind"]["const"], "array");
    assert_eq!(
        array["properties"]["items"]["items"]["$ref"],
        "#/$defs/tree_value~1Value"
    );
    assert_eq!(
        whole["$defs"]["tree_value/Member"]["properties"]["value"]["$ref"],
        "#/$defs/tree_value~1Value"
    );

    let (labelled, names) = whole_schema(&use_of(MemberSort::Record, "Labelled", 7, None), &scope);
    assert_eq!(names, ["labelled_tree/Node"]);
    assert_eq!(labelled["x-sce-max-nodes"], 7);
    assert!(labelled.get("x-sce-max-depth").is_none());
    assert_eq!(
        labelled["$defs"]["labelled_tree/Node"]["properties"]["children"]["items"]["$ref"],
        "#/$defs/labelled_tree~1Node"
    );
    // Two members recursing through each other: the record refers to the
    // union, whose case writes the record's fields inline, each of which
    // refers to the union again.
    let (pair, names) = whole_schema(&use_of(MemberSort::Record, "Pair", 7, None), &scope);
    assert_eq!(names, ["pair_tree/Pair", "pair_tree/Tree"]);
    assert_eq!(
        pair["$defs"]["pair_tree/Pair"]["properties"]["left"]["$ref"],
        "#/$defs/pair_tree~1Tree"
    );
    assert_eq!(
        pair["$defs"]["pair_tree/Tree"]["oneOf"][1]["properties"]["right"]["$ref"],
        "#/$defs/pair_tree~1Tree"
    );
}

/// Every term of at most five nodes is valid against its member's schema, and
/// a node that lacks a field or holds one its member does not declare is not.
#[test]
fn every_term_is_valid_against_its_members_schema() {
    let scope = scope();
    for &(alias, sort, shapes, member) in ROOTS {
        let (schema, _) = whole_schema(&use_of(sort, alias, 7, None), &scope);
        let validator = jsonschema::JSONSchema::options()
            .with_draft(jsonschema::Draft::Draft202012)
            .compile(&schema)
            .unwrap_or_else(|e| panic!("not a 2020-12 schema ({e}): {schema}"));
        let mut terms = Terms::new(shapes);
        for nodes in 1..=5 {
            for term in terms.of(member, nodes).iter() {
                let value = json(shapes, member, term);
                assert!(validator.is_valid(&value), "{alias}: {value}");
                let Value::Object(mut fields) = value else {
                    panic!("a node is an object");
                };
                fields.insert("undeclared".into(), Value::Null);
                assert!(
                    !validator.is_valid(&Value::Object(fields)),
                    "{alias}: a field its member does not declare"
                );
            }
        }
    }
    let (schema, _) = whole_schema(&use_of(MemberSort::Union, "Value", 7, None), &scope);
    let validator = jsonschema::JSONSchema::options()
        .with_draft(jsonschema::Draft::Draft202012)
        .compile(&schema)
        .expect("a 2020-12 schema");
    assert!(!validator.is_valid(&serde_json::json!({"kind": "array"})));
    assert!(!validator.is_valid(&serde_json::json!({"kind": "array", "items": [{"kind": "set"}]})));
}

/// Red without docs/adr/0164 D4's refusal by name: the GBNF grammar of a
/// member's type is refused as one that holds itself.
#[test]
fn a_member_has_no_gbnf_grammar() {
    let scope = scope();
    let ty = use_of(MemberSort::Record, "Labelled", 7, None);
    assert_eq!(
        gbnf_of(&ty, &scope, &mut GbnfRules::default()),
        Err(GrammarError::NoExactGrammar {
            place: "record:Labelled[7]".into()
        })
    );
}
