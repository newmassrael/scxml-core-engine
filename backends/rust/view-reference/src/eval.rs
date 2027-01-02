// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The plan of a view evaluated from scratch and naively (docs/adr/0151, D11):
//! every join a nested loop, every group a full pass, every order a sort.
//!
//! A relation of a plan lifted over its viewers is one partition of rows per
//! kept viewer (D6); a plan with no viewer has one partition. A scan gives
//! every row of its table to each partition, and its filter keeps, in each, the
//! rows that partition's viewer may read; a join meets each viewer's rows of its
//! left side with the partitions of its right side [`lifted::partners`] names;
//! and every other operator maps each partition by itself, so a where, a
//! select, a group, an order and a cut are each a function of one viewer's
//! rows. No plan is evaluated that [`admits`] refuses: that rule and
//! [`lifted::partners`] are what T1 is proved of (D7). The value for a viewer
//! is the record of its first rows in the order, at most the bound, and the
//! count of them all (`rows` and `total`, D2).

use core::cmp::Ordering;
use std::collections::BTreeMap;

use crate::expr::{truth, Env, Expr, ExprError};
use crate::float::ExactSum;
use crate::lifted;
use crate::page::{first_after, looked_at, seek_terms};
use crate::plan::{
    Aggregate, Body, Input, Operator, OrderKey, Page, Parameter, Plan, Query, Source, Summed, Test,
    Viewer, Visibility,
};
use crate::relations::{self, Derived};
use crate::value::{compare, Value};
use sce_json_text::object;

/// The name a lifted plan's rows carry their viewer by (D6).
pub const VIEWER: &str = "_viewer";

/// Why a plan has no value over an input: the input is not one of the plan's
/// tables, or the plan is not one the build makes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EvalError(pub String);

impl std::fmt::Display for EvalError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for EvalError {}

impl From<ExprError> for EvalError {
    fn from(error: ExprError) -> Self {
        Self(error.0)
    }
}

/// A relation: one partition of rows per kept viewer.
type Partitions = Vec<Vec<Env>>;

/// Rows, each with the values of the keys of an order.
type Keyed = Vec<(Vec<Value>, Env)>;

/// The plan `steps`, lifted over its viewers where `lifted` says so, held to the
/// rule T1 rests on (D6, D7): the first operator [`lifted::refusal_at`] refuses,
/// in the order of the operators, or none. The build holds every plan it makes
/// to it, and the evaluator evaluates no plan it refuses. Its walk is the checked
/// caller of `lifted.rs`, proved to admit only the plans the specification's
/// rule admits.
pub fn admits(steps: &[lifted::Step], lifted: bool) -> Result<(), lifted::Refusal> {
    for at in 0..steps.len() {
        if let Some(refused) = lifted::refusal_at(steps, at, lifted) {
            return Err(refused);
        }
    }
    Ok(())
}

/// The value of the view `plan` over `input`: for each viewer `input` keeps,
/// in its order, the viewer's value; one value where the view has no viewer.
pub fn evaluate(plan: &Plan, input: &Input) -> Result<Vec<Value>, EvalError> {
    Evaluator::new(plan, input, String::new())?.values()
}

/// A read of a page of a view (docs/adr/0194, D4): the value of each of the
/// view's parameters, by its name; the seek key the page is read after, a
/// record of the view's `after` record, where one is; and the most rows it
/// asks for.
#[derive(Debug, Clone, Default)]
pub struct PageRead {
    pub values: BTreeMap<String, Value>,
    pub after: Option<Value>,
    pub limit: u64,
}

/// The page `read` of the view `plan` over `input`, by its meaning
/// (docs/adr/0194, D3, D4 and D9): the query with the values in place, each
/// parameter's selection made where its conjunct stands, evaluated naively;
/// its rows in the order, those whose seek key is after `after`, the first
/// `min(limit, bound)` of them; the count of all its rows; and the seek key of
/// the last row read where a row follows it. One page per viewer `input` keeps,
/// in its order; one where the view has no viewer.
pub fn evaluate_page(plan: &Plan, input: &Input, read: &PageRead) -> Result<Vec<Value>, EvalError> {
    Evaluator::new(plan, input, String::new())?.page(read, false)
}

/// The page `read` of the view `plan` over `input` as the arrangement the build
/// keeps answers it (docs/adr/0194, D3 and D5): the plan with no selection, every
/// binding's rows at once, of which the rows whose carried columns hold the
/// values read are taken, then sought as [`evaluate_page`] seeks. T3 says the two
/// are one page.
pub fn arranged_page(plan: &Plan, input: &Input, read: &PageRead) -> Result<Vec<Value>, EvalError> {
    Evaluator::new(plan, input, String::new())?.page(read, true)
}

/// What one viewer may read of the tables of a view: each table's rows the
/// viewer may read, by the table's name, in the order the input holds them.
pub type Readable = BTreeMap<String, Vec<Value>>;

/// What each viewer `input` keeps may read of the tables the query `plan`
/// reads (`Vis` of D7), in the order `input` keeps them: a filtered table's
/// rows the viewer may read, and a public one whole. A table of another view's
/// value is that view's, of which its own statement speaks.
pub fn readable(plan: &Plan, input: &Input) -> Result<Vec<Readable>, EvalError> {
    let evaluator = Evaluator::new(plan, input, String::new())?;
    let Body::Query(query) = &plan.body else {
        return Err(EvalError(format!(
            "{} is a document of relations, which a viewer reads only through a view",
            plan.view
        )));
    };
    (0..evaluator.count(query))
        .map(|k| -> Result<Readable, EvalError> {
            let mut read = Readable::new();
            for (at, table) in query.tables.iter().enumerate() {
                if let Source::View { .. } = table.source {
                    continue;
                }
                let alias = scan_alias(query, at)?;
                let rows = input
                    .tables
                    .get(&table.name)
                    .ok_or_else(|| EvalError(format!("the table {} is not given", table.name)))?;
                let mut kept = Vec::new();
                for row in rows {
                    let env = Env::from([(alias.to_string(), row.clone())]);
                    if evaluator.visible(query, at, alias, k, &env)? {
                        kept.push(row.clone());
                    }
                }
                read.insert(table.name.clone(), kept);
            }
            Ok(read)
        })
        .collect()
}

struct Evaluator<'a> {
    plan: &'a Plan,
    input: &'a Input,
    /// What the names of this plan's tables are prefixed by in the input: the
    /// aliases of the imports that read it, each with a dot.
    prefix: String,
    /// What each document of relations the plan reads derives, by its alias.
    derived: BTreeMap<String, Derived>,
}

impl<'a> Evaluator<'a> {
    fn new(plan: &'a Plan, input: &'a Input, prefix: String) -> Result<Self, EvalError> {
        let mut derived = BTreeMap::new();
        for (alias, read) in &plan.reads {
            if let Body::Relations(relations) = &read.body {
                let name = format!("{prefix}{alias}.{}", relations.tuples);
                let rows = input
                    .tables
                    .get(&name)
                    .ok_or_else(|| EvalError(format!("the table {name} is not given")))?;
                derived.insert(alias.clone(), relations::derive(relations, rows)?);
            }
        }
        Ok(Self {
            plan,
            input,
            prefix,
            derived,
        })
    }

    fn values(&self) -> Result<Vec<Value>, EvalError> {
        match &self.plan.body {
            Body::Query(query) => self.query(query),
            Body::Relations(_) => Err(EvalError(format!(
                "{} is a document of relations, which a view reads through a filter and which \
                 has no value of its own",
                self.plan.view
            ))),
        }
    }

    /// The partitions a relation of `query` has.
    fn count(&self, query: &Query) -> usize {
        if query.lifted {
            self.input.viewers.len()
        } else {
            1
        }
    }

    /// Every operator of `query`, evaluated in order. Where `values` are given,
    /// the rows of the operator each parameter's conjunct was read over are
    /// those its selection keeps: the query with the values in place
    /// (docs/adr/0194, D3).
    fn operators(
        &self,
        query: &Query,
        values: Option<&BTreeMap<String, Value>>,
    ) -> Result<Vec<Partitions>, EvalError> {
        let steps: Vec<lifted::Step> = query.operators.iter().map(Operator::step).collect();
        admits(&steps, query.lifted).map_err(|refusal| {
            EvalError(format!(
                "the plan of {} is not one the build makes: {refusal:?}",
                self.plan.view
            ))
        })?;
        let mut done: Vec<Partitions> = Vec::with_capacity(query.operators.len());
        for (at, operator) in query.operators.iter().enumerate() {
            let mut relation = self.operator(query, operator, &done)?;
            if let Some(values) = values {
                for parameter in query.parameters.iter().filter(|p| p.at == at) {
                    // A search selects no rows here: which rows a read looks at
                    // is said of the rows it is made over (`paged`).
                    let Some(cond) = compared(parameter, &parameter.column, values)? else {
                        continue;
                    };
                    relation = relation
                        .iter()
                        .map(|rows| kept(rows, &cond))
                        .collect::<Result<Partitions, EvalError>>()?;
                }
            }
            done.push(relation);
        }
        Ok(done)
    }

    fn query(&self, query: &Query) -> Result<Vec<Value>, EvalError> {
        let done = self.operators(query, None)?;
        // A view read by pages without parameters has its first page as its
        // value (docs/adr/0194, D4); one with parameters has a page per binding.
        let (rows_at, bound) = match (query.operators.get(query.output), &query.page) {
            (Some(Operator::Cut { input, bound }), None) => (*input, *bound),
            (Some(Operator::Order { .. }), Some(page)) if query.parameters.is_empty() => {
                (query.output, page.bound)
            }
            (Some(Operator::Order { .. }), Some(_)) => {
                return Err(EvalError(format!(
                    "{} declares parameters, so its value is a page of a binding of them, which \
                     a read of a page names (docs/adr/0194, D4)",
                    self.plan.view
                )))
            }
            _ => {
                return Err(EvalError(format!(
                    "the output of {} is no cut of an order",
                    self.plan.view
                )))
            }
        };
        Ok(done[rows_at]
            .iter()
            .map(|rows| {
                let kept = rows
                    .iter()
                    .take(bound as usize)
                    .map(|row| record(&query.result_fields, row))
                    .collect();
                Value::Record(vec![
                    ("rows".into(), Value::List(kept)),
                    ("total".into(), Value::Int(rows.len() as i128)),
                ])
            })
            .collect())
    }

    /// The page `read` of each partition of the view, its query's rows those of the
    /// query with the values in place, or, where `arranged` says so, those of the
    /// plan with no selection whose carried columns hold the values.
    fn page(&self, read: &PageRead, arranged: bool) -> Result<Vec<Value>, EvalError> {
        let view = &self.plan.view;
        let Body::Query(query) = &self.plan.body else {
            return Err(EvalError(format!(
                "{view} is a document of relations, read by no page"
            )));
        };
        let Some(page) = &query.page else {
            return Err(EvalError(format!("{view} declares no page")));
        };
        let Some(Operator::Order { by, .. }) = query.operators.get(query.output) else {
            return Err(EvalError(format!("the output of {view} is no order")));
        };
        let done = self.operators(query, (!arranged).then_some(&read.values))?;
        done[query.output]
            .iter()
            .enumerate()
            .map(|(k, rows)| -> Result<Value, EvalError> {
                // A value the viewer may not name is as one no row has.
                let rows = if !self.names(query, k, read)? {
                    Vec::new()
                } else if arranged {
                    let mut rows = rows.clone();
                    for parameter in &query.parameters {
                        let column = Expr::name(&parameter.carried);
                        if let Some(cond) = compared(parameter, &column, &read.values)? {
                            rows = kept(&rows, &cond)?;
                        }
                    }
                    rows
                } else {
                    rows.clone()
                };
                self.paged(query, page, by, &rows, read)
            })
            .collect()
    }

    /// Whether the viewer at `k` stands in the relation of every parameter of `query`
    /// that states one to the value `read` supplies of it (docs/adr/0194, the
    /// amendment of 2026-12-27, A4).
    fn names(&self, query: &Query, k: usize, read: &PageRead) -> Result<bool, EvalError> {
        for parameter in &query.parameters {
            let Some(visible) = &parameter.visible else {
                continue;
            };
            let value = value_of(parameter, &read.values)?;
            let derived = self.derived.get(&visible.relations).ok_or_else(|| {
                EvalError(format!("the relations {} are not read", visible.relations))
            })?;
            let (viewer_type, viewer) = self.principal(k)?;
            if !derived.stands(
                &viewer_type,
                &viewer,
                &visible.object_type,
                value,
                &visible.relation,
            ) {
                return Ok(false);
            }
        }
        Ok(true)
    }

    /// The type and the identity of the viewer at `k`, of a view that names a relation.
    fn principal(&self, k: usize) -> Result<(String, Value), EvalError> {
        let viewer = self.plan.viewer.as_ref().ok_or_else(|| {
            EvalError(format!("{} names a relation and no viewer", self.plan.view))
        })?;
        let given = &self.input.viewers[k];
        match viewer {
            Viewer::Of(ty) => Ok((ty.clone(), given.clone())),
            Viewer::Principal { kinds } => match given.field("kind") {
                Value::Text(kind) if kinds.contains(&kind) => Ok((kind, given.field("id"))),
                _ => Err(EvalError(format!(
                    "the viewer {given:?} is of no kind {} names",
                    self.plan.view
                ))),
            },
        }
    }

    /// The page `read` of `rows`, a binding's rows in the order `by`: those
    /// whose seek key is after the key read, the first `min(limit, bound)` of
    /// them, the count of them all, and the seek key of the last row read where
    /// a row follows it (docs/adr/0194, D4). Where a parameter asks for members of
    /// a JSON object, the rows after the key read that are looked at are those of
    /// one list of [`searched`], up to `examines` of them, those with every
    /// member asked for are shown, and the last row looked at is the one a row of
    /// the list follows (the amendment of 2026-12-31, B2).
    fn paged(
        &self,
        query: &Query,
        page: &Page,
        by: &[OrderKey],
        rows: &[Env],
        read: &PageRead,
    ) -> Result<Value, EvalError> {
        let record_of = |alias: &str| {
            self.plan
                .records
                .get(alias)
                .ok_or_else(|| EvalError(format!("the plan names no record {alias}")))
        };
        let after_fields = record_of(&page.after)?;
        let appended = by
            .len()
            .checked_sub(page.fixed + page.written)
            .ok_or_else(|| EvalError("the order is shorter than its seek key".into()))?;
        let (first, end) = seek_terms(page.fixed, page.written, appended);
        let terms = &by[first..end];
        let names = terms
            .iter()
            .map(|term| match &term.expr {
                Expr::Name { path } if path.len() == 1 => Ok(path[0].clone()),
                _ => Err(EvalError(
                    "a key of a seek key names no column of the result".into(),
                )),
            })
            .collect::<Result<Vec<String>, EvalError>>()?;
        let start = match &read.after {
            None => 0,
            Some(after) => {
                let after_cmp = rows
                    .iter()
                    .map(|row| -> Result<i8, EvalError> {
                        let mut order = Ordering::Equal;
                        for (term, name) in terms.iter().zip(&names) {
                            order = by_key(term, &term.expr.eval(row)?, &after.field(name));
                            if order != Ordering::Equal {
                                break;
                            }
                        }
                        Ok(match order {
                            Ordering::Less => -1,
                            Ordering::Equal => 0,
                            Ordering::Greater => 1,
                        })
                    })
                    .collect::<Result<Vec<i8>, EvalError>>()?;
                first_after(&after_cmp, 0, after_cmp.len())
            }
        };
        let asked = usize::try_from(read.limit.min(u64::from(page.bound))).unwrap_or(usize::MAX);
        let rest = &rows[start..];
        let search = query
            .parameters
            .iter()
            .find(|parameter| parameter.test == Test::Contains);
        let (list, examines) = match (search, page.examines) {
            (None, None) => (rest.iter().map(|row| (row, true)).collect(), usize::MAX),
            (Some(search), Some(examines)) => (
                searched(rest, search, &read.values)?,
                usize::try_from(examines).unwrap_or(usize::MAX),
            ),
            _ => {
                return Err(EvalError(format!(
                    "{} searches the members of a JSON object and states no bound of the rows a \
                     read looks at, or states one and searches none (docs/adr/0194, the \
                     amendment of 2026-12-31, B2)",
                    self.plan.view
                )))
            }
        };
        let shows: Vec<bool> = list.iter().map(|(_, shown)| *shown).collect();
        let looked = looked_at(&shows, asked, examines);
        let next = match list[..looked].last() {
            Some((last, _)) if looked < list.len() => Value::Record(
                after_fields
                    .iter()
                    .map(|(name, _)| {
                        (
                            name.clone(),
                            last.get(name).cloned().unwrap_or(Value::Absent),
                        )
                    })
                    .collect(),
            ),
            _ => Value::Absent,
        };
        let mut parts = vec![
            (
                "rows".to_string(),
                Value::List(
                    list[..looked]
                        .iter()
                        .filter(|(_, shown)| *shown)
                        .map(|(row, _)| record(&query.result_fields, row))
                        .collect(),
                ),
            ),
            ("total".to_string(), Value::Int(rows.len() as i128)),
            ("next".to_string(), next),
        ];
        let fields = record_of(&page.record)?;
        Ok(Value::Record(
            fields
                .iter()
                .filter_map(|(name, _)| {
                    let at = parts.iter().position(|(part, _)| part == name)?;
                    Some(parts.swap_remove(at))
                })
                .collect(),
        ))
    }

    fn operator(
        &self,
        query: &Query,
        operator: &Operator,
        done: &[Partitions],
    ) -> Result<Partitions, EvalError> {
        let count = self.count(query);
        match operator {
            Operator::Scan { table, alias } => self.scan(query, *table, alias, count),
            Operator::Filter { input, table } => {
                let alias = scan_alias(query, *table)?;
                let mut parts = Vec::with_capacity(count);
                for (k, rows) in done[*input].iter().enumerate() {
                    let mut kept = Vec::new();
                    for row in rows {
                        if self.visible(query, *table, alias, k, row)? {
                            let mut row = row.clone();
                            if query.lifted {
                                row.insert(VIEWER.into(), self.input.viewers[k].clone());
                            }
                            kept.push(row);
                        }
                    }
                    parts.push(kept);
                }
                Ok(parts)
            }
            Operator::Join {
                left,
                right,
                outer,
                on,
                on_viewers,
            } => {
                let carries = !lifted::is_scan(query.operators[*right].step());
                let absent = aliases(query, *right);
                let mut parts = Vec::with_capacity(count);
                for (k, lefts) in done[*left].iter().enumerate() {
                    let (first, end) = lifted::partners(count, k, *on_viewers, carries);
                    let rights: Vec<&Env> = done[*right][first..end].iter().flatten().collect();
                    let mut joined = Vec::new();
                    for l in lefts {
                        let mut met = false;
                        for r in &rights {
                            let row = merged(l, r);
                            if truth(&on.eval(&row)?)? {
                                joined.push(row);
                                met = true;
                            }
                        }
                        if !met && *outer {
                            let mut row = l.clone();
                            for alias in &absent {
                                row.insert(alias.clone(), Value::Absent);
                            }
                            joined.push(row);
                        }
                    }
                    parts.push(joined);
                }
                Ok(parts)
            }
            Operator::Where { input, cond } => {
                done[*input].iter().map(|rows| kept(rows, cond)).collect()
            }
            Operator::Select { input, fields } => done[*input]
                .iter()
                .map(|rows| -> Result<Vec<Env>, EvalError> {
                    rows.iter()
                        .map(|row| -> Result<Env, EvalError> {
                            let mut out = carried(row);
                            for (name, expr) in fields {
                                out.insert(name.clone(), expr.eval(row)?);
                            }
                            Ok(out)
                        })
                        .collect()
                })
                .collect(),
            Operator::Group { input, by, outputs } => done[*input]
                .iter()
                .map(|rows| group(rows, by, outputs))
                .collect(),
            Operator::Order { input, by } => {
                done[*input].iter().map(|rows| ordered(rows, by)).collect()
            }
            Operator::Cut { input, bound } => Ok(done[*input]
                .iter()
                .map(|rows| rows.iter().take(*bound as usize).cloned().collect())
                .collect()),
        }
    }

    /// Every row of the table at `table`, named by `alias`, in each partition.
    fn scan(
        &self,
        query: &Query,
        table: usize,
        alias: &str,
        count: usize,
    ) -> Result<Partitions, EvalError> {
        let table = &query.tables[table];
        match &table.source {
            Source::Map { .. } | Source::Set { .. } => {
                let name = format!("{}{}", self.prefix, table.name);
                let rows = self
                    .input
                    .tables
                    .get(&name)
                    .ok_or_else(|| EvalError(format!("the table {name} is not given")))?;
                let envs: Vec<Env> = rows
                    .iter()
                    .map(|row| Env::from([(alias.to_string(), row.clone())]))
                    .collect();
                Ok(vec![envs; count])
            }
            Source::View { view } => {
                let read = self
                    .plan
                    .reads
                    .iter()
                    .find(|(name, _)| name == view)
                    .map(|(_, plan)| plan)
                    .ok_or_else(|| EvalError(format!("the view {view} is not read")))?;
                let values = Evaluator::new(read, self.input, format!("{}{view}.", self.prefix))?
                    .values()?;
                (0..count)
                    .map(|k| -> Result<Vec<Env>, EvalError> {
                        let value = values
                            .get(if values.len() == 1 { 0 } else { k })
                            .ok_or_else(|| EvalError(format!("the view {view} has no value")))?;
                        let Value::List(rows) = value.field("rows") else {
                            return Err(EvalError(format!("the value of {view} holds no rows")));
                        };
                        Ok(rows
                            .into_iter()
                            .map(|row| {
                                Env::from([(
                                    alias.to_string(),
                                    Value::Record(vec![("row".into(), row)]),
                                )])
                            })
                            .collect())
                    })
                    .collect()
            }
        }
    }

    /// Whether the viewer of the partition `k` may read `row` as a row of the
    /// table at `table`, which it names by `alias` (D6, D9).
    fn visible(
        &self,
        query: &Query,
        table: usize,
        alias: &str,
        k: usize,
        row: &Env,
    ) -> Result<bool, EvalError> {
        let Visibility::Relation {
            relations,
            relation,
            object_type,
            object,
            at,
        } = &query.tables[table].visibility
        else {
            return Ok(true);
        };
        // A row that holds no row of the table, the right side of a left join
        // that met none, holds nothing of it to keep from the viewer.
        let read = row.get(alias).cloned().unwrap_or(Value::Absent);
        if !read.is_present() {
            return Ok(true);
        }
        let own = Env::from([
            ("key".to_string(), read.field("key")),
            ("row".to_string(), read.field("row")),
        ]);
        let (viewer_type, viewer) = self.principal(k)?;
        let derived = self
            .derived
            .get(relations)
            .ok_or_else(|| EvalError(format!("the relations {relations} are not read")))?;
        let object = object.eval(&own)?;
        if !derived.stands(&viewer_type, &viewer, object_type, &object, relation) {
            return Ok(false);
        }
        let Some(at) = at else {
            return Ok(true);
        };
        let followed = self.input.followed.get(relations).ok_or_else(|| {
            EvalError(format!(
                "the position the relations {relations} were followed to is not given"
            ))
        })?;
        match at.eval(&own)? {
            Value::Int(written) => Ok(written <= i128::from(*followed)),
            other => Err(EvalError(format!("the position {other:?} is no integer"))),
        }
    }
}

/// The value read of `parameter`.
fn value_of<'v>(
    parameter: &Parameter,
    values: &'v BTreeMap<String, Value>,
) -> Result<&'v Value, EvalError> {
    values.get(&parameter.name).ok_or_else(|| {
        EvalError(format!(
            "no value of the parameter {} is read",
            parameter.name
        ))
    })
}

/// The condition `parameter` puts on the column `column` with its value of
/// `values` in place, or `None` where it is a search.
fn compared(
    parameter: &Parameter,
    column: &Expr,
    values: &BTreeMap<String, Value>,
) -> Result<Option<Expr>, EvalError> {
    let value = value_of(parameter, values)?;
    Ok(match parameter.test {
        Test::Compared(op) => Some(Expr::Binary {
            op,
            left: Box::new(column.clone()),
            right: Box::new(Expr::Literal {
                value: value.clone(),
            }),
        }),
        Test::Contains => None,
    })
}

/// The list of `rows` a read that asks `search` looks at, each with whether it is
/// shown, which is whether its object has every member asked for (docs/adr/0194,
/// the amendment of 2026-12-31, B2): of the lists of the rows that have one member
/// asked for, the shortest, and of two as short the one whose member is named
/// first; and every row where no member is asked for.
fn searched<'r>(
    rows: &'r [Env],
    search: &Parameter,
    values: &BTreeMap<String, Value>,
) -> Result<Vec<(&'r Env, bool)>, EvalError> {
    let text = |value: &Value| match value {
        Value::Text(text) => Ok(text.clone()),
        other => Err(EvalError(format!(
            "the parameter {} is searched for by {other:?}, which is no JSON object",
            search.name
        ))),
    };
    let asked = text(value_of(search, values)?)?;
    let held = rows
        .iter()
        .map(|row| match row.get(&search.carried) {
            Some(object) => Ok((row, text(object)?)),
            None => Err(EvalError(format!(
                "a row carries no column {}",
                search.carried
            ))),
        })
        .collect::<Result<Vec<(&Env, String)>, EvalError>>()?;
    // The members stand in the order of their names, and the first of several
    // lists as short is the one kept.
    let shortest = object::members(&asked)
        .map(|(name, value)| {
            let one = format!("{{{name}:{value}}}");
            held.iter()
                .filter(|(_, object)| object::contains(object, &one))
                .collect::<Vec<_>>()
        })
        .min_by_key(Vec::len)
        .unwrap_or_else(|| held.iter().collect());
    Ok(shortest
        .into_iter()
        .map(|(row, object)| (*row, object::contains(object, &asked)))
        .collect())
}

/// The rows of `rows` `cond` holds of, in their order.
fn kept(rows: &[Env], cond: &Expr) -> Result<Vec<Env>, EvalError> {
    let mut kept = Vec::new();
    for row in rows {
        if truth(&cond.eval(row)?)? {
            kept.push(row.clone());
        }
    }
    Ok(kept)
}

/// The alias the scan of the table at `table` names its rows by.
fn scan_alias(query: &Query, table: usize) -> Result<&str, EvalError> {
    query
        .operators
        .iter()
        .find_map(|op| match op {
            Operator::Scan {
                table: scanned,
                alias,
            } if *scanned == table => Some(alias.as_str()),
            _ => None,
        })
        .ok_or_else(|| EvalError(format!("no scan reads the table at {table}")))
}

/// The aliases the rows of the operator at `at` hold.
fn aliases(query: &Query, at: usize) -> Vec<String> {
    match &query.operators[at] {
        Operator::Scan { alias, .. } => vec![alias.clone()],
        Operator::Filter { input, .. }
        | Operator::Where { input, .. }
        | Operator::Order { input, .. }
        | Operator::Cut { input, .. } => aliases(query, *input),
        Operator::Join { left, right, .. } => {
            let mut all = aliases(query, *left);
            all.extend(aliases(query, *right));
            all
        }
        Operator::Group { .. } | Operator::Select { .. } => Vec::new(),
    }
}

/// A row of a join: the left row's names, and the right row's beside them.
fn merged(left: &Env, right: &Env) -> Env {
    let mut row = left.clone();
    for (name, value) in right {
        row.entry(name.clone()).or_insert_with(|| value.clone());
    }
    row
}

/// What a projection of `row` carries over: its viewer.
fn carried(row: &Env) -> Env {
    row.get(VIEWER)
        .map(|viewer| Env::from([(VIEWER.to_string(), viewer.clone())]))
        .unwrap_or_default()
}

/// The record of the fields `fields` of the row `row`.
fn record(fields: &[String], row: &Env) -> Value {
    Value::Record(
        fields
            .iter()
            .map(|field| {
                (
                    field.clone(),
                    row.get(field).cloned().unwrap_or(Value::Absent),
                )
            })
            .collect(),
    )
}

/// Two values of an order's key `key`: an absent one where `absent_first`
/// puts it, and two present ones by D2's comparison, reversed under `desc`.
fn by_key(key: &OrderKey, a: &Value, b: &Value) -> Ordering {
    match (a.is_present(), b.is_present()) {
        (false, false) => Ordering::Equal,
        (false, true) => {
            if key.absent_first {
                Ordering::Less
            } else {
                Ordering::Greater
            }
        }
        (true, false) => {
            if key.absent_first {
                Ordering::Greater
            } else {
                Ordering::Less
            }
        }
        (true, true) => {
            let order = compare(a, b);
            if key.descending {
                order.reverse()
            } else {
                order
            }
        }
    }
}

/// `rows` in the total order of `by`.
fn ordered(rows: &[Env], by: &[OrderKey]) -> Result<Vec<Env>, EvalError> {
    let mut keyed = rows
        .iter()
        .map(|row| -> Result<(Vec<Value>, Env), EvalError> {
            let keys = by
                .iter()
                .map(|key| key.expr.eval(row))
                .collect::<Result<Vec<Value>, ExprError>>()?;
            Ok((keys, row.clone()))
        })
        .collect::<Result<Keyed, EvalError>>()?;
    keyed.sort_by(|(a, _), (b, _)| {
        by.iter()
            .zip(a.iter().zip(b.iter()))
            .map(|(key, (a, b))| by_key(key, a, b))
            .find(|order| *order != Ordering::Equal)
            .unwrap_or(Ordering::Equal)
    });
    Ok(keyed.into_iter().map(|(_, row)| row).collect())
}

/// The values of `expr` over `rows` that are there.
fn present(rows: &[Env], expr: &Expr) -> Result<Vec<Value>, EvalError> {
    let mut values = Vec::new();
    for row in rows {
        let value = expr.eval(row)?;
        if value.is_present() {
            values.push(value);
        }
    }
    Ok(values)
}

/// One row per value of `by` over `rows`, of the columns `outputs` give.
fn group(rows: &[Env], by: &[Expr], outputs: &[Aggregate]) -> Result<Vec<Env>, EvalError> {
    let mut groups: BTreeMap<Vec<Value>, Vec<Env>> = BTreeMap::new();
    for row in rows {
        let key = by
            .iter()
            .map(|expr| expr.eval(row))
            .collect::<Result<Vec<Value>, ExprError>>()?;
        groups.entry(key).or_default().push(row.clone());
    }
    let mut out = Vec::with_capacity(groups.len());
    for rows in groups.values() {
        let mut row = carried(&rows[0]);
        for output in outputs {
            let (name, value) = aggregate(rows, output)?;
            row.insert(name, value);
        }
        out.push(row);
    }
    Ok(out)
}

/// The column `output` gives of the group `rows`, which holds a row at least.
fn aggregate(rows: &[Env], output: &Aggregate) -> Result<(String, Value), EvalError> {
    Ok(match output {
        Aggregate::Field { name, expr } => (name.clone(), expr.eval(&rows[0])?),
        Aggregate::Count { name } => (name.clone(), Value::Int(rows.len() as i128)),
        Aggregate::Sum { name, expr, of } => {
            let values = present(rows, expr)?;
            let value = match of {
                Summed::Floating(format) => {
                    let mut exact = ExactSum::default();
                    for value in &values {
                        match value {
                            Value::F32(bits) => exact.take(f64::from(f32::from_bits(*bits)), 1),
                            Value::F64(bits) => exact.take(f64::from_bits(*bits), 1),
                            Value::Int(n) => exact.take(*n as f64, 1),
                            other => {
                                return Err(EvalError(format!("a sum of {other:?}")));
                            }
                        }
                    }
                    let bits = exact.rounded(*format);
                    match format {
                        crate::float::Format::Binary32 => Value::F32(bits as u32),
                        crate::float::Format::Binary64 => Value::F64(bits),
                    }
                }
                Summed::Decimal { scale } => {
                    let mut total: i128 = 0;
                    for value in &values {
                        let coefficient = match value {
                            Value::Decimal {
                                coefficient,
                                scale: of,
                            } if of == scale => *coefficient,
                            other => {
                                return Err(EvalError(format!(
                                    "a sum of decimals of {scale} fraction digits of {other:?}"
                                )));
                            }
                        };
                        total = total
                            .checked_add(coefficient)
                            .ok_or_else(|| EvalError("a sum past 128 bits".into()))?;
                    }
                    Value::Decimal {
                        coefficient: total,
                        scale: *scale,
                    }
                }
                Summed::Integer => {
                    let mut total: i128 = 0;
                    for value in &values {
                        let Value::Int(n) = value else {
                            return Err(EvalError(format!("an integer sum of {value:?}")));
                        };
                        total = total
                            .checked_add(*n)
                            .ok_or_else(|| EvalError("a sum past 128 bits".into()))?;
                    }
                    Value::Int(total)
                }
            };
            (name.clone(), value)
        }
        Aggregate::Min { name, expr } => (
            name.clone(),
            present(rows, expr)?
                .into_iter()
                .min_by(compare)
                .unwrap_or(Value::Absent),
        ),
        Aggregate::Max { name, expr } => (
            name.clone(),
            present(rows, expr)?
                .into_iter()
                .max_by(compare)
                .unwrap_or(Value::Absent),
        ),
        Aggregate::Nest {
            name,
            fields,
            order,
            bound,
        } => {
            let sorted = ordered(rows, order)?;
            let kept = sorted
                .iter()
                .take(*bound as usize)
                .map(|row| {
                    fields
                        .iter()
                        .map(|(field, expr)| -> Result<(String, Value), ExprError> {
                            Ok((field.clone(), expr.eval(row)?))
                        })
                        .collect::<Result<Vec<(String, Value)>, ExprError>>()
                        .map(Value::Record)
                })
                .collect::<Result<Vec<Value>, ExprError>>()?;
            (
                name.clone(),
                Value::Record(vec![
                    ("rows".into(), Value::List(kept)),
                    ("total".into(), Value::Int(rows.len() as i128)),
                ]),
            )
        }
    })
}
