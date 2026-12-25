// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The largest encodings and the depth of a value of a member of an inductive
//! document at its node bound (docs/adr/0164, D4).
//!
//! A value of `union:U[B]` is a term of at most `B` nodes, and of at most `D`
//! levels where the use states a depth bound, so no fold that stops at a record
//! met again on its path sizes it. Its sizes are computed by dynamic
//! programming over the node count instead (Bellman, *Dynamic Programming*,
//! 1957): for each member `m` and each `k` up to `B`, the largest answer of a
//! term rooted at `m` of exactly `k` nodes is the bytes of `m`'s node that do
//! not depend on its children, and the best division of the other `k - 1`
//! nodes among its child positions. A division among positions is a max-plus
//! convolution, so the whole takes time of the order of the members times the
//! child positions times the fan-out times `B^2`, and a depth bound
//! adds a level index beside `k`: the terms of at most `d` levels are those
//! whose children are terms of at most `d - 1`.
//!
//! One computation serves the three folds ([`Fold`]): `J` and `C` add the
//! bytes of a node's parts, `depth` takes the deepest of them. Every part of a
//! node that holds no member of the document is sized by the fold of every
//! other type ([`super::json_max_len`], [`super::container_depth`]), read in the
//! document's own scope. Each answer is exact: a term reaches it.

use super::{
    add, cbor_head_len, cbor_integer_len, container_depth, json_escaped_len, mul, size, GroupBody,
    Measure, ScopedCase, ScopedGroup, SizeError, TypeEnv, UnionForm, ValueType,
};

/// The largest answer of the terms of each node count, from 0 up: `None` where
/// no term has that many nodes.
type Column = Vec<Option<u64>>;

/// Which of the folds over a type the computation answers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Fold {
    /// `J` or `C` (docs/adr/0086, section 2.1).
    Size(Measure),
    /// `depth(T)` (docs/adr/0087, section 2.1, item 4).
    Depth,
}

impl Fold {
    /// Two parts of one value side by side: their bytes added, or the deeper.
    fn join(self, a: u64, b: u64) -> Result<u64, SizeError> {
        match self {
            Self::Size(_) => add(a, b),
            Self::Depth => Ok(a.max(b)),
        }
    }

    /// `count` parts of the answer `each` side by side.
    fn repeat(self, each: u64, count: u64) -> Result<u64, SizeError> {
        match self {
            Self::Size(_) => mul(each, count),
            Self::Depth if count > 0 => Ok(each),
            Self::Depth => Ok(0),
        }
    }

    /// A part that holds no member of the document, read in `env`.
    fn fixed(self, ty: &ValueType, env: &dyn TypeEnv) -> Result<u64, SizeError> {
        match self {
            Self::Size(measure) => size(ty, measure, env, &mut Vec::new()),
            Self::Depth => container_depth(ty, env).map(u64::from),
        }
    }

    /// An optional value that is absent where it is no field of a record:
    /// `null`, the byte `0xf6`, no container.
    fn absent(self) -> u64 {
        match self {
            Self::Size(Measure::Json) => 4,
            Self::Size(Measure::Cbor(_)) => 1,
            Self::Depth => 0,
        }
    }

    /// Whether a record's field that is absent is left out of the encoding
    /// (docs/adr/0101, section 2.1), its key with it, rather than written as
    /// absent: CBOR leaves it out, and the JSON wire writes its key and `null`.
    fn leaves_out_absent_fields(self) -> bool {
        matches!(self, Self::Size(Measure::Cbor(_)))
    }

    /// The key of a field: quoted with its colon, a text, or no level.
    fn key(self, id: &str) -> u64 {
        match self {
            Self::Size(Measure::Json) => 2 + json_escaped_len(id) + 1,
            Self::Size(Measure::Cbor(_)) => {
                let len = id.len() as u64;
                cbor_head_len(len) + len
            }
            Self::Depth => 0,
        }
    }

    /// A list of `n` elements whose answer side by side is `items`: its
    /// brackets and commas, or its head, or one level.
    fn list(self, n: u64, items: u64) -> Result<u64, SizeError> {
        match self {
            Self::Size(Measure::Json) => add(add(2, items)?, n.saturating_sub(1)),
            Self::Size(Measure::Cbor(_)) => add(cbor_head_len(n), items),
            Self::Depth => Ok(items.saturating_add(1)),
        }
    }

    /// A node of `declared` fields of which `written` are written, whose fields
    /// side by side are `inner`, as `wrap` writes it.
    fn node(self, wrap: &Wrap, declared: u64, written: u64, inner: u64) -> Result<u64, SizeError> {
        let own = match (self, wrap) {
            (Self::Depth, _) => return Ok(inner.saturating_add(1)),
            // The braces and a comma between each two members.
            (Self::Size(Measure::Json), Wrap::Record) => 2 + declared.saturating_sub(1),
            (Self::Size(Measure::Cbor(_)), Wrap::Record) => cbor_head_len(written),
            // The case's tag beside its fields, as `case_size` counts a
            // union's case (docs/adr/0092, section 5.1; docs/adr/0101, section
            // 4.1).
            (Self::Size(Measure::Json), Wrap::Case { tag, case }) => {
                2 + (2 + json_escaped_len(tag) + 1 + 2 + json_escaped_len(&case.variant.name))
                    + declared
            }
            (Self::Size(Measure::Cbor(UnionForm::TagBeside)), Wrap::Case { tag, case }) => {
                let number = cbor_integer_len(case.variant.value).ok_or(SizeError::Overflow)?;
                let tag_len = tag.len() as u64;
                add(
                    cbor_head_len(1 + written) + cbor_head_len(tag_len) + tag_len,
                    number,
                )?
            }
            (Self::Size(Measure::Cbor(UnionForm::OneEntry)), Wrap::Case { case, .. }) => {
                let name = case.variant.name.len() as u64;
                cbor_head_len(1) + cbor_head_len(name) + name + cbor_head_len(written)
            }
        };
        add(own, inner)
    }
}

/// How a node writes the fields it holds: as a record, or as a union's case,
/// its tag beside them.
#[derive(Debug, Clone)]
enum Wrap {
    Record,
    Case { tag: String, case: ScopedCase },
}

/// A child position of a node, or a part of one, as the computation reads it.
#[derive(Debug, Clone)]
enum Part {
    /// A part that holds no member of the document: its answer, at no node.
    Fixed(u64),
    /// A member of the document, by its position: a child node.
    Member(usize),
    /// An optional value that holds a member, `absent` its answer at no node.
    Optional { elem: Box<Part>, absent: u64 },
    /// A list whose elements hold a member.
    List(Box<ListPart>),
}

/// A list of at least `min` and at most `max` elements of `elem`, with the
/// best answer of `t` elements that hold at least one node each for every
/// node count (`rows[t]`) and of the whole list (`out`), each filled one node
/// count at a time.
#[derive(Debug, Clone)]
struct ListPart {
    elem: Part,
    min: u64,
    max: u64,
    rows: Vec<Column>,
    out: Column,
}

impl Part {
    /// The part's answer at `j` nodes, once [`Self::extend`] has reached `j`;
    /// `members` holds each member's answers by node count.
    fn at(&self, j: usize, members: &[Column]) -> Option<u64> {
        match self {
            Self::Fixed(answer) => (j == 0).then_some(*answer),
            Self::Member(at) if j > 0 => members[*at].get(j).copied().flatten(),
            Self::Member(_) => None,
            Self::Optional { elem, absent } if j == 0 => Some(*absent).max(elem.at(0, members)),
            Self::Optional { elem, .. } => elem.at(j, members),
            Self::List(list) => list.out.get(j).copied().flatten(),
        }
    }

    /// Fill what the part holds for the node count `j`, every count below it
    /// filled before.
    fn extend(&mut self, j: usize, fold: Fold, members: &[Column]) -> Result<(), SizeError> {
        match self {
            Self::Fixed(_) | Self::Member(_) => Ok(()),
            Self::Optional { elem, .. } => elem.extend(j, fold, members),
            Self::List(list) => list.extend(j, fold, members),
        }
    }
}

impl ListPart {
    fn extend(&mut self, j: usize, fold: Fold, members: &[Column]) -> Result<(), SizeError> {
        self.elem.extend(j, fold, members)?;
        // A row for each count of elements that hold a node, up to the list's
        // bound and to `j`; a row begun at `j` holds nothing below it.
        let top = usize::try_from(self.max).unwrap_or(usize::MAX).min(j);
        while self.rows.len() <= top {
            self.rows.push(vec![None; j]);
        }
        // Row `t` at `j` reads row `t - 1` below `j` alone, so every row's
        // answer at `j` is made before any is stored.
        let mut fresh: Column = Vec::with_capacity(self.rows.len());
        fresh.push((j == 0).then_some(0));
        for previous in &self.rows[..self.rows.len() - 1] {
            let mut best: Option<u64> = None;
            for i in 1..=j {
                if let (Some(before), Some(one)) = (previous[j - i], self.elem.at(i, members)) {
                    best = best.max(Some(fold.join(before, one)?));
                }
            }
            fresh.push(best);
        }
        for (row, best) in self.rows.iter_mut().zip(fresh) {
            row.push(best);
        }
        // An element that may hold no node (`zero`) fills the list to its
        // bound, which only adds to it; otherwise the list holds as many
        // elements as hold a node, at least its lower count.
        let mut best: Option<u64> = None;
        match self.elem.at(0, members) {
            Some(zero) => {
                for (t, row) in self.rows.iter().enumerate() {
                    if let Some(items) = row[j] {
                        let rest = fold.repeat(zero, self.max - t as u64)?;
                        let all = fold.join(rest, items)?;
                        best = best.max(Some(fold.list(self.max, all)?));
                    }
                }
            }
            None => {
                for (t, row) in self.rows.iter().enumerate() {
                    let t = t as u64;
                    if t < self.min {
                        continue;
                    }
                    if let Some(items) = row[j] {
                        best = best.max(Some(fold.list(t, items)?));
                    }
                }
            }
        }
        self.out.push(best);
        Ok(())
    }
}

/// One field of a node: its key's answer, its value, and whether it is left
/// out where it is absent ([`Fold::leaves_out_absent_fields`]), in which case
/// `part` is its value present.
#[derive(Debug, Clone)]
struct Field {
    key: u64,
    part: Part,
    left_out_when_absent: bool,
}

/// The fields of a node, with the best answer of the first `i` of them, `a`
/// of them left out, for every node count (`prefix[i][a]`).
#[derive(Debug, Clone)]
struct Fields {
    fields: Vec<Field>,
    prefix: Vec<Vec<Column>>,
}

impl Fields {
    fn new(fields: Vec<Field>) -> Self {
        let mut prefix = Vec::with_capacity(fields.len() + 1);
        prefix.push(vec![Column::new()]);
        let mut can_leave_out = 0;
        for field in &fields {
            if field.left_out_when_absent {
                can_leave_out += 1;
            }
            prefix.push(vec![Column::new(); can_leave_out + 1]);
        }
        Self { fields, prefix }
    }

    fn extend(&mut self, j: usize, fold: Fold, members: &[Column]) -> Result<(), SizeError> {
        for field in &mut self.fields {
            field.part.extend(j, fold, members)?;
        }
        self.prefix[0][0].push((j == 0).then_some(0));
        for (i, field) in self.fields.iter().enumerate() {
            let (done, rest) = self.prefix.split_at_mut(i + 1);
            let before = &done[i];
            for (a, column) in rest[0].iter_mut().enumerate() {
                let mut best: Option<u64> = None;
                if let Some(kept) = before.get(a) {
                    for b in 0..=j {
                        if let (Some(others), Some(value)) =
                            (kept[j - b], field.part.at(b, members))
                        {
                            best = best.max(Some(fold.join(others, fold.join(field.key, value)?)?));
                        }
                    }
                }
                if field.left_out_when_absent && a > 0 {
                    best = best.max(before[a - 1][j]);
                }
                column.push(best);
            }
        }
        Ok(())
    }

    /// The best answer of a node of these fields that holds `j + 1` nodes,
    /// written as `wrap` writes it.
    fn node(&self, j: usize, fold: Fold, wrap: &Wrap) -> Result<Option<u64>, SizeError> {
        let declared = self.fields.len() as u64;
        let mut best: Option<u64> = None;
        let whole = self.prefix.last().map_or(&[][..], Vec::as_slice);
        for (left_out, column) in whole.iter().enumerate() {
            if let Some(inner) = column[j] {
                let written = declared - left_out as u64;
                best = best.max(Some(fold.node(wrap, declared, written, inner)?));
            }
        }
        Ok(best)
    }
}

/// A member's node in each form it takes: a record's one, or one per case of
/// a union.
#[derive(Debug, Clone)]
struct Forms(Vec<(Wrap, Fields)>);

impl Forms {
    fn extend(&mut self, j: usize, fold: Fold, members: &[Column]) -> Result<(), SizeError> {
        for (_, fields) in &mut self.0 {
            fields.extend(j, fold, members)?;
        }
        Ok(())
    }

    fn node(&self, j: usize, fold: Fold) -> Result<Option<u64>, SizeError> {
        let mut best: Option<u64> = None;
        for (wrap, fields) in &self.0 {
            best = best.max(fields.node(j, fold, wrap)?);
        }
        Ok(best)
    }
}

/// Whether `ty` names a member of `group`, at any depth.
fn holds_member(ty: &ValueType, group: &ScopedGroup) -> bool {
    ty.record_aliases()
        .into_iter()
        .chain(ty.union_aliases())
        .any(|alias| group.position(alias).is_some())
}

/// The part a value of `ty`, held in a node of `group`, is.
fn part(ty: &ValueType, fold: Fold, group: &ScopedGroup) -> Result<Part, SizeError> {
    if !holds_member(ty, group) {
        return Ok(Part::Fixed(fold.fixed(ty, &group.scope)?));
    }
    Ok(match ty {
        ValueType::Record { alias } | ValueType::Union { alias } => {
            // `holds_member` found it, and a record or a union names one alias.
            match group.position(alias) {
                Some(at) => Part::Member(at),
                None => Part::Fixed(fold.fixed(ty, &group.scope)?),
            }
        }
        ValueType::Optional { elem } => Part::Optional {
            elem: Box::new(part(elem, fold, group)?),
            absent: fold.absent(),
        },
        ValueType::List { elem, max } => Part::List(Box::new(ListPart {
            elem: part(elem, fold, group)?,
            min: u64::from(max.min),
            max: u64::from(max.max),
            rows: Vec::new(),
            out: Column::new(),
        })),
        // A map or a set of members has no wire form, as no map has
        // (docs/adr/0108, D7); every other constructor names no alias.
        ValueType::Map { .. } | ValueType::Set { .. } => {
            return Err(SizeError::NoWireForm {
                place: ty.to_string(),
            })
        }
        ValueType::Scalar(_)
        | ValueType::Text { .. }
        | ValueType::Regexp { .. }
        | ValueType::Bytes { .. }
        | ValueType::Decimal(_)
        | ValueType::Param { .. }
        | ValueType::JsonObject(_)
        | ValueType::Inductive { .. } => Part::Fixed(fold.fixed(ty, &group.scope)?),
    })
}

/// The fields of a member of `group`, each read as a part of its node.
fn member_fields(
    fields: &[(String, ValueType)],
    fold: Fold,
    group: &ScopedGroup,
) -> Result<Fields, SizeError> {
    let mut out = Vec::with_capacity(fields.len());
    for (id, ty) in fields {
        let field = match ty {
            ValueType::Optional { elem }
                if fold.leaves_out_absent_fields() && holds_member(elem, group) =>
            {
                Field {
                    key: fold.key(id),
                    part: part(elem, fold, group)?,
                    left_out_when_absent: true,
                }
            }
            _ => Field {
                key: fold.key(id),
                part: part(ty, fold, group)?,
                left_out_when_absent: false,
            },
        };
        out.push(field);
    }
    Ok(Fields::new(out))
}

/// The forms of every member of `group`, in its order.
fn forms(group: &ScopedGroup, fold: Fold) -> Result<Vec<Forms>, SizeError> {
    let mut out = Vec::with_capacity(group.members.len());
    for member in &group.members {
        let forms = match &member.body {
            GroupBody::Record { fields } => {
                vec![(Wrap::Record, member_fields(fields, fold, group)?)]
            }
            GroupBody::Union { tag, cases, .. } => {
                let mut forms = Vec::with_capacity(cases.len());
                for case in cases {
                    let fields = match case.record.as_deref() {
                        None => Fields::new(Vec::new()),
                        // A case of a record member holds the record's fields
                        // in the union's own node (docs/adr/0164, D2).
                        Some(record) => match group.record_member(record) {
                            Some(fields) => member_fields(fields, fold, group)?,
                            None => imported_fields(record, fold, group)?,
                        },
                    };
                    let wrap = Wrap::Case {
                        tag: tag.clone(),
                        case: case.clone(),
                    };
                    forms.push((wrap, fields));
                }
                forms
            }
        };
        out.push(Forms(forms));
    }
    Ok(out)
}

/// The fields of the record an import of `group`'s document names `alias`,
/// which hold no member of the document, each read in the record's own scope.
fn imported_fields(alias: &str, fold: Fold, group: &ScopedGroup) -> Result<Fields, SizeError> {
    let env: &dyn TypeEnv = &group.scope;
    let fields = env
        .record_fields(alias)
        .ok_or_else(|| SizeError::Unresolved {
            alias: alias.to_string(),
        })?;
    let inner = env.record_scope(alias).unwrap_or(env);
    let mut out = Vec::with_capacity(fields.len());
    for (id, ty) in &fields {
        out.push(Field {
            key: fold.key(id),
            part: Part::Fixed(fold.fixed(ty, inner)?),
            left_out_when_absent: false,
        });
    }
    Ok(Fields::new(out))
}

/// Each member's answers of exactly `k` nodes for every `k` up to `bound`,
/// its children read from `below`, or from the answers being made where no
/// depth bound sets them apart.
fn pass(
    template: &[Forms],
    fold: Fold,
    bound: usize,
    below: Option<&[Column]>,
) -> Result<Vec<Column>, SizeError> {
    let mut members = template.to_vec();
    // No member's value holds no node.
    let mut columns: Vec<Column> = vec![vec![None]; members.len()];
    for j in 0..bound {
        let read: &[Column] = below.unwrap_or(columns.as_slice());
        for member in &mut members {
            member.extend(j, fold, read)?;
        }
        let mut next = Vec::with_capacity(members.len());
        for member in &members {
            next.push(member.node(j, fold)?);
        }
        for (column, answer) in columns.iter_mut().zip(next) {
            column.push(answer);
        }
    }
    Ok(columns)
}

/// The largest answer of `fold` over the terms of the member `ty`, a use of a
/// member of an inductive document, holds: at most `nodes` nodes and, where
/// `depth` is stated, at most `depth` levels.
pub(super) fn largest(
    ty: &ValueType,
    alias: &str,
    nodes: u32,
    depth: Option<u32>,
    fold: Fold,
    env: &dyn TypeEnv,
) -> Result<u64, SizeError> {
    let member = env.member(alias).ok_or_else(|| SizeError::Unresolved {
        alias: alias.to_string(),
    })?;
    let group = &member.group;
    let bound = usize::try_from(nodes).map_err(|_| SizeError::Overflow)?;
    let template = forms(group, fold)?;
    // No path of a term of `bound` nodes holds more than `bound`, so a depth
    // bound of at least the node bound bounds nothing more.
    let levels = depth
        .and_then(|depth| usize::try_from(depth).ok())
        .filter(|&levels| levels < bound);
    let columns = match levels {
        None => pass(&template, fold, bound, None)?,
        Some(levels) => {
            // A term of no level holds no node.
            let mut below: Vec<Column> = vec![vec![None; bound + 1]; group.members.len()];
            for _ in 0..levels {
                below = pass(&template, fold, bound, Some(below.as_slice()))?;
            }
            below
        }
    };
    columns[member.at]
        .iter()
        .copied()
        .max()
        .flatten()
        .ok_or_else(|| SizeError::NoValue {
            place: ty.to_string(),
        })
}
