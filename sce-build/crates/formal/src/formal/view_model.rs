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
//! viewer's value. Each table is read from the variable the machine binds to
//! it, in the form of the evaluator's input; a view the plan reads is written
//! under its alias, and a document of relations as the least fixed point of
//! each stratum of its rules.
//!
//! Beside the value it writes what a self-composition holds fixed and what it
//! changes ([`super::self_composed`]): `View_<id>_Vis(d, v)`, what the viewer
//! may read of the tables (D7's `Vis`), and `View_<id>_Hidden(d, v)`, the data
//! after each removal that leaves that as it is.
//!
//! What has no translation is refused by name, never written in part: a table
//! that declares `at`, a view read by pages or with parameters, a relation that
//! admits everyone, a floating value, and a shift, a ring operation, a floating
//! conversion and a bitwise operation of an expression.

use std::collections::BTreeMap;

use sce_view_reference::expr::{BinaryOp, Expr, LatticeOp, UnaryOp};
use sce_view_reference::plan::{
    Aggregate, Body, Operator, OrderKey, Plan, Query, Relations, Rewrite, Source, Term, Visibility,
};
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
        filters: Vec::new(),
    };
    let name = format!("View_{id}");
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
/// derive the relations it reads, the text values of the viewer's type, the
/// object type and the relation it names, and the variable of the tuples.
struct Filter {
    variable: String,
    rows: String,
    visible: String,
    derived: String,
    viewer: String,
    object_type: String,
    relation: String,
    tuples: String,
}

struct Writer<'a> {
    tables: &'a [BoundTable],
    held: &'a BTreeMap<String, Held>,
    out: Translated,
    filters: Vec<Filter>,
}

impl Writer<'_> {
    fn line(&mut self, text: &str) {
        self.out.text.push_str(text);
        self.out.text.push('\n');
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
        if query.page.is_some() || !query.parameters.is_empty() {
            return Err(format!(
                "{} is read by pages or with parameters (docs/adr/0194), whose value is a page \
                 of a binding, which no translation writes",
                plan.view
            ));
        }
        self.query(plan, query, path, name)?;
        let Some(Operator::Cut { input, bound }) = query.operators.get(query.output) else {
            return Err(format!("the output of {} is no cut of an order", plan.view));
        };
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
                    let input = format!("{name}_{input}(d, v)");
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
                    let lefts = format!("{name}_{left}(d, v)");
                    // docs/adr/0151, D6: a right side that carries its viewer
                    // meets the left row's viewer's rows alone; the part
                    // JoinOnViewers taken out meets every viewer's.
                    let carries = !matches!(query.operators[*right], Operator::Scan { .. });
                    let rights = if lifted && carries {
                        format!(
                            "IF {} /\\ JoinOnViewers THEN {name}_{right}(d, v)\n        \
                             ELSE VwFlat([k \\in DOMAIN VwViewerOrder |-> {name}_{right}(d, VwViewerOrder[k])])",
                            boolean(*on_viewers)
                        )
                    } else {
                        format!("{name}_{right}(d, v)")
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
                                "VwJoin({lefts}, {name}_{scan}(d, v), {outer}, {absent}, {on_op})"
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
                    format!("VwWhere({name}_{input}(d, v), {cond_op})")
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
                    format!("VwSelect({name}_{input}(d, v), {fields_op})")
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
                    format!("VwGrouped({name}_{input}(d, v), {by_op}, {out_op})")
                }
                Operator::Order { input, by } => {
                    let keys_op = format!("{name}_Keys{at}");
                    let (keys, flags) = order_keys(by)?;
                    self.line(&format!("{keys_op}(row) == {keys}"));
                    format!("VwOrdered({name}_{input}(d, v), {keys_op}, {flags})")
                }
                Operator::Cut { input, bound } => {
                    format!("VwFirst({name}_{input}(d, v), {bound})")
                }
            };
            self.line(&format!("{name}_{at}(d, v) ==\n    {body}\n"));
        }
        Ok(())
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
                let viewer = plan
                    .viewer
                    .as_deref()
                    .ok_or_else(|| format!("{} names a relation and no viewer", plan.view))?;
                let tuples = self.tuples_variable(path, relations, plan)?;
                let filter = Filter {
                    variable: variable.clone(),
                    rows: rows.clone(),
                    visible: format!("{name}_Visible{table}"),
                    derived: format!("{name}_{relations}_Derived"),
                    viewer: text_value(viewer),
                    object_type: text_value(object_type),
                    relation: text_value(relation),
                    tuples,
                };
                self.line(&format!(
                    "{}(der, v, read) ==\n    \
                     LET own == [n \\in {{\"key\", \"row\"}} |-> VwField(read, n)]\n    \
                     IN ~VwPresent(read) \\/ VwStands(der, {}, v, {}, {}, {})\n",
                    filter.visible,
                    filter.viewer,
                    filter.object_type,
                    expr(object, "own")?,
                    filter.relation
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
                floating,
            } => {
                if floating.is_some() {
                    return Err(format!(
                        "the sum `{column}` is of floating numbers, which no checker holds \
                         (docs/adr/0156, D17)"
                    ));
                }
                self.line(&format!("{of}(row) == {}", expr(value, "row")?));
                (column.clone(), format!("VwSum(rows, {of})"))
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
        if let Some(rule) = relations
            .rules
            .iter()
            .find(|rule| admits_everyone(&rule.rewrite))
        {
            return Err(format!(
                "the relation {}#{} admits everyone (docs/adr/0194, the amendment of \
                 2026-12-27, A3), a principal no translation writes",
                rule.id.object, rule.id.name
            ));
        }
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
    /// it stands in each relation a filter names to; and `<name>_Hidden(d,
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
            parts.push(format!(
                "VwStoodIn({}(d), {}, v, {}, {})",
                filter.derived, filter.viewer, filter.object_type, filter.relation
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
/// Whether a direct term of `rewrite`, at any depth, admits everyone.
fn admits_everyone(rewrite: &Rewrite) -> bool {
    rewrite.terms.iter().any(|term| match term {
        Term::Direct { everyone, .. } => *everyone,
        Term::All(inner) => admits_everyone(inner),
        Term::Computed { .. } | Term::Through { .. } => false,
    }) || rewrite.excluded.as_deref().is_some_and(admits_everyone)
}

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
        // A rule that admits everyone is refused where the rules are written
        // ([`admits_everyone`]), so this one's subjects are principals and sets.
        Term::Direct { subjects, .. } => {
            let subjects: Vec<String> = subjects
                .iter()
                .map(|s| format!("<<{}, {}>>", text_value(&s.object), text_value(&s.name)))
                .collect();
            format!(
                "VwDirect(ts, r, {object}, k[2], {{{}}})",
                subjects.join(", ")
            )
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
        Value::Int(n) => {
            if *n > i128::from(i32::MAX) || *n < i128::from(i32::MIN) {
                return Err(format!(
                    "the integer {n} of the plan, which TLC's integers do not hold"
                ));
            }
            format!("VwInt({n})")
        }
        Value::F32(_) | Value::F64(_) => {
            return Err(
                "a floating number of the plan, which no checker holds (docs/adr/0156, D17)"
                    .to_string(),
            )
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
