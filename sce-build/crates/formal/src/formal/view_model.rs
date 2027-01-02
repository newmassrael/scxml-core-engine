// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The plan of a view a machine holds, as operators of TLA+ (docs/adr/0151,
//! D7, and step 4 of its order of work).
//!
//! The meaning of each operator is the reference evaluator's
//! (`sce-view-reference`), stated once in `docs/formal/View.tla` ([`MODULE`])
//! over one domain of values; this module writes a plan's operators over it,
//! for one viewer at a time: `View_<id>_<n>(d, v)` is the rows of the viewer
//! `v`'s partition at the operator `n` of the plan of the view the variable
//! `id` holds, over the machine's data `d`, and `View_<id>(d, v)` is the
//! viewer's value. A view read by pages, with parameters or none, has no one
//! value but a page of each read (docs/adr/0194, D9): its operators take the
//! values `a` of its parameters too, in their order, or `<<>>` for the query
//! that selects none, `View_<id>_Page(d, v, a, after, limit)` is a page, and
//! `View_<id>_Same(d, e, v)` says that every page two data give the viewer is
//! one. A page of a view searched by the members of a JSON object is of the rows
//! its other parameters select, and the object asked for says which of them it
//! looks at and shows (the amendment of 2026-12-31, B2). Each table is read from
//! the variable the machine binds to it, in the form of the evaluator's input; a
//! view the plan reads is written under its alias, and a document of relations as
//! the least fixed point of each stratum of its rules.
//!
//! Beside the value it writes what a self-composition holds fixed and what it
//! changes ([`super::self_composed`]): `View_<id>_Vis(d, v)`, what the viewer
//! may read of the tables (D7's `Vis`), and `View_<id>_Hidden(d, v)`, the data
//! after each removal that leaves that as it is.
//!
//! What has no translation is refused by name, never written in part: a table
//! that declares `at`, a floating value, a parameter of a type whose values the
//! model names no one of, and a shift, a ring operation, a floating conversion and a
//! bitwise operation of an expression.

use std::collections::BTreeMap;

use sce_view_reference::expr::{BinaryOp, Expr, LatticeOp, RoundOp, UnaryOp};
use sce_view_reference::page::seek_terms;
use sce_view_reference::plan::{
    Aggregate, Body, Operator, OrderKey, Page, Parameter, Plan, Query, Relations, Rewrite, Source,
    Summed, Term, Test, Viewer, Visibility,
};
use sce_view_reference::types::{Records, Type};
use sce_view_reference::Value;

use super::document_model::{is_tla_identifier, tla_string, Held};
use crate::forge::view::held::BoundTable;

/// The module the meaning of a plan is stated in, by its name and its text:
/// the module of a self-composition extends it, and every run that reads one
/// is staged with it.
pub const MODULE: (&str, &str) = ("View", checkout_file!("docs/formal/View.tla"));

/// The parts of [`MODULE`], each a constant TRUE in the rule a plan is held
/// to (`sce_view_reference::lifted`): a run gives each.
pub const PARTS: [&str; 2] = ["FilterFirst", "JoinOnViewers"];

/// The constant of [`MODULE`] that is the set of the viewers kept.
pub const VIEWERS: &str = "Viewers";

/// The constant a self-composition declares where a viewer's identity is a text
/// ([`Numbered`]): the texts one may be, each a sequence of its code points.
pub const VIEWER_TEXTS: &str = "ViewerTexts";

/// What the translation of one view a machine holds wrote.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Translated {
    /// The operators, each defined before it is read.
    pub text: String,
    /// Each variable bound to a table the plan reads through a filter of
    /// relations (D10's filtered tables), once, in the order it is met.
    pub filtered: Vec<String>,
    /// Each variable bound to a table the plan declares public, once.
    pub public: Vec<String>,
    /// Whether the view is read by pages, so that it has a page of each read and
    /// no one value.
    pub paged: bool,
    /// What a number of [`VIEWERS`] says of a viewer of the view, where a filter
    /// or a parameter names a relation of it.
    pub numbered: Option<Numbered>,
}

/// What a viewer's number says of it. A viewer is a kind and an identity, a
/// tuple's subject (docs/adr/0151, D5), and [`VIEWERS`] a set of integers, which a
/// configuration of TLC can write: the number of a viewer of the kind at `k` of
/// `kinds` kinds is `identity * kinds + k`, where the identity is the integer
/// itself or the place of a text in [`VIEWER_TEXTS`]; a place that sequence does
/// not hold is one text the machine never meets. So a view of one kind whose
/// identities are integers has them for its viewers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Numbered {
    /// How many kinds a viewer is one of.
    pub kinds: usize,
    /// Whether an identity is a text.
    pub texts: bool,
}

/// Who the viewer `v` is to the relations of a view, as the operators of the view
/// ask it.
#[derive(Debug, Clone)]
enum Subject {
    /// The kind, a text value, of the integer `v`.
    Integer(String),
    /// The operator that gives the principal `v` numbers.
    Principal(String),
}

impl Subject {
    /// Whether the viewer stands in `relation` to the object `object` of
    /// `object_type`, over the relations `derived`.
    fn stands(&self, derived: &str, object_type: &str, object: &str, relation: &str) -> String {
        match self {
            Self::Integer(kind) => {
                format!("VwStands({derived}, {kind}, v, {object_type}, {object}, {relation})")
            }
            Self::Principal(who) => {
                format!(
                    "VwPrincipalStands({derived}, {who}(v), {object_type}, {object}, {relation})"
                )
            }
        }
    }

    /// The objects of `object_type` the viewer stands in `relation` to.
    fn stood_in(&self, derived: &str, object_type: &str, relation: &str) -> String {
        match self {
            Self::Integer(kind) => {
                format!("VwStoodIn({derived}, {kind}, v, {object_type}, {relation})")
            }
            Self::Principal(who) => {
                format!("VwPrincipalStoodIn({derived}, {who}(v), {object_type}, {relation})")
            }
        }
    }
}

impl Translated {
    /// Whether a viewer of the view is told by a place in [`VIEWER_TEXTS`].
    pub fn names_texts(&self) -> bool {
        self.numbered.is_some_and(|numbered| numbered.texts)
    }

    /// That the view whose operators are named from `view` gives the viewer
    /// `viewer` over the data `first` what it does over `second`: its value, or
    /// every page of it.
    pub fn same(&self, view: &str, first: &str, second: &str, viewer: &str) -> String {
        if self.paged {
            format!("{view}_Same({first}, {second}, {viewer})")
        } else {
            format!("{view}({first}, {viewer}) = {view}({second}, {viewer})")
        }
    }
}

/// The operators of the plan `plan` of the view the variable `id` holds, its
/// tables read from the variables `tables` binds, each held as `held` says.
pub fn translate(
    id: &str,
    plan: &Plan,
    tables: &[BoundTable],
    held: &BTreeMap<String, Held>,
) -> Result<Translated, String> {
    if !is_tla_identifier(id) {
        return Err(format!("`{id}` is no identifier an operator's name holds"));
    }
    let mut writer = Writer {
        tables,
        held,
        out: Translated::default(),
        subject: None,
        filters: Vec::new(),
        named: Vec::new(),
    };
    let name = format!("View_{id}");
    if let (Some(viewer), Some((numbered, subject))) = (&plan.viewer, writer.viewer(plan, &name)?) {
        writer.out.numbered = Some(numbered);
        writer.subject = Some((viewer.clone(), subject));
    }
    writer.query_plan(plan, &[], &name)?;
    writer.vis_and_hidden(&name);
    Ok(writer.out)
}

/// The operators of a machine that holds a view with a viewer, beside each
/// view's own: `ViewFilteredRemoved(d)`, the data after the removal of any
/// one row of a table of `filtered` (D10's change), and `ViewPublished(d)`,
/// the values of the variables `published`, what the machine publishes.
pub fn machine_text(filtered: &[String], published: &[String]) -> String {
    let removed: Vec<String> = filtered
        .iter()
        .map(|variable| {
            format!(
                "{{[d EXCEPT !.{variable} = VwRemoveAt(d.{variable}, k)] : k \\in DOMAIN d.{variable}}}"
            )
        })
        .collect();
    let removed = if removed.is_empty() {
        "{}".to_string()
    } else {
        removed.join("\n    \\cup ")
    };
    let published: Vec<String> = published.iter().map(|id| format!("d.{id}")).collect();
    format!(
        "\\* The data after the removal of any one row of a table a view with a viewer\n\
         \\* reads through a filter of relations (docs/adr/0151, D10).\n\
         ViewFilteredRemoved(d) ==\n    {removed}\n\n\
         \\* What the machine publishes of its data: each variable it declares\n\
         \\* sce:direction=\"out\" and each bound to a table a view declares public\n\
         \\* (docs/adr/0151, D10).\n\
         ViewPublished(d) == {}\n\n",
        sequence(&published)
    )
}

/// A filter of relations met in the plan: the variable of its table, the
/// operators that give the table's rows, say whether a row is visible and
/// derive the relations it reads, the viewer the relations are asked of, the
/// text values of the object type and the relation it names, and the variable
/// of the tuples.
struct Filter {
    variable: String,
    rows: String,
    visible: String,
    derived: String,
    viewer: Subject,
    object_type: String,
    relation: String,
    tuples: String,
}

/// The relation a viewer must stand in to the value it names of a parameter
/// (docs/adr/0194, the amendment of 2026-12-27, A4): the operator that derives
/// it, the viewer it is asked of, the text values of the object type and the
/// relation, and the variable of the tuples.
struct NamedUnder {
    derived: String,
    viewer: Subject,
    object_type: String,
    relation: String,
    tuples: String,
}

struct Writer<'a> {
    tables: &'a [BoundTable],
    held: &'a BTreeMap<String, Held>,
    out: Translated,
    /// The viewer of the view held and who `v` is, where it names a relation of one.
    subject: Option<(Viewer, Subject)>,
    filters: Vec<Filter>,
    named: Vec<NamedUnder>,
}

impl Writer<'_> {
    fn line(&mut self, text: &str) {
        self.out.text.push_str(text);
        self.out.text.push('\n');
    }

    /// What a viewer's number says of it in the view `plan`, and who the viewer is to
    /// its relations, the operator that says so written where the number is not the
    /// identity itself; `None` where the view names no relation of a viewer.
    fn viewer(&mut self, plan: &Plan, name: &str) -> Result<Option<(Numbered, Subject)>, String> {
        let mut identities = Vec::new();
        identities_of(plan, &mut identities);
        let Some(viewer) = &plan.viewer else {
            return Ok(None);
        };
        let mut texts = None;
        for identity in identities {
            let text = named_by_a_text(identity).ok_or_else(|| {
                format!(
                    "a viewer of {} is named by neither an integer nor a text, and the model \
                     numbers the viewers of those",
                    plan.view
                )
            })?;
            if texts.is_some_and(|first| first != text) {
                return Err(format!(
                    "the documents of relations {} reads name a viewer by identities of two types",
                    plan.view
                ));
            }
            texts = Some(text);
        }
        let Some(texts) = texts else {
            return Ok(None);
        };
        let kinds: Vec<String> = match viewer {
            Viewer::Of(kind) => vec![text_value(kind)],
            Viewer::Principal { kinds } => kinds.iter().map(|kind| text_value(kind)).collect(),
        };
        let numbered = Numbered {
            kinds: kinds.len(),
            texts,
        };
        if let ([kind], false) = (kinds.as_slice(), texts) {
            return Ok(Some((numbered, Subject::Integer(kind.clone()))));
        }
        let (kind, number) = match kinds.as_slice() {
            [kind] => (kind.clone(), "v".to_string()),
            _ => {
                let arms: Vec<String> = kinds
                    .iter()
                    .enumerate()
                    .map(|(place, kind)| format!("v % {} = {place} -> {kind}", kinds.len()))
                    .collect();
                (
                    format!("(CASE {})", arms.join(" [] ")),
                    format!("(v \\div {})", kinds.len()),
                )
            }
        };
        let identity = if texts {
            format!(
                "(IF {number} \\in DOMAIN {VIEWER_TEXTS} THEN VwText({VIEWER_TEXTS}[{number}]) \
                 ELSE VwAbsent)"
            )
        } else {
            format!("VwInt({number})")
        };
        let who = format!("{name}_Who");
        self.line(&format!(
            "\\* The viewer v of {} to its relations: a kind and an identity, a tuple's subject\n\
             \\* (docs/adr/0194, the amendment of 2026-12-27, A2).\n\
             {who}(v) == <<{kind}, {identity}>>\n",
            plan.view
        ));
        Ok(Some((numbered, Subject::Principal(who))))
    }

    /// Who a relation `plan` names is asked of: the viewer of the view held, which a
    /// view it reads is of too.
    fn asked_of(&self, plan: &Plan) -> Result<Subject, String> {
        match (&plan.viewer, &self.subject) {
            (Some(viewer), Some((of, subject))) if viewer == of => Ok(subject.clone()),
            (Some(_), Some(_)) => Err(format!(
                "{} is of another viewer than the view that reads it",
                plan.view
            )),
            (None, _) | (_, None) => Err(format!("{} names a relation and no viewer", plan.view)),
        }
    }

    /// The variable bound to the table `table` of the view at `path`, and
    /// how the machine holds it.
    fn bound(&self, path: &[String], table: &str) -> Result<(String, Held), String> {
        let bound = self
            .tables
            .iter()
            .find(|bound| bound.reads == path && bound.table == table)
            .ok_or_else(|| format!("the table {} is bound to no variable", dotted(path, table)))?;
        let held = self.held.get(&bound.variable).cloned().ok_or_else(|| {
            format!(
                "the table {} is bound to `{}`, which the model holds no value of",
                dotted(path, table),
                bound.variable
            )
        })?;
        Ok((bound.variable.clone(), held))
    }

    /// The plan `plan` at `path`, its operators named from `name`.
    fn query_plan(&mut self, plan: &Plan, path: &[String], name: &str) -> Result<(), String> {
        for (alias, read) in &plan.reads {
            if !is_tla_identifier(alias) {
                return Err(format!(
                    "the alias `{alias}` is no identifier an operator's name holds"
                ));
            }
            let at: Vec<String> = path.iter().cloned().chain([alias.clone()]).collect();
            let read_name = format!("{name}_{alias}");
            match &read.body {
                Body::Relations(relations) => self.relations(relations, &at, &read_name)?,
                Body::Query(_) => self.query_plan(read, &at, &read_name)?,
            }
        }
        let Body::Query(query) = &plan.body else {
            return Err(format!(
                "{} is a document of relations, which has no value of its own",
                plan.view
            ));
        };
        self.query(plan, query, path, name)?;
        let fields: Vec<String> = query
            .result_fields
            .iter()
            .map(|field| {
                let field = tla_string(field);
                format!("<<{field}, VwAt(row, {field})>>")
            })
            .collect();
        self.line(&format!(
            "{name}_Result(row) == VwRecord({})",
            sequence(&fields)
        ));
        let (input, bound) = match (query.operators.get(query.output), &query.page) {
            (Some(Operator::Cut { input, bound }), None) => (*input, *bound),
            // A view another one reads is read as its first rows, whether or not a
            // host reads it by pages, and one with parameters is read by none.
            (Some(Operator::Order { .. }), Some(page)) if !path.is_empty() => {
                (query.output, page.bound)
            }
            (Some(Operator::Order { by, .. }), Some(page)) => {
                return self.pages(plan, query, page, by, name)
            }
            _ => return Err(format!("the output of {} is no cut of an order", plan.view)),
        };
        self.line(&format!(
            "\\* The value of {} for the viewer v over the data d.",
            plan.view
        ));
        self.line(&format!(
            "{name}(d, v) == VwCut({name}_{input}(d, v), {bound}, {name}_Result)\n"
        ));
        Ok(())
    }

    /// The operators of `query`, each `<name>_<n>(d, v)`.
    fn query(
        &mut self,
        plan: &Plan,
        query: &Query,
        path: &[String],
        name: &str,
    ) -> Result<(), String> {
        let lifted = query.lifted;
        // The values of the parameters, where there are some.
        let given = arguments(query);
        let first_join = query
            .operators
            .iter()
            .position(|operator| matches!(operator, Operator::Join { .. }));
        for (at, operator) in query.operators.iter().enumerate() {
            let body = match operator {
                Operator::Scan { table, alias } => {
                    self.scan(plan, query, path, name, *table, alias)?
                }
                Operator::Filter { input, table } => {
                    let alias = scan_alias(query, *table)?;
                    let input = format!("{name}_{input}(d, v{given})");
                    filtered(query, name, *table, alias, &input, lifted)
                }
                Operator::Join {
                    left,
                    right,
                    outer,
                    on,
                    on_viewers,
                } => {
                    let on_op = format!("{name}_On{at}");
                    self.line(&format!("{on_op}(row) == VwHolds({})", expr(on, "row")?));
                    let absent: Vec<String> = aliases(query, *right)
                        .iter()
                        .map(|alias| tla_string(alias))
                        .collect();
                    let absent = format!("{{{}}}", absent.join(", "));
                    let outer = boolean(*outer);
                    let lefts = format!("{name}_{left}(d, v{given})");
                    // docs/adr/0151, D6: a right side that carries its viewer
                    // meets the left row's viewer's rows alone; the part
                    // JoinOnViewers taken out meets every viewer's.
                    let carries = !matches!(query.operators[*right], Operator::Scan { .. });
                    let rights = if lifted && carries {
                        format!(
                            "IF {} /\\ JoinOnViewers THEN {name}_{right}(d, v{given})\n        \
                             ELSE VwFlat([k \\in DOMAIN VwViewerOrder |-> {name}_{right}(d, VwViewerOrder[k]{given})])",
                            boolean(*on_viewers)
                        )
                    } else {
                        format!("{name}_{right}(d, v{given})")
                    };
                    let joined = format!(
                        "VwJoin({lefts},\n        {rights},\n        {outer}, {absent}, {on_op})"
                    );
                    // docs/adr/0151, D6: the part FilterFirst taken out reads
                    // the first join's right side unfiltered and keeps the
                    // joined rows its filter keeps.
                    match (Some(at) == first_join, &query.operators[*right]) {
                        (true, Operator::Filter { input: scan, table })
                            if matches!(
                                query.tables[*table].visibility,
                                Visibility::Relation { .. }
                            ) =>
                        {
                            let alias = scan_alias(query, *table)?;
                            let moved = format!(
                                "VwJoin({lefts}, {name}_{scan}(d, v{given}), {outer}, {absent}, {on_op})"
                            );
                            let kept = filtered(query, name, *table, alias, &moved, lifted);
                            format!("IF FilterFirst\n    THEN {joined}\n    ELSE {kept}")
                        }
                        _ => joined,
                    }
                }
                Operator::Where { input, cond } => {
                    let cond_op = format!("{name}_Cond{at}");
                    self.line(&format!(
                        "{cond_op}(row) == VwHolds({})",
                        expr(cond, "row")?
                    ));
                    format!("VwWhere({name}_{input}(d, v{given}), {cond_op})")
                }
                Operator::Select { input, fields } => {
                    let fields_op = format!("{name}_Fields{at}");
                    let mut out = "VwCarried(row)".to_string();
                    for (field, value) in fields {
                        out = format!(
                            "VwPut({out}, {}, {})",
                            tla_string(field),
                            expr(value, "row")?
                        );
                    }
                    self.line(&format!("{fields_op}(row) == {out}"));
                    format!("VwSelect({name}_{input}(d, v{given}), {fields_op})")
                }
                Operator::Group { input, by, outputs } => {
                    let by_op = format!("{name}_By{at}");
                    let keys = by
                        .iter()
                        .map(|key| expr(key, "row"))
                        .collect::<Result<Vec<String>, String>>()?;
                    self.line(&format!("{by_op}(row) == {}", sequence(&keys)));
                    let mut out = "VwCarried(rows[1])".to_string();
                    for (number, output) in outputs.iter().enumerate() {
                        let (column, value) = self.aggregate(name, at, number, output)?;
                        out = format!("VwPut({out}, {}, {value})", tla_string(&column));
                    }
                    let out_op = format!("{name}_Out{at}");
                    self.line(&format!("{out_op}(rows) == {out}"));
                    format!("VwGrouped({name}_{input}(d, v{given}), {by_op}, {out_op})")
                }
                Operator::Order { input, by } => {
                    let keys_op = format!("{name}_Keys{at}");
                    let (keys, flags) = order_keys(by)?;
                    self.line(&format!("{keys_op}(row) == {keys}"));
                    format!("VwOrdered({name}_{input}(d, v{given}), {keys_op}, {flags})")
                }
                Operator::Cut { input, bound } => {
                    format!("VwFirst({name}_{input}(d, v{given}), {bound})")
                }
            };
            let body = self.selected(query, at, body)?;
            self.line(&format!("{name}_{at}(d, v{given}) ==\n    {body}\n"));
        }
        Ok(())
    }

    /// The rows `body` gives at the operator `at` of `query`, or, where the conjunct of
    /// a parameter was read over them, those its value selects: the query with the
    /// values `a` in place (docs/adr/0194, D3), and every row where `a` is `<<>>`. The
    /// object of a search selects none here: what it says is of a page
    /// ([`Self::page_of`]).
    fn selected(&self, query: &Query, at: usize, body: String) -> Result<String, String> {
        let conjuncts = query
            .parameters
            .iter()
            .enumerate()
            .filter(|(_, parameter)| parameter.at == at)
            .filter_map(|(place, parameter)| match parameter.test {
                Test::Contains => None,
                Test::Compared(op) => Some((place, parameter, op)),
            })
            .map(|(place, parameter, op)| {
                let comparison = match op {
                    BinaryOp::Eq => "VwEq",
                    BinaryOp::Lt => "VwLt",
                    BinaryOp::Le => "VwLe",
                    BinaryOp::Gt => "VwGt",
                    BinaryOp::Ge => "VwGe",
                    other => {
                        return Err(format!(
                            "the parameter {} stands against its column by {other:?}, which is \
                             neither a lookup nor a bound (docs/adr/0194, D2)",
                            parameter.name
                        ))
                    }
                };
                Ok(format!(
                    "VwHolds({comparison}({}, a[{}]))",
                    expr(&parameter.column, "row")?,
                    place + 1
                ))
            })
            .collect::<Result<Vec<String>, String>>()?;
        if conjuncts.is_empty() {
            return Ok(body);
        }
        Ok(format!(
            "LET given == {body}\n        \
             Asked(row) == {}\n    \
             IN IF a = <<>> THEN given ELSE VwWhere(given, Asked)",
            conjuncts.join(" /\\ ")
        ))
    }

    /// The page of the view `plan` whose order is `by`, and that every page of it is
    /// the same over two data (docs/adr/0194, D9).
    fn pages(
        &mut self,
        plan: &Plan,
        query: &Query,
        page: &Page,
        by: &[OrderKey],
        name: &str,
    ) -> Result<(), String> {
        let given = arguments(query);
        let output = query.output;
        let appended = by
            .len()
            .checked_sub(page.fixed + page.written)
            .ok_or_else(|| format!("the order of {} is shorter than its seek key", plan.view))?;
        let (first, end) = seek_terms(page.fixed, page.written, appended);
        let (keys, flags) = order_keys(&by[first..end])?;
        self.line(&format!("{name}_SeekKey(row) == {keys}"));
        let record_of = |alias: &str| {
            plan.records
                .get(alias)
                .ok_or_else(|| format!("the plan of {} names no record {alias}", plan.view))
        };
        let after: Vec<String> = record_of(&page.after)?
            .iter()
            .map(|(field, _)| {
                let field = tla_string(field);
                format!("<<{field}, VwAt(row, {field})>>")
            })
            .collect();
        self.line(&format!(
            "{name}_After(row) == VwRecord({})",
            sequence(&after)
        ));
        let rows = self.named(plan, query, name)?;
        let read = self.page_of(plan, query, page, &rows, &flags, name)?;
        let parts = record_of(&page.record)?
            .iter()
            .map(|(field, _)| match field.as_str() {
                "total" if page.examines.is_some() => Err(format!(
                    "the page of {} declares the total of a search, which no read counts \
                     (docs/adr/0194, the amendment of 2026-12-31, B2)",
                    plan.view
                )),
                "rows" | "total" | "next" => Ok(format!("<<{}, p.{field}>>", tla_string(field))),
                other => Err(format!(
                    "the page of {} declares {other}, which no page holds",
                    plan.view
                )),
            })
            .collect::<Result<Vec<String>, String>>()?;
        self.line(&format!(
            "\\* A page of {} for the viewer v over the data d (docs/adr/0194, D4).",
            plan.view
        ));
        self.line(&format!(
            "{name}_Page(d, v{given}, after, limit) ==\n    \
             LET p == {read}\n    \
             IN VwRecord({})\n",
            sequence(&parts)
        ));
        self.line(&format!(
            "\\* The keys a page is read after: none, and that of each row the binding has\n\
             \\* over the data d or the data e.\n\
             {name}_Afters(d, e, v{given}) ==\n    \
             {{<<>>}} \\cup {{{name}_SeekKey(row) : row \\in\n        \
             VwRange({name}_{output}(d, v{given})) \\cup VwRange({name}_{output}(e, v{given}))}}\n"
        ));
        let values = self.asked(plan, query, name)?;
        self.line(&format!(
            "\\* Every page of {} the viewer v reads is one over the data d and the data e.\n\
             {name}_Same(d, e, v) ==\n    \
             {values}\\A after \\in {name}_Afters(d, e, v{given}) :\n        \
             \\A limit \\in {{0, 1, {bound}, {past}}} :\n            \
             {name}_Page(d, v{given}, after, limit) = {name}_Page(e, v{given}, after, limit)\n",
            plan.view,
            bound = page.bound,
            past = u64::from(page.bound) + 1,
        ));
        self.out.paged = true;
        Ok(())
    }

    /// The page of `rows`, the rows of a binding: as the bound and the limit cut them,
    /// or, where a parameter searches the members of a JSON object, as a read of the
    /// object it names looks at them (docs/adr/0194, D4, and the amendment of
    /// 2026-12-31, B2).
    fn page_of(
        &mut self,
        plan: &Plan,
        query: &Query,
        page: &Page,
        rows: &str,
        flags: &str,
        name: &str,
    ) -> Result<String, String> {
        let search = query
            .parameters
            .iter()
            .enumerate()
            .find(|(_, parameter)| parameter.test == Test::Contains);
        let bound = page.bound;
        match (search, page.examines) {
            (None, None) => Ok(format!(
                "VwPage({rows}, {name}_SeekKey, {flags},\n                    \
                 after, limit, {bound}, {name}_Result, {name}_After)"
            )),
            (Some((place, search)), Some(examines)) => {
                self.line(&format!(
                    "\\* The object of a row whose members the parameter {} names (docs/adr/0194,\n\
                     \\* the amendment of 2026-12-31, B1).\n\
                     {name}_Object(row) == VwAt(row, {})",
                    search.name,
                    tla_string(&search.carried)
                ));
                Ok(format!(
                    "VwSearchPage({rows}, {name}_SeekKey, {flags},\n                    \
                     {name}_Object, a[{}], after, limit, {bound}, {examines}, {name}_Result, \
                     {name}_After)",
                    place + 1
                ))
            }
            _ => Err(format!(
                "{} searches the members of a JSON object and states no bound of the rows a read \
                 looks at, or states one and searches none (docs/adr/0194, the amendment of \
                 2026-12-31, B2)",
                plan.view
            )),
        }
    }

    /// The rows of a binding the viewer `v` is shown: those of the output of `query`, or
    /// none where a parameter states a relation the viewer does not stand in to the
    /// value it names (docs/adr/0194, the amendment of 2026-12-27, A4).
    fn named(&mut self, plan: &Plan, query: &Query, name: &str) -> Result<String, String> {
        let rows = format!("{name}_{}(d, v{})", query.output, arguments(query));
        let mut stands = Vec::new();
        for (place, parameter) in query.parameters.iter().enumerate() {
            let Some(visible) = &parameter.visible else {
                continue;
            };
            let under = NamedUnder {
                derived: format!("{name}_{}_Derived", visible.relations),
                viewer: self.asked_of(plan)?,
                object_type: text_value(&visible.object_type),
                relation: text_value(&visible.relation),
                tuples: self.tuples_variable(&[], &visible.relations, plan)?,
            };
            stands.push(under.viewer.stands(
                &format!("{}(d)", under.derived),
                &under.object_type,
                &format!("a[{}]", place + 1),
                &under.relation,
            ));
            self.named.push(under);
        }
        if stands.is_empty() {
            return Ok(rows);
        }
        self.line(&format!(
            "\\* Whether the viewer v may name the values a (docs/adr/0194, the amendment\n\
             \\* of 2026-12-27, A4).\n\
             {name}_Named(d, v, a) == {}",
            stands.join(" /\\ ")
        ));
        Ok(format!("IF {name}_Named(d, v, a) THEN {rows} ELSE <<>>"))
    }

    /// The operator of the values each parameter of `query` is read with, over the data
    /// `d` and `e` and every viewer's rows, and the quantifier over them; the empty text
    /// where the view has no parameter.
    fn asked(&mut self, plan: &Plan, query: &Query, name: &str) -> Result<String, String> {
        if query.parameters.is_empty() {
            return Ok(String::new());
        }
        stand_once(&query.parameters)?;
        let mut places = Vec::new();
        for (place, parameter) in query.parameters.iter().enumerate() {
            let of = format!("{name}_Values{}", place + 1);
            let (drawn, by, absent) = match parameter.test {
                Test::Contains => ("VwSearched", members_of(parameter)?.to_string(), ""),
                Test::Compared(op) => {
                    let (least, optional) = least_of(parameter, &plan.records)?;
                    let drawn = match op {
                        BinaryOp::Eq => "VwAsked",
                        _ => "VwBounds",
                    };
                    let absent = if optional { " \\cup {VwAbsent}" } else { "" };
                    (drawn, least, absent)
                }
            };
            self.line(&format!(
                "\\* What the parameter {} is read with.\n\
                 {of}(d, e) ==\n    \
                 LET rows == UNION {{VwRange({name}_{at}(x, w, <<>>)) : x \\in {{d, e}}, w \\in Viewers}}\n    \
                 IN {drawn}({{{column} : row \\in rows}}, {by}){absent}",
                parameter.name,
                at = parameter.at,
                column = expr(&parameter.column, "row")?,
            ));
            places.push((format!("a{}", place + 1), of));
        }
        let given: Vec<&str> = places.iter().map(|(value, _)| value.as_str()).collect();
        let each: Vec<String> = places
            .iter()
            .map(|(value, of)| format!("{value} \\in {of}(d, e)"))
            .collect();
        self.line(&format!(
            "{name}_Bindings(d, e) == {{<<{}>> : {}}}\n",
            given.join(", "),
            each.join(", ")
        ));
        Ok(format!("\\A a \\in {name}_Bindings(d, e) :\n        "))
    }

    /// A scan of the table at `table` named `alias`: every row of it, as the
    /// evaluator's input holds them. A table of a view's rows is the value of
    /// that view for the same viewer.
    fn scan(
        &mut self,
        plan: &Plan,
        query: &Query,
        path: &[String],
        name: &str,
        table: usize,
        alias: &str,
    ) -> Result<String, String> {
        let declared = &query.tables[table];
        let alias = tla_string(alias);
        let (variable, held) = match &declared.source {
            Source::View { view } => {
                return Ok(format!(
                    "LET rows == VwField({name}_{view}(d, v), \"rows\")[2]\n    \
                     IN [i \\in DOMAIN rows |-> [n \\in {{{alias}}} |-> VwRecord(<< <<\"row\", rows[i]>> >>)]]"
                ))
            }
            Source::Map { .. } | Source::Set { .. } => self.bound(path, &declared.name)?,
        };
        let row = match (&declared.source, &held) {
            (Source::Map { .. }, Held::Map { key, value, .. }) => format!(
                "VwRecord(<< <<\"key\", {}>>, <<\"row\", {}>> >>)",
                convert(key, &format!("d.{variable}[i][1]"), 0)?,
                convert(value, &format!("d.{variable}[i][2]"), 0)?
            ),
            (Source::Set { .. }, Held::Set { key, .. }) => format!(
                "VwRecord(<< <<\"key\", {}>> >>)",
                convert(key, &format!("d.{variable}[i]"), 0)?
            ),
            _ => {
                return Err(format!(
                    "the table {} is bound to `{variable}`, which the model holds as another \
                     kind of collection",
                    dotted(path, &declared.name)
                ))
            }
        };
        let rows = format!("{name}_Rows{table}");
        self.line(&format!(
            "\\* The rows of the table {} as the evaluator's input holds them.",
            dotted(path, &declared.name)
        ));
        self.line(&format!(
            "{rows}(d) == [i \\in DOMAIN d.{variable} |-> {row}]"
        ));
        match &declared.visibility {
            Visibility::Public => {
                if !self.out.public.contains(&variable) {
                    self.out.public.push(variable.clone());
                }
            }
            Visibility::PassedOn => {}
            Visibility::Relation {
                relations,
                relation,
                object_type,
                object,
                at,
            } => {
                if at.is_some() {
                    return Err(format!(
                        "the table {} declares `at`, the position its rows were written at, \
                         read against the position the relations were followed to, which no \
                         machine holds yet (docs/adr/0151, D9)",
                        dotted(path, &declared.name)
                    ));
                }
                let tuples = self.tuples_variable(path, relations, plan)?;
                let filter = Filter {
                    variable: variable.clone(),
                    rows: rows.clone(),
                    visible: format!("{name}_Visible{table}"),
                    derived: format!("{name}_{relations}_Derived"),
                    viewer: self.asked_of(plan)?,
                    object_type: text_value(object_type),
                    relation: text_value(relation),
                    tuples,
                };
                self.line(&format!(
                    "{}(der, v, read) ==\n    \
                     LET own == [n \\in {{\"key\", \"row\"}} |-> VwField(read, n)]\n    \
                     IN ~VwPresent(read) \\/ {}\n",
                    filter.visible,
                    filter.viewer.stands(
                        "der",
                        &filter.object_type,
                        &expr(object, "own")?,
                        &filter.relation
                    )
                ));
                if !self.out.filtered.contains(&variable) {
                    self.out.filtered.push(variable);
                }
                self.filters.push(filter);
            }
        }
        Ok(format!(
            "LET rows == {rows}(d) IN [i \\in DOMAIN rows |-> [n \\in {{{alias}}} |-> rows[i]]]"
        ))
    }

    /// The variable of the table of tuples of the relations `relations` the
    /// plan at `path` reads.
    fn tuples_variable(
        &self,
        path: &[String],
        relations: &str,
        plan: &Plan,
    ) -> Result<String, String> {
        let read = plan
            .reads
            .iter()
            .find(|(alias, _)| alias == relations)
            .map(|(_, read)| read)
            .ok_or_else(|| format!("the relations {relations} are not read"))?;
        let Body::Relations(read) = &read.body else {
            return Err(format!("{relations} is no document of relations"));
        };
        let at: Vec<String> = path
            .iter()
            .cloned()
            .chain([relations.to_string()])
            .collect();
        self.bound(&at, &read.tuples).map(|(variable, _)| variable)
    }

    /// The column the aggregate `output` gives, by its name, and its value
    /// over the group `rows`.
    fn aggregate(
        &mut self,
        name: &str,
        at: usize,
        number: usize,
        output: &Aggregate,
    ) -> Result<(String, String), String> {
        let of = format!("{name}_Agg{at}_{number}");
        Ok(match output {
            Aggregate::Field {
                name: column,
                expr: value,
            } => (column.clone(), expr(value, "rows[1]")?),
            Aggregate::Count { name: column } => (column.clone(), "VwCount(rows)".to_string()),
            Aggregate::Sum {
                name: column,
                expr: value,
                of: added,
            } => {
                let sum = match added {
                    Summed::Integer => format!("VwSum(rows, {of})"),
                    Summed::Floating(_) => {
                        return Err(format!(
                            "the sum `{column}` is of floating numbers, which no checker holds \
                             (docs/adr/0156, D17)"
                        ))
                    }
                    Summed::Decimal { scale } => format!("VwDecimalSum({scale}, rows, {of})"),
                };
                self.line(&format!("{of}(row) == {}", expr(value, "row")?));
                (column.clone(), sum)
            }
            Aggregate::Min {
                name: column,
                expr: value,
            } => {
                self.line(&format!("{of}(row) == {}", expr(value, "row")?));
                (column.clone(), format!("VwLeast(rows, {of})"))
            }
            Aggregate::Max {
                name: column,
                expr: value,
            } => {
                self.line(&format!("{of}(row) == {}", expr(value, "row")?));
                (column.clone(), format!("VwGreatest(rows, {of})"))
            }
            Aggregate::Nest {
                name: column,
                fields,
                order,
                bound,
            } => {
                let (keys, flags) = order_keys(order)?;
                let keys_op = format!("{of}_Keys");
                self.line(&format!("{keys_op}(row) == {keys}"));
                let record = fields
                    .iter()
                    .map(|(field, value)| {
                        Ok(format!(
                            "<<{}, {}>>",
                            tla_string(field),
                            expr(value, "row")?
                        ))
                    })
                    .collect::<Result<Vec<String>, String>>()?;
                let record_op = format!("{of}_Record");
                self.line(&format!(
                    "{record_op}(row) == VwRecord({})",
                    sequence(&record)
                ));
                (
                    column.clone(),
                    format!("VwNest(rows, {keys_op}, {flags}, {bound}, {record_op})"),
                )
            }
        })
    }

    /// The document of relations `relations` read at `path`:
    /// `<name>_Tuples(d)`, its tuples, and `<name>_Derived(d)`, what its rules
    /// derive from them, each stratum the least fixed point of its rules over
    /// the strata before it.
    fn relations(
        &mut self,
        relations: &Relations,
        path: &[String],
        name: &str,
    ) -> Result<(), String> {
        let (variable, held) = self.bound(path, &relations.tuples)?;
        let Held::Set { key, .. } = &held else {
            return Err(format!(
                "the tuples of {} are held in `{variable}`, which is no set of them",
                dotted(path, &relations.tuples)
            ));
        };
        let Held::Record { fields, .. } = key.as_ref() else {
            return Err(format!(
                "a tuple of {} is no record",
                dotted(path, &relations.tuples)
            ));
        };
        let field = |field: &str| -> Result<String, String> {
            let (_, of) = fields
                .iter()
                .find(|(name, _)| name == field)
                .ok_or_else(|| format!("a tuple holds no field {field}"))?;
            let read = format!("d.{variable}[i].{field}");
            match (of, relations.names.get(field)) {
                (Held::Enum { variants, .. }, Some(names)) => {
                    let arms = variants
                        .iter()
                        .map(|(variant, number)| {
                            let named = names.get(number).ok_or_else(|| {
                                format!("the field {field} of a tuple names no variant {number}")
                            })?;
                            Ok(format!(
                                "{read} = {} -> {}",
                                tla_string(variant),
                                text_value(named)
                            ))
                        })
                        .collect::<Result<Vec<String>, String>>()?;
                    Ok(format!("(CASE {})", arms.join(" [] ")))
                }
                (of, _) => convert(of, &read, 0),
            }
        };
        let tuple = format!(
            "[ot |-> {}, oid |-> {}, rel |-> {}, st |-> {}, sid |-> {}, sr |-> {}]",
            field("object_type")?,
            field("object_id")?,
            field("relation")?,
            field("subject_type")?,
            field("subject_id")?,
            field("subject_relation")?
        );
        self.line(&format!(
            "\\* The tuples of {}, each by the six fields of a relation tuple.",
            dotted(path, &relations.tuples)
        ));
        self.line(&format!(
            "{name}_Tuples(d) == [i \\in DOMAIN d.{variable} |->\n    {tuple}]"
        ));
        let keys: Vec<String> = relations
            .rules
            .iter()
            .map(|rule| {
                format!(
                    "<<{}, {}>>",
                    text_value(&rule.id.object),
                    text_value(&rule.id.name)
                )
            })
            .collect();
        let mut derived = format!("[k \\in {{{}}} |-> {{}}]", keys.join(", "));
        for (number, stratum) in relations.strata.iter().enumerate() {
            let op = format!("{name}_Stratum{}", number + 1);
            let mut arms = Vec::new();
            for id in stratum {
                let rule = relations
                    .rules
                    .iter()
                    .find(|rule| rule.id == *id)
                    .ok_or_else(|| {
                        format!("the stratum names {}#{}, no relation", id.object, id.name)
                    })?;
                let object = text_value(&id.object);
                arms.push(format!(
                    "k = <<{object}, {}>> -> {}",
                    text_value(&id.name),
                    rewrite(&rule.rewrite, &object)
                ));
            }
            arms.push("OTHER -> r[k]".to_string());
            self.line(&format!("RECURSIVE {op}(_, _)"));
            self.line(&format!(
                "{op}(ts, r) ==\n    \
                 LET next == [k \\in DOMAIN r |->\n        \
                 CASE {}]\n    \
                 IN IF next = r THEN r ELSE {op}(ts, next)",
                arms.join("\n          [] ")
            ));
            derived = format!("{op}(ts, {derived})");
        }
        self.line(&format!(
            "\\* What the rules of {} derive (docs/adr/0151, D5).",
            path.join(".")
        ));
        self.line(&format!(
            "{name}_Derived(d) == LET ts == {name}_Tuples(d) IN {derived}\n"
        ));
        Ok(())
    }

    /// `<name>_Vis(d, v)`, what the viewer may read of the tables (D7's
    /// `Vis`): the rows of each filtered table it may read, and the objects
    /// it stands in each relation a filter, or a parameter's values, are named
    /// under to; and `<name>_Hidden(d,
    /// v)`, the data after each removal that leaves that as it is.
    fn vis_and_hidden(&mut self, name: &str) {
        let mut parts = Vec::new();
        let mut hidden = Vec::new();
        let mut tuples: Vec<&str> = Vec::new();
        for filter in &self.filters {
            parts.push(format!(
                "LET rows == {rows}(d) der == {derived}(d)\n        \
                 IN VwFlat([k \\in DOMAIN rows |-> IF {visible}(der, v, rows[k]) THEN <<rows[k]>> ELSE <<>>])",
                rows = filter.rows,
                derived = filter.derived,
                visible = filter.visible
            ));
            parts.push(filter.viewer.stood_in(
                &format!("{}(d)", filter.derived),
                &filter.object_type,
                &filter.relation,
            ));
            hidden.push(format!(
                "{{[d EXCEPT !.{x} = VwRemoveAt(d.{x}, k)] :\n        \
                 k \\in {{k \\in DOMAIN d.{x} : ~{visible}({derived}(d), v, {rows}(d)[k])}}}}",
                x = filter.variable,
                visible = filter.visible,
                derived = filter.derived,
                rows = filter.rows
            ));
            if !tuples.contains(&filter.tuples.as_str()) {
                tuples.push(filter.tuples.as_str());
            }
        }
        for under in &self.named {
            parts.push(under.viewer.stood_in(
                &format!("{}(d)", under.derived),
                &under.object_type,
                &under.relation,
            ));
            if !tuples.contains(&under.tuples.as_str()) {
                tuples.push(under.tuples.as_str());
            }
        }
        for tuples in &tuples {
            hidden.push(format!(
                "{{[d EXCEPT !.{tuples} = VwRemoveAt(d.{tuples}, k)] :\n        \
                 k \\in {{k \\in DOMAIN d.{tuples} :\n            \
                 {name}_Vis([d EXCEPT !.{tuples} = VwRemoveAt(d.{tuples}, k)], v) = {name}_Vis(d, v)}}}}"
            ));
        }
        let hidden = if hidden.is_empty() {
            "{}".to_string()
        } else {
            hidden.join("\n    \\cup ")
        };
        let text = format!(
            "\\* What the viewer v may read of the tables over the data d (docs/adr/0151,\n\
             \\* D7's Vis): the rows of each filtered table it may read, and the objects\n\
             \\* it stands in each relation a filter names to.\n\
             {name}_Vis(d, v) == {}\n\n\
             \\* The data after each removal of a row the viewer v may not read, or of a\n\
             \\* relation tuple whose removal leaves what it may read as it is: a change\n\
             \\* outside the viewer's relations (docs/adr/0151, D7).\n\
             {name}_Hidden(d, v) ==\n    {hidden}\n",
            sequence(&parts)
        );
        self.line(&text);
    }
}

/// Whether an identity of the type `ty` is a text, or an integer; `None` where it
/// is of neither type.
fn named_by_a_text(ty: &Type) -> Option<bool> {
    match ty {
        Type::Int { .. } => Some(false),
        Type::Text => Some(true),
        Type::Float { .. }
        | Type::Decimal { .. }
        | Type::Bool
        | Type::JsonObject { .. }
        | Type::Bytes
        | Type::Enum
        | Type::Record(_)
        | Type::Optional(_)
        | Type::List(_)
        | Type::Map(..)
        | Type::Set(_) => None,
    }
}

/// The type of a tuple's `subject_id` in each document of relations `plan` reads,
/// itself or in a view it reads, added to `into`.
fn identities_of<'p>(plan: &'p Plan, into: &mut Vec<&'p Type>) {
    for (_, read) in &plan.reads {
        match &read.body {
            Body::Relations(relations) => into.extend(
                read.records
                    .get(&relations.record)
                    .into_iter()
                    .flatten()
                    .filter(|(name, _)| name == "subject_id")
                    .map(|(_, ty)| ty),
            ),
            Body::Query(_) => identities_of(read, into),
        }
    }
}

/// The rows of `input` the table at `table`, read as `alias`, keeps for the
/// viewer of the operators named from `name`: each with its viewer where the
/// plan is lifted.
fn filtered(
    query: &Query,
    name: &str,
    table: usize,
    alias: &str,
    input: &str,
    lifted: bool,
) -> String {
    let kept = if lifted {
        "<<VwWithViewer(rows[k], v)>>"
    } else {
        "<<rows[k]>>"
    };
    match &query.tables[table].visibility {
        Visibility::Relation { relations, .. } => format!(
            "LET rows == {input}\n        der == {name}_{relations}_Derived(d)\n    \
             IN VwFlat([k \\in DOMAIN rows |->\n        \
             IF {name}_Visible{table}(der, v, VwAt(rows[k], {})) THEN {kept} ELSE <<>>])",
            tla_string(alias)
        ),
        Visibility::Public | Visibility::PassedOn => {
            if lifted {
                format!("LET rows == {input} IN [k \\in DOMAIN rows |-> VwWithViewer(rows[k], v)]")
            } else {
                input.to_string()
            }
        }
    }
}

/// The TLA+ of a rewrite of the relations of objects whose type is the text
/// value `object`, over the tuples `ts` and the relations derived so far `r`.
fn rewrite(rewrite: &Rewrite, object: &str) -> String {
    let terms: Vec<String> = rewrite.terms.iter().map(|t| term(t, object)).collect();
    let combined = if terms.is_empty() {
        "{}".to_string()
    } else if rewrite.intersect {
        format!("({})", terms.join(" \\cap "))
    } else {
        format!("({})", terms.join(" \\cup "))
    };
    match &rewrite.excluded {
        None => combined,
        Some(excluded) => format!("({combined} \\ {})", self::rewrite(excluded, object)),
    }
}

fn term(term: &Term, object: &str) -> String {
    match term {
        Term::Direct { subjects, everyone } => {
            let subjects: Vec<String> = subjects
                .iter()
                .map(|s| format!("<<{}, {}>>", text_value(&s.object), text_value(&s.name)))
                .collect();
            let direct = format!(
                "VwDirect(ts, r, {object}, k[2], {{{}}})",
                subjects.join(", ")
            );
            // docs/adr/0194, the amendment of 2026-12-27, A3: a fact of everyone,
            // where the rule admits it.
            if *everyone {
                format!("({direct} \\cup VwOpen(ts, {object}, k[2]))")
            } else {
                direct
            }
        }
        Term::Computed { relation } => {
            format!("VwComputed(r, {object}, {})", text_value(relation))
        }
        Term::Through { relation, then } => format!(
            "VwThrough(ts, r, {object}, {}, {})",
            text_value(relation),
            text_value(then)
        ),
        Term::All(inner) => rewrite(inner, object),
    }
}

/// The argument an operator of `query` takes beside its data and its viewer: the
/// values of its parameters, where it has some.
fn arguments(query: &Query) -> &'static str {
    if query.parameters.is_empty() {
        ""
    } else {
        ", a"
    }
}

/// The most members of an object the search `parameter` is read with.
fn members_of(parameter: &Parameter) -> Result<usize, String> {
    match parameter.ty {
        Type::JsonObject { members, .. } => Ok(members),
        _ => Err(format!(
            "the parameter {} is searched for by a value that is no JSON object (docs/adr/0194, \
             the amendment of 2026-12-31, B1)",
            parameter.name
        )),
    }
}

/// That each of `parameters` stands against one column, once (docs/adr/0194, D2): the
/// values a page is asked with are drawn from that column, and a second one would
/// tell apart values the first does not.
fn stand_once(parameters: &[Parameter]) -> Result<(), String> {
    for (place, parameter) in parameters.iter().enumerate() {
        if parameters[..place]
            .iter()
            .any(|before| before.name == parameter.name)
        {
            return Err(format!(
                "the parameter {} stands against its columns more than once, and the model draws \
                 the values it is read with from one (docs/adr/0194, D2 and D9)",
                parameter.name
            ));
        }
    }
    Ok(())
}

/// A value of the type of `parameter`, its least where the type has one, and whether
/// the type holds the absent value too.
fn least_of(parameter: &Parameter, records: &Records) -> Result<(String, bool), String> {
    let refused = |of: &str| {
        format!(
            "the parameter {} is of {of}, of which the model names no value to read a page \
             with (docs/adr/0194, D9)",
            parameter.name
        )
    };
    fn least(ty: &Type, records: &Records) -> Result<String, &'static str> {
        Ok(match ty {
            Type::Int { .. } | Type::Enum => "VwInt(0)".to_string(),
            Type::Bool => "VwBool(FALSE)".to_string(),
            Type::Text => "VwText(<<>>)".to_string(),
            Type::Bytes => "VwBytes(<<>>)".to_string(),
            Type::Record(alias) => {
                let fields = records
                    .get(alias)
                    .ok_or("a record the plan does not hold")?
                    .iter()
                    .map(|(field, ty)| {
                        Ok(format!(
                            "<<{}, {}>>",
                            tla_string(field),
                            least(ty, records)?
                        ))
                    })
                    .collect::<Result<Vec<String>, &'static str>>()?;
                format!("VwRecord({})", sequence(&fields))
            }
            Type::Optional(_) => "VwAbsent".to_string(),
            Type::Float { .. } => return Err("a floating number"),
            Type::Decimal { scale, .. } => format!("VwDecimal({scale}, 0)"),
            Type::JsonObject { .. } => return Err("a JSON object of no schema"),
            Type::List(_) | Type::Map(..) | Type::Set(_) => return Err("a collection"),
        })
    }
    match &parameter.ty {
        Type::Optional(inner) => least(inner, records).map(|value| (value, true)),
        ty => least(ty, records).map(|value| (value, false)),
    }
    .map_err(refused)
}

/// The keys of an order and their flags, each `<<descending, absent first>>`.
fn order_keys(by: &[OrderKey]) -> Result<(String, String), String> {
    let keys = by
        .iter()
        .map(|key| expr(&key.expr, "row"))
        .collect::<Result<Vec<String>, String>>()?;
    let flags: Vec<String> = by
        .iter()
        .map(|key| {
            format!(
                "<<{}, {}>>",
                boolean(key.descending),
                boolean(key.absent_first)
            )
        })
        .collect();
    Ok((sequence(&keys), sequence(&flags)))
}

/// The alias the scan of the table at `table` names its rows by.
fn scan_alias(query: &Query, table: usize) -> Result<&str, String> {
    query
        .operators
        .iter()
        .find_map(|operator| match operator {
            Operator::Scan {
                table: scanned,
                alias,
            } if *scanned == table => Some(alias.as_str()),
            _ => None,
        })
        .ok_or_else(|| format!("no scan reads the table at {table}"))
}

/// The aliases the rows of the operator at `at` hold: a left join sets each
/// absent where it meets no row.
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

/// The TLA+ of the expression `e` over the row `row`.
fn expr(e: &Expr, row: &str) -> Result<String, String> {
    Ok(match e {
        Expr::Literal { value: v } => value(v)?,
        Expr::Name { path } => {
            let names: Vec<String> = path.iter().map(|name| tla_string(name)).collect();
            format!("VwName({row}, {})", sequence(&names))
        }
        Expr::Unary { op, operand } => {
            let operand = expr(operand, row)?;
            match op {
                UnaryOp::Neg => format!("VwNeg({operand})"),
                UnaryOp::Pos => operand,
                UnaryOp::Not => format!("VwNot({operand})"),
                UnaryOp::BitNot => return Err(unheld_operation("a bitwise not")),
            }
        }
        Expr::Binary { op, left, right } => {
            let operator = match op {
                BinaryOp::Add => "VwAdd",
                BinaryOp::Sub => "VwSub",
                BinaryOp::Mul => "VwMul",
                BinaryOp::Div => "VwDiv",
                BinaryOp::Rem => "VwRem",
                BinaryOp::Eq => "VwEq",
                BinaryOp::Ne => "VwNe",
                BinaryOp::Lt => "VwLt",
                BinaryOp::Gt => "VwGt",
                BinaryOp::Le => "VwLe",
                BinaryOp::Ge => "VwGe",
                BinaryOp::And => "VwAnd",
                BinaryOp::Or => "VwOr",
                BinaryOp::Coalesce => "VwCoalesce",
                BinaryOp::BitAnd | BinaryOp::BitOr | BinaryOp::BitXor => {
                    return Err(unheld_operation("a bitwise operation"))
                }
            };
            format!("{operator}({}, {})", expr(left, row)?, expr(right, row)?)
        }
        Expr::Conditional {
            condition,
            consequent,
            alternate,
        } => format!(
            "VwIf({}, {}, {})",
            expr(condition, row)?,
            expr(consequent, row)?,
            expr(alternate, row)?
        ),
        Expr::Lattice { op, left, right } => format!(
            "{}({}, {})",
            match op {
                LatticeOp::Max => "VwMax",
                LatticeOp::Min => "VwMin",
            },
            expr(left, row)?,
            expr(right, row)?
        ),
        Expr::Shift { .. } => return Err(unheld_operation("a shift")),
        Expr::Ring { .. } => return Err(unheld_operation("a ring operation (docs/adr/0063)")),
        Expr::Float { .. } => return Err(unheld_operation("a floating conversion")),
        Expr::Decimal {
            precision,
            scale,
            operand,
        } => format!("VwToDecimal({precision}, {scale}, {})", expr(operand, row)?),
        Expr::Integer { operand } => format!("VwToInteger({})", expr(operand, row)?),
        Expr::Round {
            op,
            precision,
            scale,
            mode,
            left,
            right,
        } => {
            let operator = match op {
                RoundOp::Quantize => "VwQuantize",
                RoundOp::Product => "VwRoundingMul",
                RoundOp::Quotient => "VwRoundingDiv",
                RoundOp::OfFloat => return Err(unheld_operation("a floating conversion")),
            };
            let operands = [Some(mode), Some(left), right.as_ref()]
                .into_iter()
                .flatten()
                .map(|operand| expr(operand, row))
                .collect::<Result<Vec<String>, String>>()?;
            format!("{operator}({precision}, {scale}, {})", operands.join(", "))
        }
    })
}

fn unheld_operation(what: &str) -> String {
    format!("{what} in an expression of the plan, which View.tla states no meaning of")
}

/// The TLA+ of the value `v` in View.tla's domain.
fn value(v: &Value) -> Result<String, String> {
    Ok(match v {
        Value::Absent => "VwAbsent".to_string(),
        Value::Bool(b) => format!("VwBool({})", boolean(*b)),
        Value::Int(n) => format!("VwInt({})", within_tlc(*n)?),
        Value::F32(_) | Value::F64(_) => {
            return Err(
                "a floating number of the plan, which no checker holds (docs/adr/0156, D17)"
                    .to_string(),
            )
        }
        Value::Decimal { coefficient, scale } => {
            format!("VwDecimal({scale}, {})", within_tlc(*coefficient)?)
        }
        Value::Text(text) => text_value(text),
        Value::Bytes(bytes) => {
            let bytes: Vec<String> = bytes.iter().map(u8::to_string).collect();
            format!("VwBytes({})", sequence(&bytes))
        }
        Value::List(items) => {
            let items = items
                .iter()
                .map(value)
                .collect::<Result<Vec<String>, String>>()?;
            format!("VwList({})", sequence(&items))
        }
        Value::Record(fields) => {
            let fields = fields
                .iter()
                .map(|(name, field)| Ok(format!("<<{}, {}>>", tla_string(name), value(field)?)))
                .collect::<Result<Vec<String>, String>>()?;
            format!("VwRecord({})", sequence(&fields))
        }
    })
}

/// The integer `n` a literal of the plan is written with, where TLC holds it.
fn within_tlc(n: i128) -> Result<i32, String> {
    i32::try_from(n)
        .map_err(|_| format!("the integer {n} of the plan, which TLC's integers do not hold"))
}

/// A text in View.tla's domain: its code points.
fn text_value(text: &str) -> String {
    let points: Vec<String> = text.chars().map(|c| u32::from(c).to_string()).collect();
    format!("VwText({})", sequence(&points))
}

/// The value `x`, a value the machine holds as `held` says, in View.tla's
/// domain (the evaluator's input form, D11): an enum by its declared number,
/// an optional value absent or its value, a record by its fields in their
/// declared order. `depth` numbers the names a list binds.
fn convert(held: &Held, x: &str, depth: usize) -> Result<String, String> {
    Ok(match held {
        Held::Integer(_) => format!("VwInt({x})"),
        Held::Decimal(ty) => format!("VwDecimal({}, {x})", ty.scale()),
        Held::Boolean => format!("VwBool({x})"),
        Held::Enum {
            alias, variants, ..
        } => {
            if variants.is_empty() {
                return Err(format!("the enum {alias} declares no variant"));
            }
            let arms: Vec<String> = variants
                .iter()
                .map(|(variant, number)| {
                    format!("{x} = {} -> VwInt({number})", tla_string(variant))
                })
                .collect();
            format!("(CASE {})", arms.join(" [] "))
        }
        Held::Record { fields, .. } => {
            let fields = fields
                .iter()
                .map(|(name, field)| {
                    Ok(format!(
                        "<<{}, {}>>",
                        tla_string(name),
                        convert(field, &format!("{x}.{name}"), depth)?
                    ))
                })
                .collect::<Result<Vec<String>, String>>()?;
            format!("VwRecord({})", sequence(&fields))
        }
        Held::Optional(inner) => format!(
            "(IF IsPresent({x}) THEN {} ELSE VwAbsent)",
            convert(inner, &format!("VariantGetUnsafe(\"Present\", {x})"), depth)?
        ),
        Held::Text { .. } => format!("VwText({x})"),
        Held::Bytes { .. } => format!("VwBytes({x})"),
        Held::JsonObject { .. } => format!("VwObject({x})"),
        Held::List { elem, .. } => {
            let item = format!("view_item{depth}");
            format!(
                "VwList([{item} \\in DOMAIN {x} |-> {}])",
                convert(elem, &format!("{x}[{item}]"), depth + 1)?
            )
        }
        Held::Union { alias, .. } => {
            return Err(format!(
                "a value of the union {alias} in a table, which View.tla's domain holds no form of"
            ))
        }
        Held::Map { .. } | Held::Set { .. } => {
            return Err(
                "a map or a set inside a row of a table, which the evaluator's input holds no \
                 form of"
                    .to_string(),
            )
        }
    })
}

fn boolean(b: bool) -> &'static str {
    if b {
        "TRUE"
    } else {
        "FALSE"
    }
}

/// A sequence of TLA+, its elements apart from its brackets so a tuple in the
/// first place does not read as one token with them.
fn sequence(items: &[String]) -> String {
    if items.is_empty() {
        "<<>>".to_string()
    } else {
        format!("<< {} >>", items.join(", "))
    }
}

/// The table `table` of the view at `path`, as a refusal names it.
fn dotted(path: &[String], table: &str) -> String {
    path.iter()
        .map(String::as_str)
        .chain([table])
        .collect::<Vec<&str>>()
        .join(".")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::forge::value_type::DecimalType;

    /// docs/adr/0162, D11 and D13: each form of a decimal a plan computes with is the
    /// operator of View.tla that computes it, at the digits and the scale the plan
    /// gives. Turns red if a literal, a row or a parameter loses its scale, if an
    /// operand or a mode is written in another's place, or if a floating number is
    /// read as a decimal.
    #[test]
    fn a_plan_computes_with_a_decimal_at_the_scale_it_names() {
        let price = || Box::new(Expr::name("price"));
        let rate = || Box::new(Expr::name("rate"));
        let literal = |coefficient| Expr::Literal {
            value: Value::Decimal {
                coefficient,
                scale: 2,
            },
        };
        let round = |op, right| Expr::Round {
            op,
            precision: 9,
            scale: 1,
            mode: Box::new(Expr::Literal {
                value: Value::Int(4),
            }),
            left: price(),
            right,
        };
        let price_term = "VwName(row, << \"price\" >>)";
        let rate_term = "VwName(row, << \"rate\" >>)";
        for (e, written) in [
            (literal(-250), "VwDecimal(2, -250)".to_string()),
            (
                Expr::Decimal {
                    precision: 9,
                    scale: 2,
                    operand: price(),
                },
                format!("VwToDecimal(9, 2, {price_term})"),
            ),
            (
                Expr::Integer { operand: price() },
                format!("VwToInteger({price_term})"),
            ),
            (
                round(RoundOp::Quantize, None),
                format!("VwQuantize(9, 1, VwInt(4), {price_term})"),
            ),
            (
                round(RoundOp::Product, Some(rate())),
                format!("VwRoundingMul(9, 1, VwInt(4), {price_term}, {rate_term})"),
            ),
            (
                round(RoundOp::Quotient, Some(rate())),
                format!("VwRoundingDiv(9, 1, VwInt(4), {price_term}, {rate_term})"),
            ),
        ] {
            assert_eq!(expr(&e, "row").as_deref(), Ok(written.as_str()), "{e:?}");
        }
        let refused = expr(&round(RoundOp::OfFloat, None), "row").expect_err("a floating number");
        assert!(refused.contains("a floating conversion"), "{refused}");
        let refused = expr(&literal(1 << 31), "row").expect_err("past TLC");
        assert!(refused.contains("2147483648"), "{refused}");

        let held = DecimalType::new(9, 2).expect("a decimal");
        assert_eq!(
            convert(&Held::Decimal(held), "r.price", 0).as_deref(),
            Ok("VwDecimal(2, r.price)")
        );
        let parameter = Parameter {
            name: "least".to_string(),
            ty: Type::Decimal {
                precision: 9,
                scale: 2,
            },
            at: 1,
            column: Expr::name("price"),
            test: Test::Compared(BinaryOp::Ge),
            carried: "_param_least".to_string(),
            visible: None,
        };
        assert_eq!(
            least_of(&parameter, &Records::new()),
            Ok(("VwDecimal(2, 0)".to_string(), false))
        );
    }

    /// docs/adr/0194, D2 and D9: the values a page is asked with are drawn from the
    /// one column a parameter stands against. Turns red if a plan that names one
    /// twice is written, whose second column nothing would draw from.
    #[test]
    fn a_parameter_that_stands_twice_is_refused_by_name() {
        let parameter = |name: &str, column: &str| Parameter {
            name: name.to_string(),
            ty: Type::Text,
            at: 1,
            column: Expr::name(column),
            test: Test::Compared(BinaryOp::Eq),
            carried: format!("_param_{name}"),
            visible: None,
        };
        stand_once(&[parameter("owner", "a"), parameter("kind", "b")]).expect("each stands once");
        let refused = stand_once(&[
            parameter("owner", "a"),
            parameter("kind", "b"),
            parameter("owner", "c"),
        ])
        .expect_err("one stands twice");
        assert!(refused.contains("the parameter owner stands"), "{refused}");
    }
}
