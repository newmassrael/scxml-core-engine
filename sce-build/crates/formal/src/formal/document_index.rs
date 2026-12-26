// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! A document's tables indexed (docs/adr/0119, D2; docs/adr/0156, D17): what
//! Appendix D reads of a document's structure, computed once from the tables
//! [`ModelTables`] holds, for the encodings that evaluate Appendix D's static
//! part ahead of a checker, the JANI model (`super::document_jani`) and the
//! module Apalache reads (`super::document_flat`). Each predicate is the
//! operator of AppendixD.tla of the same name.

use std::collections::{BTreeMap, BTreeSet};

use super::document_model::{Kind, ModelTables, RowKind};

/// One row of the tables, its states by their place in the document order.
#[derive(Debug, Clone)]
pub(super) struct IndexedRow {
    pub(super) source: usize,
    pub(super) kind: RowKind,
    pub(super) events: Vec<Vec<String>>,
    pub(super) cond: Option<String>,
    pub(super) targets: Vec<usize>,
    pub(super) internal: bool,
    pub(super) content: Option<String>,
}

/// The tables, indexed: each state by its place in the document order, the
/// `<scxml>` element one past the last (`Root`), and AppendixD.tla's `None` one
/// past that. The operators are AppendixD.tla's of the same names, with every
/// part in, or the recommendation's procedures where AppendixD.tla computes
/// the same set another way (the entry set, in closed form).
pub(super) struct Doc<'t> {
    pub(super) tables: &'t ModelTables,
    pub(super) ids: Vec<String>,
    pub(super) kind: Vec<Kind>,
    pub(super) parent: Vec<usize>,
    pub(super) ancestors: Vec<BTreeSet<usize>>,
    pub(super) children: Vec<Vec<usize>>,
    pub(super) rows: Vec<IndexedRow>,
    pub(super) transitions_of: Vec<Vec<usize>>,
    pub(super) initial_of: BTreeMap<usize, usize>,
    pub(super) default_of: BTreeMap<usize, usize>,
    pub(super) histories: Vec<usize>,
    pub(super) deep: BTreeSet<usize>,
    pub(super) on_entry: Vec<Option<String>>,
    pub(super) on_exit: Vec<Option<String>>,
    pub(super) root: usize,
    pub(super) none: usize,
}

impl<'t> Doc<'t> {
    pub(super) fn new(tables: &'t ModelTables) -> Result<Self, String> {
        let ids = tables.order.clone();
        let n = ids.len();
        let (root, none) = (n, n + 1);
        let index: BTreeMap<&str, usize> = ids
            .iter()
            .enumerate()
            .map(|(at, id)| (id.as_str(), at))
            .collect();
        let find = |id: &str| {
            index
                .get(id)
                .copied()
                .ok_or_else(|| format!("the tables name `{id}`, which their order does not hold"))
        };
        let mut kind = Vec::with_capacity(n);
        let mut parent = Vec::with_capacity(n);
        for id in &ids {
            kind.push(tables.kinds.get(id).copied().unwrap_or(Kind::State));
            parent.push(match tables.parents.get(id).and_then(Option::as_deref) {
                Some(up) => find(up)?,
                None => root,
            });
        }
        let mut ancestors = vec![BTreeSet::new(); n + 1];
        for (state, held) in ancestors.iter_mut().enumerate().take(n) {
            let mut at = state;
            while at != root {
                at = parent[at];
                if !held.insert(at) {
                    return Err(format!("the parents of `{}` make a cycle", ids[state]));
                }
            }
        }
        let mut children = vec![Vec::new(); n + 1];
        for (state, (of, up)) in kind.iter().zip(&parent).enumerate() {
            if *of != Kind::History {
                children[*up].push(state);
            }
        }
        let mut rows = Vec::with_capacity(tables.rows.len());
        for row in &tables.rows {
            rows.push(IndexedRow {
                source: match &row.source {
                    Some(id) => find(id)?,
                    None => root,
                },
                kind: row.kind,
                events: row.events.clone(),
                cond: row.cond.clone(),
                targets: row
                    .targets
                    .iter()
                    .map(|id| find(id.as_str()))
                    .collect::<Result<_, _>>()?,
                internal: row.internal,
                content: row.content.clone(),
            });
        }
        let mut transitions_of = vec![Vec::new(); n + 1];
        let mut initial_of = BTreeMap::new();
        let mut default_of = BTreeMap::new();
        for (at, row) in rows.iter().enumerate() {
            let number = at + 1;
            match row.kind {
                RowKind::Transition => transitions_of[row.source].push(number),
                RowKind::Initial => {
                    initial_of.entry(row.source).or_insert(number);
                }
                RowKind::Default => {
                    default_of.entry(row.source).or_insert(number);
                }
            }
        }
        let histories = (0..n).filter(|&s| kind[s] == Kind::History).collect();
        let deep = tables
            .deep
            .iter()
            .map(|id| find(id.as_str()))
            .collect::<Result<_, _>>()?;
        let mut on_entry = vec![None; n];
        let mut on_exit = vec![None; n];
        for (handlers, blocks) in [
            (&mut on_entry, &tables.on_entry),
            (&mut on_exit, &tables.on_exit),
        ] {
            for (id, block) in blocks {
                handlers[find(id)?] = Some(block.clone());
            }
        }
        Ok(Self {
            tables,
            ids,
            kind,
            parent,
            ancestors,
            children,
            rows,
            transitions_of,
            initial_of,
            default_of,
            histories,
            deep,
            on_entry,
            on_exit,
            root,
            none,
        })
    }

    pub(super) fn row(&self, number: usize) -> &IndexedRow {
        &self.rows[number - 1]
    }

    fn kind_is(&self, s: usize, kind: Kind) -> bool {
        self.kind.get(s) == Some(&kind)
    }

    pub(super) fn is_history(&self, s: usize) -> bool {
        self.kind_is(s, Kind::History)
    }

    pub(super) fn is_final(&self, s: usize) -> bool {
        self.kind_is(s, Kind::Final)
    }

    pub(super) fn is_parallel(&self, s: usize) -> bool {
        self.kind_is(s, Kind::Parallel)
    }

    pub(super) fn is_compound(&self, s: usize) -> bool {
        self.kind_is(s, Kind::State) && !self.children[s].is_empty()
    }

    pub(super) fn is_atomic(&self, s: usize) -> bool {
        self.is_final(s) || (self.kind_is(s, Kind::State) && self.children[s].is_empty())
    }

    pub(super) fn is_compound_or_scxml(&self, s: usize) -> bool {
        s == self.root || self.is_compound(s)
    }

    pub(super) fn is_descendant(&self, s1: usize, s2: usize) -> bool {
        self.ancestors
            .get(s1)
            .is_some_and(|ancestors| ancestors.contains(&s2))
    }

    /// The ancestors of `s` below `stop`, nearest first: AppendixD.tla's
    /// `ProperAncestors`, which it reads off the path of `s` (`PathOf`).
    pub(super) fn climb(&self, mut s: usize, stop: usize) -> Vec<usize> {
        let mut found = Vec::new();
        while s != self.root && self.parent[s] != stop {
            s = self.parent[s];
            found.push(s);
        }
        found
    }

    /// `ProperAncestors`.
    pub(super) fn proper_ancestors(&self, s: usize, stop: usize) -> Vec<usize> {
        if stop == self.none || self.is_descendant(s, stop) {
            self.climb(s, stop)
        } else {
            Vec::new()
        }
    }

    /// `NameMatch`.
    pub(super) fn name_match(descriptors: &[Vec<String>], name: &[String]) -> bool {
        descriptors.iter().any(|descriptor| {
            (descriptor.len() == 1 && descriptor[0] == "*")
                || (descriptor.len() <= name.len() && name[..descriptor.len()] == descriptor[..])
        })
    }
}
