// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The answer of a queryable of a machine, field by field, as each backend writes
//! it.

/// A queryable with everything the generated code needs resolved.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QueryableLeg {
    /// The deploy's name, a code identifier.
    pub name: String,
    /// `name` in PascalCase: the `Leg` variant and the type-name prefix.
    pub pascal: String,
    pub key: String,
    /// The key has no `*`, so an exact query is one comparison.
    pub key_is_literal: bool,
    pub encoding: String,
    pub reply: LegReply,
    /// The most bytes the reply body can occupy, the figure a host sizes its
    /// response buffer from. For a document it is a bound the writer
    /// guarantees (a value outside the declared bounds is refused, never
    /// written); for a static body it is the body's length.
    pub max_body_bytes: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LegReply {
    Static { body: String },
    Document { root: DocObject },
}

/// An object: its fields in the order they are written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DocObject {
    pub fields: Vec<DocField>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DocField {
    pub name: String,
    pub node: DocNode,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DocNode {
    pub nullable: bool,
    pub kind: DocKind,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DocKind {
    Bool,
    /// An unsigned integer of this many bits.
    Unsigned(u8),
    /// A signed integer of this many bits.
    Signed(u8),
    String {
        max_len: u32,
    },
    Array {
        max_items: u32,
        item: Box<DocNode>,
    },
    Object(DocObject),
}

/// `status_connect` as `StatusConnect`.
pub fn pascal_case(name: &str) -> String {
    name.split('_')
        .filter(|part| !part.is_empty())
        .map(|part| {
            let mut chars = part.chars();
            match chars.next() {
                Some(first) => first.to_ascii_uppercase().to_string() + chars.as_str(),
                None => String::new(),
            }
        })
        .collect()
}
