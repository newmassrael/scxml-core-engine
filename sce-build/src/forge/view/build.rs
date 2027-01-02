// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The plan of a query (docs/adr/0151, D1, D2, D3, D6 and D8).
//!
//! The operators are planned in the order the document writes them. Each table
//! is read by a scan and then by its filter, the semi-join with the objects the
//! viewer may read its rows by, before any other operator meets its rows (D6).
//! The key of each operator's rows is inferred by the rules of functional
//! dependency (D2): a table's key; a join's pair of keys, or the left side's
//! alone where it joins on the right side's; a group's columns that give its
//! `by`. The order is completed by the result's key, so it is total, and the
//! result is cut by it at its bound. Each count of rows is a term of the bounds
//! the document names (D8).

use std::collections::BTreeMap;

use super::plan::{
    carried_column, count_bits, Accumulator, EveryoneRows, Operator, OperatorId, ParameterRole,
    ParameterVisibility, PlanAggregate, PlanBound, PlanColumn, PlanExpr, PlanField, PlanNest,
    PlanNode, PlanOrderKey, PlanPage, PlanParameter, PlanResult, PlanSum, PlanTable,
    PlanVisibility, QueryPlan, RelationsPlan, SeekOp, SizeTerm, StatePart, TableSource, VIEWER,
};
use super::scope::{self, Judged, RowType, Scope};
use super::Read;
use crate::forge::error::{ForgeError, GenerateError, Located, ValidationError};
use crate::forge::expr::decimal::number_text;
use crate::forge::expr::{self, BinOp, Expected, ExprKind, TypedExpr};
use crate::forge::model::{
    AbsentPlace, ForgeKind, SceType, ViewGroup, ViewGroupOutput, ViewJoinKind, ViewModel, ViewNest,
    ViewOrderKey, ViewOutputField, ViewPage, ViewParam, ViewParamVisible, ViewQuery, ViewShape,
    ViewStep, ViewTable, ViewTableSource, ViewVisibility,
};
use crate::forge::quantity::NumericBaseType;
use crate::forge::types::{InferredType, OptionalElem};
use crate::forge::value_type::{
    DecimalType, HeldJsonObject, JsonObjectType, ScopedRecord, TypeScope, ValueType,
    JSON_OBJECT_IN_A_VIEW,
};

/// What the rows of a table are, as the query reads them.
struct TableRows {
    key: Option<ValueType>,
    row: Option<RowType>,
    /// The names, relative to a row, that tell its rows apart: `key`, or the
    /// fields of another view's result its key names.
    key_columns: Vec<String>,
    /// How the key and the row are spelled as columns.
    key_spelled: Option<String>,
    row_spelled: Option<String>,
}

/// An alias the rows of a table are named by in the query.
struct Binding {
    alias: String,
    table: String,
    /// The right side of a left join: each of its names may be absent.
    optional: bool,
}

/// A parameter's lookup, `col === $p`, taken out of its where (docs/adr/0194,
/// D3): every operator after the rows it was read over carries `col`.
#[derive(Clone)]
struct Lookup {
    name: String,
    /// The column, as the rows read it.
    path: String,
    column: PlanExpr,
    /// The column's type, as the type grammar spells it.
    ty: String,
    /// The operator whose rows the conjunct was read over.
    at: OperatorId,
}

/// A parameter's seek bound, `col OP $p`, taken out of its where
/// (docs/adr/0194, D2), read with the column on the left: a page answers it.
struct SeekBound {
    name: String,
    path: String,
    column: PlanExpr,
    ty: String,
    op: SeekOp,
    at: OperatorId,
    /// The conjunct as the document writes it, and its row.
    conjunct: String,
    line: Option<u32>,
}

/// A parameter's search, `contains(col, $p)`, taken out of its where
/// (docs/adr/0194, the amendment of 2026-12-31, B1): every operator after the rows
/// it was read over carries `col`, a JSON object of no schema.
#[derive(Clone)]
struct Search {
    name: String,
    column: PlanExpr,
    /// The column's type, and the parameter's own.
    column_ty: JsonObjectType,
    ty: String,
    at: OperatorId,
    /// The conjunct as the document writes it, and its row.
    conjunct: String,
    line: Option<u32>,
}

/// The most members a parameter may ask for in one read (docs/adr/0194, the
/// amendment of 2026-12-31, B1): a read makes some descents for each.
const MOST_ASKED: u32 = 8;

/// The operators of one query, as they are made.
struct Build<'a> {
    view: &'a ViewModel,
    /// Whether the plan is lifted over the table of viewers (D6).
    lifted: bool,
    reads: &'a [Read],
    types: &'a TypeScope,
    document: &'a str,
    tables: Vec<PlanTable>,
    rows: BTreeMap<String, TableRows>,
    operators: Vec<PlanNode>,
    bindings: Vec<Binding>,
    /// The equalities a join on the right side's key states: the right side's
    /// key, and the left side's value it equals.
    equal: Vec<(String, String)>,
    state: Vec<StatePart>,
    /// The lookups of the view's parameters, in the order the view declares
    /// them once every where is read (docs/adr/0194, D3).
    lookups: Vec<Lookup>,
    seeks: Vec<SeekBound>,
    search: Option<Search>,
}

/// The plan of `query`, the body of `view`, whose imports' records and enums
/// `types` holds and whose imported views `reads` holds planned.
pub(super) fn query(
    view: &ViewModel,
    query: &ViewQuery,
    reads: &[Read],
    types: &TypeScope,
    document: &str,
) -> Result<QueryPlan, Located<ForgeError>> {
    let mut build = Build {
        view,
        lifted: view.viewer.is_some(),
        reads,
        types,
        document,
        tables: Vec::new(),
        rows: BTreeMap::new(),
        operators: Vec::new(),
        bindings: Vec::new(),
        equal: Vec::new(),
        state: Vec::new(),
        lookups: Vec::new(),
        seeks: Vec::new(),
        search: None,
    };
    for table in &view.tables {
        build.table(table)?;
    }

    let mut at = build.read(&query.from.table, &query.from.alias, false, query.from.line)?;
    for step in &query.steps {
        at = match step {
            ViewStep::Join(join) => build.join(at, join)?,
            ViewStep::Where(filter) => build.filter(at, &filter.cond, filter.line)?,
        };
    }
    // The columns the lookups take follow the viewer in the order the view
    // declares its parameters (docs/adr/0194, D3).
    let declared = |name: &str| view.params.iter().position(|param| param.name == name);
    build.lookups.sort_by_key(|lookup| declared(&lookup.name));
    let carried: Vec<String> = build
        .lookups
        .iter()
        .map(|lookup| carried_column(&lookup.name))
        .collect();

    let Some(result) = types.records.get(&query.result.record) else {
        return Err(build.at(
            ValidationError::InvalidReference {
                kind: ForgeKind::View,
                name: query.result.record.clone(),
                what: "record of an event schema this document imports".into(),
                available: types.records.keys().cloned().collect(),
            },
            query.result.line,
        ));
    };
    let (projected, inferred) = match &query.shape {
        ViewShape::Group(group) => build.group(at, group, result)?,
        ViewShape::Select(select) => build.select(at, &select.fields, result)?,
    };
    // Every field of the result's record is given by a column, and every
    // column is a field of it.
    if let Some((missing, _)) = result.fields.iter().find(|(name, _)| {
        !build.operators[projected]
            .columns
            .iter()
            .any(|c| c.name == *name)
    }) {
        return Err(build.at(
            ValidationError::AttributeRuleViolated {
                element: "<sce:result>".into(),
                attr: "type".into(),
                value: format!("record:{}", query.result.record),
                rule: format!(
                    "the record declares the field '{missing}', which no column of the query \
                     gives: a row of the result is a record whose every field is a column"
                ),
            },
            query.result.line,
        ));
    }

    // The total order: the viewer, the columns the lookups take, the keys
    // written, then the result's key (D2; docs/adr/0194, D3).
    let mut scope = Scope::new(types);
    for (name, ty) in &result.fields {
        scope.column(name, ty, &result.scope);
    }
    let mut by: Vec<PlanOrderKey> = build.viewer_order_key().into_iter().collect();
    for column in &carried {
        by.push(PlanOrderKey {
            expr: PlanExpr::name(column),
            descending: false,
            absent_first: true,
            from_key: true,
        });
    }
    for key in &query.order {
        by.push(build.order_key(&scope, key, query.order_line)?);
    }
    let columns: Vec<String> = build.operators[projected]
        .columns
        .iter()
        .map(|c| c.name.clone())
        .collect();
    for name in &query.result.key {
        if !columns.contains(name) {
            return Err(build.at(
                ValidationError::InvalidReference {
                    kind: ForgeKind::View,
                    name: name.clone(),
                    what: "column of the result".into(),
                    available: columns.clone(),
                },
                query.result.line,
            ));
        }
        if let Some(held) = scope.object_at(name) {
            return Err(build.not_carried(
                held,
                name,
                "rows of the result are told apart by it",
                query.result.line,
            ));
        }
        if !by.iter().any(|key| key.expr.text == *name) {
            by.push(PlanOrderKey {
                expr: PlanExpr::name(name),
                descending: false,
                absent_first: true,
                from_key: true,
            });
        }
    }
    // Within one binding of the parameters, which fixes the columns the
    // lookups take (docs/adr/0194, D3).
    let unique = !inferred.is_empty()
        && inferred
            .iter()
            .all(|k| query.result.key.contains(k) || carried.contains(k));
    if !unique {
        return Err(build.at(
            ValidationError::ViewResultKeyNotUnique {
                view: view.name.clone(),
                key: query.result.key.clone(),
                inferred: if inferred.is_empty() {
                    "no key: no column gives what tells the rows apart".to_string()
                } else {
                    format!("the key ({})", inferred.join(", "))
                },
            },
            query.result.line,
        ));
    }
    let size = build.operators[projected].size.clone();
    let bound = PlanBound::of(&query.result.bound);
    // A page is a seek in the order the document writes (docs/adr/0194, D4).
    if query.order.is_empty() && (query.page.is_some() || u128::from(bound.max) < size.most()) {
        return Err(build.at(
            ValidationError::ViewBoundWithoutOrder {
                view: view.name.clone(),
                what: if query.page.is_some() {
                    "each page of the result".into()
                } else {
                    "the result".into()
                },
                bound: bound.max,
                most: format!("{size} ({} rows)", size.most()),
            },
            query.result.line,
        ));
    }
    let (page, seek_column) = match &query.page {
        Some(page) => {
            let (page, seek_column) = build.page(page, query, result, &size)?;
            (Some(page), seek_column)
        }
        None => (None, None),
    };
    let mut parameters = build.parameters(query, seek_column.as_deref())?;
    parameters.sort_by_key(|parameter| declared(&parameter.name));
    for parameter in &mut parameters {
        let param = view.params.iter().find(|p| p.name == parameter.name);
        if let Some((param, visible)) = param.and_then(|p| Some((p, p.visible.as_ref()?))) {
            parameter.visible = Some(build.parameter_visibility(param, visible)?);
        }
    }
    if let Some(unused) = view
        .params
        .iter()
        .find(|param| !parameters.iter().any(|p| p.name == param.name))
    {
        return Err(build.at(
            ValidationError::ViewParameterUnused {
                view: view.name.clone(),
                parameter: unused.name.clone(),
            },
            unused.line,
        ));
    }
    let projected_columns = build.operators[projected].columns.clone();
    let result_key = build.lifted_key(carried.iter().chain(&query.result.key).cloned().collect());
    // `total` counts the rows before the cut (D2), so its width is proven from
    // their term (D8).
    let total_bits = count_bits(size.most());
    let ordered = build.push(
        Operator::Order {
            input: projected,
            by,
        },
        projected_columns.clone(),
        result_key.clone(),
        size.clone(),
    );
    // A view read by pages keeps its order whole, uncut: the arrangement a
    // read seeks in (docs/adr/0194, D5).
    let output = if page.is_some() {
        build.state.push(StatePart {
            part: "result".into(),
            size: size.clone(),
            per_viewer: build.lifted,
        });
        // A search keeps, for each member a row has, that the row has it
        // (docs/adr/0194, the amendment of 2026-12-31, B3).
        if let Some(search) = &build.search {
            let members = PlanBound::of(&search.column_ty.members);
            build.state.push(StatePart {
                part: "members".into(),
                size: SizeTerm::Product(vec![size, SizeTerm::Bound(members)]),
                per_viewer: build.lifted,
            });
        }
        ordered
    } else {
        let cut_size = SizeTerm::Min(vec![SizeTerm::Bound(bound.clone()), size]);
        build.state.push(StatePart {
            part: "result".into(),
            size: cut_size.clone(),
            per_viewer: build.lifted,
        });
        build.push(
            Operator::Cut {
                input: ordered,
                bound: bound.clone(),
            },
            projected_columns,
            result_key,
            cut_size,
        )
    };
    let may_be_everyones = build.lifted
        && build
            .tables
            .iter()
            .any(|table| build.may_be_everyones(&table.visibility));
    let mut plan = QueryPlan {
        lifted: build.lifted,
        tables: build.tables,
        operators: build.operators,
        output,
        result: PlanResult {
            record: query.result.record.clone(),
            key: query.result.key.clone(),
            bound,
            total_bits,
        },
        parameters,
        page,
        everyone: None,
        state: build.state,
    };
    plan.everyone = may_be_everyones.then(|| match plan.reads_a_viewers_rows_together() {
        None => EveryoneRows::Once,
        Some(at) => EveryoneRows::PerViewer {
            at,
            rows: SizeTerm::Sum(
                plan.operators[at]
                    .op
                    .inputs()
                    .iter()
                    .map(|input| plan.operators[*input].size.clone())
                    .collect(),
            ),
        },
    });
    Ok(plan)
}

impl Build<'_> {
    /// Whether some row of a table whose rows `visibility` says who may read may be
    /// one every viewer may (docs/adr/0194, the amendment of 2026-12-27, A3).
    fn may_be_everyones(&self, visibility: &PlanVisibility) -> bool {
        match visibility {
            PlanVisibility::Public => true,
            PlanVisibility::Relation {
                relations,
                relation,
                object_type,
                ..
            } => self
                .read_view(relations)
                .and_then(Read::relations)
                .is_some_and(|derived| {
                    derived.relations.iter().any(|rule| {
                        rule.everyone && rule.name == *relation && rule.object == *object_type
                    })
                }),
            // Those rows are one viewer's each, whoever may read them there.
            PlanVisibility::PassedOn { .. } => false,
        }
    }

    /// `error` placed on the row `line` of the document.
    fn at(&self, error: impl Into<ForgeError>, line: Option<u32>) -> Located<ForgeError> {
        Located::new(error.into(), self.document, line, None)
    }

    /// Push an operator and hand back where it stands. Where the plan is lifted,
    /// every operator but a scan carries the viewer (D6): a filter joins its
    /// table's rows with the table of viewers, and every other operator reads
    /// what a filter gave.
    fn push(
        &mut self,
        op: Operator,
        columns: Vec<PlanColumn>,
        key: Vec<String>,
        size: SizeTerm,
    ) -> OperatorId {
        let carries_viewer = self.lifted && !matches!(op, Operator::Scan { .. });
        let has_viewer = columns.first().is_some_and(|c| c.name == VIEWER);
        let columns = if carries_viewer && !has_viewer {
            self.viewer_column().into_iter().chain(columns).collect()
        } else {
            columns
        };
        self.operators.push(PlanNode {
            op,
            columns,
            key,
            size,
            carries_viewer,
        });
        self.operators.len() - 1
    }

    /// The column a lifted plan carries the viewer in, where it is lifted.
    fn viewer_column(&self) -> Option<PlanColumn> {
        self.view.viewer.as_ref().map(|viewer| PlanColumn {
            name: VIEWER.to_string(),
            ty: format!("viewer:{}", viewer.of.as_attr()),
        })
    }

    /// `key` with the viewer as its first column, where the plan is lifted
    /// (D6).
    fn lifted_key(&self, key: Vec<String>) -> Vec<String> {
        if self.lifted {
            std::iter::once(VIEWER.to_string()).chain(key).collect()
        } else {
            key
        }
    }

    /// The key of the rows at `at` without the viewer: what functional
    /// dependency is inferred over (D2).
    fn own_key(&self, at: OperatorId) -> Vec<String> {
        let key = &self.operators[at].key;
        match key.split_first() {
            Some((first, rest)) if self.lifted && first == VIEWER => rest.to_vec(),
            _ => key.clone(),
        }
    }

    /// The first key of every order of a lifted plan: the viewer (D6).
    fn viewer_order_key(&self) -> Option<PlanOrderKey> {
        self.lifted.then(|| PlanOrderKey {
            expr: PlanExpr::name(VIEWER),
            descending: false,
            absent_first: true,
            from_key: true,
        })
    }

    /// The view read under `alias`, where the document imports one.
    fn read_view(&self, alias: &str) -> Option<&Read> {
        self.reads.iter().find(|read| read.alias == alias)
    }

    /// Declare `table`: what its rows are, who may read them, and its most rows.
    fn table(&mut self, table: &ViewTable) -> Result<(), Located<ForgeError>> {
        let (source, rows, size, passed) = match &table.source {
            ViewTableSource::Type(ty) => {
                let (source, rows, max) = match ty {
                    ValueType::Map {
                        key, value, max, ..
                    } => (
                        TableSource::Map {
                            key: key.to_string(),
                            value: value.to_string(),
                        },
                        TableRows {
                            key: Some((**key).clone()),
                            row: Some(RowType::Value((**value).clone())),
                            key_columns: vec!["key".into()],
                            key_spelled: Some(key.to_string()),
                            row_spelled: Some(value.to_string()),
                        },
                        max,
                    ),
                    ValueType::Set { key, max, .. } => (
                        TableSource::Set {
                            key: key.to_string(),
                        },
                        TableRows {
                            key: Some((**key).clone()),
                            row: None,
                            key_columns: vec!["key".into()],
                            key_spelled: Some(key.to_string()),
                            row_spelled: None,
                        },
                        max,
                    ),
                    _ => unreachable!("the parser holds a table to a map or a set"),
                };
                (source, rows, SizeTerm::Bound(PlanBound::of(max)), None)
            }
            ViewTableSource::View(alias) => {
                let Some(read) = self.read_view(alias) else {
                    return Err(self.at(
                        ValidationError::InvalidReference {
                            kind: ForgeKind::View,
                            name: alias.clone(),
                            what: "view this document imports".into(),
                            available: self.reads.iter().map(|r| r.alias.clone()).collect(),
                        },
                        table.line,
                    ));
                };
                if read.has_parameters() {
                    return Err(self.at(
                        ValidationError::ViewParameterizedViewRead {
                            view: self.view.name.clone(),
                            table: table.name.clone(),
                            read: alias.clone(),
                        },
                        table.line,
                    ));
                }
                // Its value is one of each viewer, whose change no operator that
                // keeps everyone's rows once gives.
                if read.keeps_everyones_rows_once() {
                    return Err(self.at(
                        GenerateError::unsupported(format!(
                            "<sce:table name=\"{}\" view=\"{alias}\">: that view is read by pages \
                             and keeps the rows every viewer may read once, not in a first page of \
                             each viewer (docs/adr/0194, the amendment of 2026-12-27, A3): read \
                             its tables",
                            table.name
                        )),
                        table.line,
                    ));
                }
                let (Some(result), Some((record, key, bound))) =
                    (&read.result, read.query_result())
                else {
                    return Err(self.at(
                        ValidationError::AttributeRuleViolated {
                            element: "<sce:table>".into(),
                            attr: "view".into(),
                            value: alias.clone(),
                            rule: "a table of a view is the result of a query; a document of \
                                   relations is read through <sce:visible relations>"
                                .into(),
                        },
                        table.line,
                    ));
                };
                let passed = self.passed_from(table, alias, read)?;
                (
                    TableSource::View {
                        view: alias.clone(),
                        record: record.clone(),
                    },
                    TableRows {
                        key: None,
                        row: Some(RowType::Record(result.clone())),
                        key_columns: key.iter().map(|k| format!("row.{k}")).collect(),
                        key_spelled: None,
                        row_spelled: Some(format!("record:{record}")),
                    },
                    SizeTerm::Bound(bound),
                    Some(passed),
                )
            }
        };
        let visibility = match (&table.visibility, passed) {
            (Some(ViewVisibility::Relation { .. }), _) if self.view.viewer.is_none() => {
                return Err(self.at(
                    ValidationError::ViewViewerMismatch {
                        view: self.view.name.clone(),
                        table: table.name.clone(),
                        reason: "a view with no viewer names no relation a viewer stands in: its \
                                 value is one value for every reader, so it reads only what \
                                 every viewer may"
                            .into(),
                    },
                    table.line,
                ))
            }
            (
                Some(ViewVisibility::Relation {
                    relations,
                    relation,
                    object,
                    at,
                }),
                _,
            ) => self.relation_filter(table, &rows, relations, relation, object, at.as_deref())?,
            (Some(ViewVisibility::Public), None) => PlanVisibility::Public,
            (Some(ViewVisibility::Public), Some(_)) => {
                return Err(self.at(
                    ValidationError::AttributeRuleViolated {
                        element: "<sce:table>".into(),
                        attr: "public".into(),
                        value: "true".into(),
                        rule: "the rows of a view are read by that view's own viewer, passed on \
                               (docs/adr/0151, D3): a table of a view says nothing of who may \
                               read them"
                            .into(),
                    },
                    table.line,
                ))
            }
            (None, Some(passed)) => passed,
            (None, None) => {
                return Err(self.at(
                    ValidationError::ViewTableWithoutVisibility {
                        view: self.view.name.clone(),
                        table: table.name.clone(),
                    },
                    table.line,
                ))
            }
        };
        self.state.push(StatePart {
            part: format!("table {}", table.name),
            size: size.clone(),
            per_viewer: false,
        });
        self.tables.push(PlanTable {
            name: table.name.clone(),
            source,
            visibility,
            size,
        });
        self.rows.insert(table.name.clone(), rows);
        Ok(())
    }

    /// Who may read the rows of the view `read` a table of this one reads
    /// (docs/adr/0151, D3 and D6): a view with no viewer gives rows every viewer
    /// may read; one with a viewer gives rows of that viewer, which a view of
    /// the same viewer reads passed on, and no other view reads.
    fn passed_from(
        &self,
        table: &ViewTable,
        alias: &str,
        read: &Read,
    ) -> Result<PlanVisibility, Located<ForgeError>> {
        match (&read.plan.viewer, self.view.viewer.as_ref().map(|v| &v.of)) {
            (None, _) => Ok(PlanVisibility::Public),
            (Some(theirs), Some(ours)) if theirs == ours => Ok(PlanVisibility::PassedOn {
                view: alias.to_string(),
            }),
            (Some(theirs), Some(ours)) => Err(self.at(
                ValidationError::ViewViewerMismatch {
                    view: self.view.name.clone(),
                    table: table.name.clone(),
                    reason: format!(
                        "the view '{alias}' is a value per {theirs}, and this one per {ours}: a \
                         view reads views of its own viewer, passed on, and views with none"
                    ),
                },
                table.line,
            )),
            (Some(theirs), None) => Err(self.at(
                ValidationError::ViewViewerMismatch {
                    view: self.view.name.clone(),
                    table: table.name.clone(),
                    reason: format!(
                        "the view '{alias}' is a value per {theirs}, and a view with no viewer \
                         reads only views with none"
                    ),
                },
                table.line,
            )),
        }
    }

    /// The relation a viewer must stand in to the value it names of the parameter
    /// `param` (docs/adr/0194, the amendment of 2026-12-27, A4): `visible`'s, of a
    /// type of object whose identity the parameter's type is.
    fn parameter_visibility(
        &self,
        param: &ViewParam,
        visible: &ViewParamVisible,
    ) -> Result<ParameterVisibility, Located<ForgeError>> {
        let refused = |attr: &str, value: &str, rule: String| {
            self.at(
                ValidationError::AttributeRuleViolated {
                    element: format!("<sce:param name=\"{}\">", param.name),
                    attr: attr.into(),
                    value: value.into(),
                    rule,
                },
                param.line,
            )
        };
        if self.view.viewer.is_none() {
            return Err(refused(
                "<sce:visible>",
                &visible.relation,
                "a view with no viewer names no relation a viewer stands in: its pages are \
                 those of every reader"
                    .into(),
            ));
        }
        let (object_type, tuple_object) =
            self.relation_of(&visible.relations, &visible.relation, param.line)?;
        if param.ty != *tuple_object {
            return Err(refused(
                "type",
                &param.ty.to_string(),
                format!(
                    "the value a viewer names is the object of the relation '{}', which is of \
                     the type of a tuple's object, {tuple_object}",
                    visible.relation
                ),
            ));
        }
        Ok(ParameterVisibility {
            relations: visible.relations.clone(),
            relation: visible.relation.clone(),
            object_type,
        })
    }

    /// The type of the objects of the relation `relation` of the document of
    /// relations imported as `relations`, and the type of a tuple's object there; a
    /// name that is none, or of the relations of several types of object, refused
    /// on the row `line`.
    fn relation_of(
        &self,
        relations: &str,
        relation: &str,
        line: Option<u32>,
    ) -> Result<(String, &ValueType), Located<ForgeError>> {
        let documents: Vec<String> = self
            .reads
            .iter()
            .filter(|read| read.relations().is_some())
            .map(|read| read.alias.clone())
            .collect();
        let Some((derived, tuple_object)) = self
            .read_view(relations)
            .and_then(|read| Some((read.relations()?, read.tuple_object.as_ref()?)))
        else {
            return Err(self.at(
                ValidationError::InvalidReference {
                    kind: ForgeKind::View,
                    name: relations.to_string(),
                    what: "document of relations this document imports".into(),
                    available: documents,
                },
                line,
            ));
        };
        let objects: Vec<&str> = derived
            .relations
            .iter()
            .filter(|rule| rule.name == relation)
            .map(|rule| rule.object.as_str())
            .collect();
        match objects.as_slice() {
            [one] => Ok((one.to_string(), tuple_object)),
            [] => Err(self.at(
                ValidationError::InvalidReference {
                    kind: ForgeKind::View,
                    name: relation.to_string(),
                    what: format!("relation of '{relations}'"),
                    available: derived.relations.iter().map(|r| r.name.clone()).collect(),
                },
                line,
            )),
            several => Err(self.at(
                ValidationError::AttributeRuleViolated {
                    element: "<sce:visible>".into(),
                    attr: "relation".into(),
                    value: relation.to_string(),
                    rule: format!(
                        "'{relations}' derives a relation '{relation}' of each of {}: a \
                         <sce:visible> names one relation of one type of object",
                        several.join(", ")
                    ),
                },
                line,
            )),
        }
    }

    /// The filter of a table whose rows a viewer reads by its relation to the
    /// object each names (D6): the relation, derived by the document of
    /// relations imported as `relations`, and the object, an expression over the
    /// row of the type of a tuple's object.
    fn relation_filter(
        &self,
        table: &ViewTable,
        rows: &TableRows,
        relations: &str,
        relation: &str,
        object: &str,
        at: Option<&str>,
    ) -> Result<PlanVisibility, Located<ForgeError>> {
        let (object_type, tuple_object) = self.relation_of(relations, relation, table.line)?;
        let mut scope = Scope::new(self.types);
        scope.bind_unaliased(rows.key.as_ref(), rows.row.as_ref(), self.types);
        let judged = self.judge(
            &scope,
            object,
            Expected::Hint(InferredType::Unknown),
            table.line,
        )?;
        self.total(&judged, object, table.line)?;
        let object_expr = self.expr(&judged, object, None, table.line)?;
        let wanted = InferredType::of_value(tuple_object);
        if judged.tree.ty != wanted {
            return Err(self.at(
                ValidationError::AttributeRuleViolated {
                    element: "<sce:visible>".into(),
                    attr: "object".into(),
                    value: object.to_string(),
                    rule: format!(
                        "the object a row names is a value of the type of a tuple's object, \
                         {tuple_object}, and this is {}",
                        judged.tree.ty.describe()
                    ),
                },
                table.line,
            ));
        }
        // `at` is the position of the relations' stream the row's writer read
        // (D6, D9): a position, which is an unsigned integer, read of the row.
        let at = match at {
            None => None,
            Some(at) => {
                let judged = self.judge(
                    &scope,
                    at,
                    Expected::Hint(InferredType::Unknown),
                    table.line,
                )?;
                self.total(&judged, at, table.line)?;
                if !matches!(scope::value_range(judged.tree.ty), Some((0, _)))
                    || judged.tree.ty.is_optional()
                {
                    return Err(self.at(
                        ValidationError::AttributeRuleViolated {
                            element: "<sce:visible>".into(),
                            attr: "at".into(),
                            value: at.to_string(),
                            rule: format!(
                                "the position of the relations' stream a row was written under \
                                 is an unsigned integer the row holds, and this is {}",
                                judged.tree.ty.describe()
                            ),
                        },
                        table.line,
                    ));
                }
                Some(self.expr(&judged, at, None, table.line)?)
            }
        };
        Ok(PlanVisibility::Relation {
            relations: relations.to_string(),
            relation: relation.to_string(),
            object_type,
            object: Box::new(object_expr),
            at: at.map(Box::new),
        })
    }

    /// Read the table `table` under `alias`: its scan, then its filter (D6).
    fn read(
        &mut self,
        table: &str,
        alias: &str,
        optional: bool,
        line: Option<u32>,
    ) -> Result<OperatorId, Located<ForgeError>> {
        let Some(rows) = self.rows.get(table) else {
            return Err(self.at(
                ValidationError::InvalidReference {
                    kind: ForgeKind::View,
                    name: table.to_string(),
                    what: "table of this view".into(),
                    available: self.view.tables.iter().map(|t| t.name.clone()).collect(),
                },
                line,
            ));
        };
        let columns = alias_columns(alias, rows, false);
        let key: Vec<String> = rows
            .key_columns
            .iter()
            .map(|column| format!("{alias}.{column}"))
            .collect();
        let size = self
            .tables
            .iter()
            .find(|t| t.name == table)
            .map(|t| t.size.clone())
            .expect("every table of the view is declared before any is read");
        let scan = self.push(
            Operator::Scan {
                table: table.to_string(),
                alias: alias.to_string(),
            },
            columns.clone(),
            key.clone(),
            size.clone(),
        );
        let filter_key = self.lifted_key(key);
        let filter = self.push(
            Operator::Filter {
                input: scan,
                table: table.to_string(),
            },
            columns,
            filter_key,
            size,
        );
        self.bindings.push(Binding {
            alias: alias.to_string(),
            table: table.to_string(),
            optional,
        });
        Ok(filter)
    }

    /// The scope of the rows at the operator last planned: every alias bound
    /// so far.
    fn rows_scope(&self) -> Scope {
        let mut scope = Scope::new(self.types);
        for binding in &self.bindings {
            let rows = &self.rows[&binding.table];
            scope.bind(
                &binding.alias,
                rows.key.as_ref(),
                rows.row.as_ref(),
                binding.optional,
                self.types,
            );
        }
        scope
    }

    /// `text` typed in `scope`, its refusal placed on `line`. A parameter of the
    /// view stands only in a conjunct of a where the build takes out of it
    /// (docs/adr/0194, D2), so any expression judged here that names one is
    /// refused.
    fn judge(
        &self,
        scope: &Scope,
        text: &str,
        expected: Expected,
        line: Option<u32>,
    ) -> Result<Judged, Located<ForgeError>> {
        let named = if self.view.params.is_empty() {
            None
        } else {
            expr::parse_to_ast(text)
                .ok()
                .and_then(|tree| self.parameters_named(&tree).into_iter().next())
        };
        if let Some(name) = named {
            return Err(self.not_keyed(
                &name,
                format!(
                    "stands in `{}`, which is no top-level conjunct of a <sce:where>",
                    text.trim()
                ),
                line,
            ));
        }
        let judged = scope
            .judge(text, expected)
            .map_err(|refusal| self.at(ForgeError::from(refusal), line))?;
        match json_object_use(scope, &judged.tree) {
            None => Ok(judged),
            Some((held, used)) => Err(self.not_carried(&held, text, used, line)),
        }
    }

    /// The refusal of the JSON object of no schema `held`, which `text` is or
    /// holds, where a view would do with it what `used` says: a view carries one
    /// whole, tests an optional one for null and finds rows by the members of one,
    /// and compares none (docs/adr/0163, "Amendment (2026-12-27)").
    fn not_carried(
        &self,
        held: &HeldJsonObject,
        text: &str,
        used: &str,
        line: Option<u32>,
    ) -> Located<ForgeError> {
        let within = held
            .field
            .as_ref()
            .map(|field| format!(" in '{field}'"))
            .unwrap_or_default();
        self.at(
            GenerateError::unsupported(format!(
                "view '{}': `{}` holds a JSON object of no schema{within}, {}, and {used}: a \
                 view carries one whole, from a row to a field of its result, tests an optional \
                 one for null, and finds the rows whose object has the members of a parameter by \
                 `contains(col, $p)` (docs/adr/0194, the amendment of 2026-12-31), and does \
                 nothing else with one yet ({JSON_OBJECT_IN_A_VIEW})",
                self.view.name,
                text.trim(),
                held.ty
            )),
            line,
        )
    }

    /// Refuse the value `judged` of `text` where `used` says what compares it and
    /// it is or holds a JSON object of no schema.
    fn compared(
        &self,
        judged: &Judged,
        text: &str,
        used: &str,
        line: Option<u32>,
    ) -> Result<(), Located<ForgeError>> {
        match judged.json_objects.first() {
            None => Ok(()),
            Some(held) => Err(self.not_carried(held, text, used, line)),
        }
    }

    /// The plan's form of `text`, judged as `judged` and stored in a place of the
    /// type `place` where it is stored: its text and its tree, which the
    /// reference evaluator reads (D11). An expression it does not evaluate is
    /// refused as one the build does not prove total.
    fn expr(
        &self,
        judged: &Judged,
        text: &str,
        place: Option<InferredType>,
        line: Option<u32>,
    ) -> Result<PlanExpr, Located<ForgeError>> {
        super::reference::expr(&judged.tree, text, self.types, place)
            .map(|tree| PlanExpr::new(text, tree))
            .map_err(|why| {
                self.at(
                    ValidationError::ViewExpressionMayFail {
                        view: self.view.name.clone(),
                        expr: text.trim().to_string(),
                        why,
                    },
                    line,
                )
            })
    }

    /// Refuse an expression the build does not prove total.
    fn total(
        &self,
        judged: &Judged,
        text: &str,
        line: Option<u32>,
    ) -> Result<(), Located<ForgeError>> {
        match &judged.may_fail {
            None => Ok(()),
            Some(why) => Err(self.at(
                ValidationError::ViewExpressionMayFail {
                    view: self.view.name.clone(),
                    expr: text.trim().to_string(),
                    why: why.clone(),
                },
                line,
            )),
        }
    }

    /// Refuse a value stored in a place of `place` that may not hold it.
    fn stored(
        &self,
        judged: &Judged,
        text: &str,
        place: &ValueType,
        line: Option<u32>,
    ) -> Result<(), Located<ForgeError>> {
        self.total(judged, text, line)?;
        match scope::store_failure(judged, place) {
            None => Ok(()),
            Some(why) => Err(self.at(
                ValidationError::ViewExpressionMayFail {
                    view: self.view.name.clone(),
                    expr: text.trim().to_string(),
                    why,
                },
                line,
            )),
        }
    }

    /// The parameters of the view `tree` names, `$name`, once for each time it
    /// names one (docs/adr/0194, D1).
    fn parameters_named(&self, tree: &TypedExpr) -> Vec<String> {
        let mut names = Vec::new();
        identifiers(tree, &mut names);
        names
            .into_iter()
            .filter_map(|name| name.strip_prefix('$').map(str::to_string))
            .filter(|name| self.view.params.iter().any(|param| param.name == *name))
            .collect()
    }

    /// The refusal of the parameter `name` where it stands, for `reason`
    /// (docs/adr/0194, D2).
    fn not_keyed(&self, name: &str, reason: String, line: Option<u32>) -> Located<ForgeError> {
        self.at(
            ValidationError::ViewParameterNotKeyed {
                view: self.view.name.clone(),
                parameter: name.to_string(),
                reason,
            },
            line,
        )
    }

    /// Plan the `<sce:where cond>` of the rows at `at`. Each top-level conjunct
    /// that names a parameter is taken out of it, a lookup or a seek bound
    /// (docs/adr/0194, D2 and D3), and the rest is the where, where any rest is.
    fn filter(
        &mut self,
        at: OperatorId,
        cond: &str,
        line: Option<u32>,
    ) -> Result<OperatorId, Located<ForgeError>> {
        let Some(cond) = self.take_parameters(at, cond, line)? else {
            return Ok(at);
        };
        let scope = self.rows_scope();
        let judged = self.judge(&scope, &cond, Expected::Slot(InferredType::Bool), line)?;
        self.total(&judged, &cond, line)?;
        let cond = self.expr(&judged, &cond, None, line)?;
        let node = &self.operators[at];
        let (columns, key, size) = (node.columns.clone(), node.key.clone(), node.size.clone());
        Ok(self.push(Operator::Where { input: at, cond }, columns, key, size))
    }

    /// The where `cond` of the rows at `at` with each top-level conjunct that
    /// names a parameter taken out of it (docs/adr/0194, D2): `cond` itself
    /// where none does, the rest where one does, and none where every one does.
    fn take_parameters(
        &mut self,
        at: OperatorId,
        cond: &str,
        line: Option<u32>,
    ) -> Result<Option<String>, Located<ForgeError>> {
        // A where the expression language refuses is refused by judging it.
        let tree = match expr::parse_to_ast(cond) {
            Ok(tree) if !self.view.params.is_empty() => tree,
            _ => return Ok(Some(cond.to_string())),
        };
        let mut conjuncts = Vec::new();
        conjuncts_of(&tree, &mut conjuncts);
        let mut rest: Vec<&str> = Vec::new();
        let mut took = false;
        for conjunct in conjuncts {
            let text = conjunct
                .span
                .clone()
                .map_or(cond, |span| &cond[span])
                .trim();
            match self.parameters_named(conjunct).as_slice() {
                [] => rest.push(text),
                [name] => {
                    self.take(at, name, conjunct, text, line)?;
                    took = true;
                }
                [name, ..] => {
                    return Err(self.not_keyed(
                        name,
                        format!("stands in `{text}`, which names a parameter twice"),
                        line,
                    ))
                }
            }
        }
        Ok(match (took, rest.is_empty()) {
            (false, _) => Some(cond.to_string()),
            (true, true) => None,
            (true, false) => Some(
                rest.iter()
                    .map(|conjunct| format!("({conjunct})"))
                    .collect::<Vec<_>>()
                    .join(" && "),
            ),
        })
    }

    /// Take the conjunct `conjunct`, written `text`, in which the parameter
    /// `name` stands, out of the where of the rows at `at`: a lookup
    /// `col === $p` or a seek bound `col OP $p`, either side, of a column of a
    /// relation in scope of the parameter's type (docs/adr/0194, D2), or a search
    /// `contains(col, $p)` ([`Self::search`]).
    fn take(
        &mut self,
        at: OperatorId,
        name: &str,
        conjunct: &TypedExpr,
        text: &str,
        line: Option<u32>,
    ) -> Result<(), Located<ForgeError>> {
        if self.lookups.iter().any(|lookup| lookup.name == name)
            || self.seeks.iter().any(|seek| seek.name == name)
            || self.search.iter().any(|search| search.name == name)
        {
            return Err(self.not_keyed(
                name,
                format!("stands in a second conjunct, `{text}`"),
                line,
            ));
        }
        let neither = || {
            format!(
                "stands in `{text}`, which is neither a lookup `col === $p`, a seek bound nor a \
                 search `contains(col, $p)` of a column of a relation in scope"
            )
        };
        let is_parameter = |side: &TypedExpr| matches!(&side.kind, ExprKind::Ident(id) if id.strip_prefix('$') == Some(name));
        let (column, op) = match &conjunct.kind {
            ExprKind::Call { callee, args, .. } => {
                let [column, asked] = args.as_slice() else {
                    return Err(self.not_keyed(name, neither(), line));
                };
                let contains = matches!(&callee.kind, ExprKind::Ident(id) if id == "contains");
                let path = expr::dotted_path(column).filter(|path| !path.starts_with('$'));
                let (Some(path), true) = (path, contains && is_parameter(asked)) else {
                    return Err(self.not_keyed(name, neither(), line));
                };
                return self.search(at, name, path, text, line);
            }
            ExprKind::Binary { op, left, right } if is_parameter(right) => (left.as_ref(), *op),
            ExprKind::Binary { op, left, right } if is_parameter(left) => {
                (right.as_ref(), mirrored(*op))
            }
            _ => return Err(self.not_keyed(name, neither(), line)),
        };
        let seek = match op {
            BinOp::StrictEq => None,
            BinOp::Lt => Some(SeekOp::Lt),
            BinOp::LtEq => Some(SeekOp::Le),
            BinOp::Gt => Some(SeekOp::Gt),
            BinOp::GtEq => Some(SeekOp::Ge),
            _ => return Err(self.not_keyed(name, neither(), line)),
        };
        let (Some(path), Some(param)) = (
            expr::dotted_path(column).filter(|path| !path.starts_with('$')),
            self.view.params.iter().find(|param| param.name == name),
        ) else {
            return Err(self.not_keyed(name, neither(), line));
        };
        let scope = self.rows_scope();
        let Some(column_ty) = scope.type_of(&path).cloned() else {
            return Err(self.not_keyed(
                name,
                format!("stands in `{text}` against `{path}`, which is no column of a relation in scope"),
                line,
            ));
        };
        if param.ty != column_ty {
            return Err(self.at(
                ValidationError::ViewParameterTypeMismatch {
                    view: self.view.name.clone(),
                    parameter: name.to_string(),
                    column: path,
                    declared: param.ty.to_string(),
                    column_type: column_ty.to_string(),
                    rule: "a parameter is of its column's type, since equality and order are \
                           those of one type"
                        .into(),
                },
                line,
            ));
        }
        // A seek bound stands for the conjunct it is written as, and no expression
        // orders a value that may be absent: the place an order gives an absent
        // value would decide whether the bound takes it.
        if seek.is_some() && matches!(column_ty, ValueType::Optional { .. }) {
            return Err(self.not_keyed(
                name,
                format!(
                    "stands in `{text}`, and `{path}` is a {column_ty}: a value that may be \
                     absent has no order, so no seek bound"
                ),
                line,
            ));
        }
        let judged = self.judge(&scope, &path, Expected::Hint(InferredType::Unknown), line)?;
        let used = format!("the parameter '{name}' is compared with it");
        self.compared(&judged, &path, &used, line)?;
        self.total(&judged, &path, line)?;
        let column = self.expr(&judged, &path, None, line)?;
        let ty = column_ty.to_string();
        match seek {
            None => self.lookups.push(Lookup {
                name: name.to_string(),
                path,
                column,
                ty,
                at,
            }),
            Some(op) => self.seeks.push(SeekBound {
                name: name.to_string(),
                path,
                column,
                ty,
                op,
                at,
                conjunct: text.to_string(),
                line,
            }),
        }
        Ok(())
    }

    /// Take the search `text`, `contains(path, $name)`, out of the where of the rows
    /// at `at` (docs/adr/0194, the amendment of 2026-12-31, B1): the column is a
    /// JSON object of no schema that is there, and the parameter one of at most
    /// [`MOST_ASKED`] members, no deeper than its column's.
    fn search(
        &mut self,
        at: OperatorId,
        name: &str,
        path: String,
        text: &str,
        line: Option<u32>,
    ) -> Result<(), Located<ForgeError>> {
        if let Some(first) = &self.search {
            return Err(self.not_keyed(
                name,
                format!(
                    "stands in `{text}`, and the parameter '{}' stands in `{}`: a view searches \
                     the members of one JSON object of a row (the amendment of 2026-12-31, B1)",
                    first.name, first.conjunct
                ),
                line,
            ));
        }
        let scope = self.rows_scope();
        let (Some(column_ty), Some(param)) = (
            scope.type_of(&path),
            self.view.params.iter().find(|param| param.name == name),
        ) else {
            return Err(self.not_keyed(
                name,
                format!(
                    "stands in `{text}` against `{path}`, which is no column of a relation in scope"
                ),
                line,
            ));
        };
        let mismatch = |rule: String| {
            self.at(
                ValidationError::ViewParameterTypeMismatch {
                    view: self.view.name.clone(),
                    parameter: name.to_string(),
                    column: path.clone(),
                    declared: param.ty.to_string(),
                    column_type: column_ty.to_string(),
                    rule,
                },
                line,
            )
        };
        let (held, asked) = match (column_ty, &param.ty) {
            (ValueType::JsonObject(held), ValueType::JsonObject(asked)) => {
                (held.as_ref().clone(), asked.as_ref())
            }
            (ValueType::Optional { elem }, ValueType::JsonObject(_))
                if matches!(elem.as_ref(), ValueType::JsonObject(_)) =>
            {
                return Err(self.not_keyed(
                    name,
                    format!(
                        "stands in `{text}`, and `{path}` is a {column_ty}: whether a value that \
                         is absent has every member of an empty object has two answers, so no \
                         search (the amendment of 2026-12-31, B1)"
                    ),
                    line,
                ));
            }
            _ => {
                return Err(mismatch(
                    "`contains` asks whether a JSON object of no schema has the members of \
                     another"
                        .into(),
                ))
            }
        };
        if asked.members.max > MOST_ASKED {
            return Err(mismatch(format!(
                "a read asks for at most {MOST_ASKED} members, each some descents of the index \
                 the view keeps of them"
            )));
        }
        if asked.depth.max > held.depth.max {
            return Err(mismatch(
                "a member asked for is compared whole, so one deeper than the column's is a \
                 member of no row"
                    .into(),
            ));
        }
        let ty = param.ty.to_string();
        let judged = self.judge(&scope, &path, Expected::Hint(InferredType::Unknown), line)?;
        self.total(&judged, &path, line)?;
        let column = self.expr(&judged, &path, None, line)?;
        self.search = Some(Search {
            name: name.to_string(),
            column,
            column_ty: held,
            ty,
            at,
            conjunct: text.to_string(),
            line,
        });
        Ok(())
    }

    /// Check the page `page` of `query`, whose result is of `result` and holds up
    /// to `rows` rows (docs/adr/0194, D4): each order term names a column of the
    /// result; the record `after` declares exactly the seek key, the columns the
    /// order names and then those of the result's key it does not, each of its
    /// type in the result; and the page's record declares exactly `rows`, a list
    /// of the result's record at its bound, `total`, an unsigned integer that
    /// holds `rows`, and `next`, an optional `after` record. A page of a view that
    /// searches the members of a JSON object declares no `total`, which no index of
    /// single members knows, and states how many rows a read looks at, and a page
    /// of no other does (the amendment of 2026-12-31, B2). The plan's page, and
    /// the result's seek column: the first column of the seek key that no
    /// lookup fixes, where one is.
    fn page(
        &self,
        page: &ViewPage,
        query: &ViewQuery,
        result: &ScopedRecord,
        rows: &SizeTerm,
    ) -> Result<(PlanPage, Option<String>), Located<ForgeError>> {
        let mismatch = |subject: &str, reason: String, line: Option<u32>| {
            self.at(
                ValidationError::ViewPageMismatch {
                    view: self.view.name.clone(),
                    subject: subject.to_string(),
                    reason,
                },
                line,
            )
        };
        match (&self.search, &page.examines) {
            (Some(search), None) => {
                return Err(mismatch(
                    "examines",
                    format!(
                        "the view searches the members of a JSON object, `{}`, and its page \
                         states no `examines`, the most rows a read looks at: a row looked at \
                         may have some of the members and not the others (the amendment of \
                         2026-12-31, B2)",
                        search.conjunct
                    ),
                    page.line,
                ))
            }
            (None, Some(_)) => {
                return Err(mismatch(
                    "examines",
                    "the page states `examines`, the most rows a read looks at, and the view \
                     searches the members of no JSON object by `contains(col, $p)`: every row a \
                     read of it looks at is one it shows (the amendment of 2026-12-31, B2)"
                        .into(),
                    page.line,
                ))
            }
            (Some(_), Some(_)) | (None, None) => {}
        }
        let mut seek_key: Vec<String> = Vec::new();
        for key in &query.order {
            let name = key.expr.trim();
            if field_type(result, name).is_none() {
                return Err(mismatch(
                    "<sce:order>",
                    format!(
                        "the order term `{name}` names no column of the result's record '{}', \
                         which declares {}: a page is sought by a key read from a row of the \
                         result",
                        result.name,
                        field_names(result)
                    ),
                    query.order_line,
                ));
            }
            seek_key.push(name.to_string());
        }
        for name in &query.result.key {
            if !seek_key.contains(name) {
                seek_key.push(name.clone());
            }
        }
        let record = |alias: &str| {
            self.types.records.get(alias).ok_or_else(|| {
                self.at(
                    ValidationError::InvalidReference {
                        kind: ForgeKind::View,
                        name: alias.to_string(),
                        what: "record of an event schema this document imports".into(),
                        available: self.types.records.keys().cloned().collect(),
                    },
                    page.line,
                )
            })
        };
        let after = record(&page.after)?;
        let after_fits = after.fields.len() == seek_key.len()
            && seek_key.iter().all(|name| {
                field_type(after, name).is_some_and(|ty| field_type(result, name) == Some(ty))
            });
        if !after_fits {
            return Err(mismatch(
                "after",
                format!(
                    "the record '{}' a page is read after declares {}, and a seek key is the \
                     columns {} of the result, each of its type there",
                    after.name,
                    field_names(after),
                    seek_key.join(", ")
                ),
                page.line,
            ));
        }
        let held = record(&page.record)?;
        let is_record = |ty: &ValueType, of: &ScopedRecord| {
            matches!(ty, ValueType::Record { alias }
                if held.scope.records.get(alias).is_some_and(|r| r.identity == of.identity))
        };
        let most = i128::try_from(rows.most()).unwrap_or(i128::MAX);
        let rows_fit = matches!(field_type(held, "rows"), Some(ValueType::List { elem, max })
            if *max == query.result.bound && is_record(elem, result));
        let total_fits = field_type(held, "total").is_some_and(|ty| {
            !matches!(ty, ValueType::Optional { .. })
                && matches!(scope::place_range(ty), Some((0, high)) if most <= high)
        });
        let next_fits = matches!(field_type(held, "next"), Some(ValueType::Optional { elem })
            if is_record(elem, after));
        let (fields, total) = match self.search {
            None => (
                3,
                format!(", total, an unsigned integer that holds {most},"),
            ),
            Some(_) => (2, String::new()),
        };
        let counted = self.search.is_some() || total_fits;
        if held.fields.len() != fields || !rows_fit || !counted || !next_fits {
            return Err(mismatch(
                "type",
                format!(
                    "the record '{}' of a page declares {}, and a page is a record of {} fields: \
                     rows, a list<record:{}>{}{total} and next, an optional<record:{}>{}",
                    held.name,
                    field_names(held),
                    if self.search.is_some() {
                        "two"
                    } else {
                        "three"
                    },
                    query.result.record,
                    query.result.bound,
                    page.after,
                    if self.search.is_some() {
                        "; the rows that have several members are counted by no index of single \
                         members (the amendment of 2026-12-31, B2)"
                    } else {
                        ""
                    }
                ),
                page.line,
            ));
        }
        let fields = result_paths(&query.shape, &self.lookups);
        let fixed = |name: &str| {
            fields.iter().any(|(column, path, _)| {
                column == name && self.lookups.iter().any(|lookup| lookup.path == *path)
            })
        };
        let seek_column = seek_key.iter().find(|name| !fixed(name)).cloned();
        Ok((
            PlanPage {
                record: page.record.clone(),
                after: page.after.clone(),
                fixed: usize::from(self.lifted) + self.lookups.len(),
                written: query.order.len(),
                examines: page.examines.as_ref().map(PlanBound::of),
            },
            seek_column,
        ))
    }

    /// The parameters of the plan of `query` (docs/adr/0194, D2): each lookup, the
    /// search where there is one, and each seek bound, whose column the result's seek column `seek` carries
    /// unchanged.
    fn parameters(
        &self,
        query: &ViewQuery,
        seek: Option<&str>,
    ) -> Result<Vec<PlanParameter>, Located<ForgeError>> {
        let mut parameters: Vec<PlanParameter> = self
            .lookups
            .iter()
            .map(|lookup| PlanParameter {
                name: lookup.name.clone(),
                ty: lookup.ty.clone(),
                at: lookup.at,
                column: lookup.column.clone(),
                role: ParameterRole::Lookup {
                    carried: carried_column(&lookup.name),
                },
                visible: None,
            })
            .collect();
        parameters.extend(self.search.as_ref().map(|search| PlanParameter {
            name: search.name.clone(),
            ty: search.ty.clone(),
            at: search.at,
            column: search.column.clone(),
            role: ParameterRole::Contains {
                carried: carried_column(&search.name),
            },
            visible: None,
        }));
        let fields = result_paths(&query.shape, &self.lookups);
        for bound in &self.seeks {
            let carries = seek.is_some_and(|seek| {
                fields.iter().any(|(column, path, unchanged)| {
                    column == seek && *unchanged && *path == bound.path
                })
            });
            let Some(seek) = seek.filter(|_| carries) else {
                return Err(self.not_keyed(
                    &bound.name,
                    format!(
                        "stands in `{}`, a bound of `{}`, which the result's seek column{} \
                         does not carry unchanged: the seek column is the first column of the \
                         order no lookup fixes",
                        bound.conjunct,
                        bound.path,
                        seek.map(|seek| format!(" '{seek}'")).unwrap_or_default()
                    ),
                    bound.line,
                ));
            };
            parameters.push(PlanParameter {
                name: bound.name.clone(),
                ty: bound.ty.clone(),
                at: bound.at,
                column: bound.column.clone(),
                role: ParameterRole::Seek {
                    op: bound.op,
                    seek: seek.to_string(),
                },
                visible: None,
            });
        }
        Ok(parameters)
    }

    /// Plan a join of the rows at `left` with the table `join` names.
    fn join(
        &mut self,
        left: OperatorId,
        join: &crate::forge::model::ViewJoin,
    ) -> Result<OperatorId, Located<ForgeError>> {
        let right = self.read(&join.table, &join.alias, false, join.line)?;
        // `on` is read of a pair of rows, the right one present.
        let scope = self.rows_scope();
        let judged = self.judge(
            &scope,
            &join.on,
            Expected::Slot(InferredType::Bool),
            join.line,
        )?;
        self.total(&judged, &join.on, join.line)?;
        let on = self.expr(&judged, &join.on, None, join.line)?;
        if join.kind == ViewJoinKind::Left {
            if let Some(binding) = self.bindings.last_mut() {
                binding.optional = true;
            }
        }
        // The key is inferred over each side's own columns, and carries the
        // viewer first where the plan is lifted (D6).
        let right_key = self.own_key(right);
        let left_key = self.own_key(left);
        let left_size = self.operators[left].size.clone();
        let right_size = self.operators[right].size.clone();
        let equated = match right_key.as_slice() {
            [key] => equated_with(&judged.tree, key, &join.alias),
            _ => None,
        };
        let by_right_key = equated.is_some();
        if let (Some(left_value), [key]) = (&equated, right_key.as_slice()) {
            if !left_value.is_empty() {
                self.equal.push((key.clone(), left_value.clone()));
            }
        }
        let key = self.lifted_key(if by_right_key {
            left_key
        } else {
            left_key.into_iter().chain(right_key).collect()
        });
        // Two relations that each carry the viewer are joined on equal viewers
        // as well as on `on` (D6).
        let on_viewers =
            self.operators[left].carries_viewer && self.operators[right].carries_viewer;
        let size = match (by_right_key, join.kind) {
            (true, _) => left_size.clone(),
            (false, ViewJoinKind::Inner) => {
                SizeTerm::Product(vec![left_size.clone(), right_size.clone()])
            }
            (false, ViewJoinKind::Left) => SizeTerm::Product(vec![
                left_size.clone(),
                SizeTerm::Sum(vec![SizeTerm::one(), right_size.clone()]),
            ]),
        };
        self.state.push(StatePart {
            part: format!("join {}", join.alias),
            size: SizeTerm::Sum(vec![left_size, right_size]),
            per_viewer: self.lifted,
        });
        let columns = self.binding_columns();
        Ok(self.push(
            Operator::Join {
                left,
                right,
                kind: join.kind,
                on,
                by_right_key,
                on_viewers,
            },
            columns,
            key,
            size,
        ))
    }

    /// The columns of the rows of every alias bound so far.
    fn binding_columns(&self) -> Vec<PlanColumn> {
        self.bindings
            .iter()
            .flat_map(|binding| {
                alias_columns(&binding.alias, &self.rows[&binding.table], binding.optional)
            })
            .collect()
    }

    /// Whether `path`, a name the rows at a group are read by, is determined by
    /// the paths `known` holds: one of them or a part of one, or a name of an alias
    /// whose key they hold, or a name of no alias at all (an enum's value).
    fn determined(&self, path: &str, known: &[String]) -> bool {
        if covers(known, path) {
            return true;
        }
        let alias = path.split('.').next().unwrap_or(path);
        match self.bindings.iter().find(|b| b.alias == alias) {
            None => true,
            Some(binding) => self.rows[&binding.table]
                .key_columns
                .iter()
                .all(|column| covers(known, &format!("{alias}.{column}"))),
        }
    }

    /// Plan a group of the rows at `input` (D1): its columns, each held to the
    /// result's record, and the key its columns give (D2).
    fn group(
        &mut self,
        input: OperatorId,
        group: &ViewGroup,
        result: &ScopedRecord,
    ) -> Result<(OperatorId, Vec<String>), Located<ForgeError>> {
        // A row of a group is made of several, whose objects are of none of them
        // (docs/adr/0194, the amendment of 2026-12-31, B1).
        if let Some(search) = &self.search {
            return Err(self.not_keyed(
                &search.name,
                format!(
                    "stands in `{}`, and a <sce:group> follows it: a row of a group is made of \
                     several rows, and the JSON object searched is of none but one of them (the \
                     amendment of 2026-12-31, B1)",
                    search.conjunct
                ),
                search.line,
            ));
        }
        let scope = self.rows_scope();
        let input_size = self.operators[input].size.clone();
        let input_key = self.own_key(input);
        let mut by_paths: Vec<Option<String>> = Vec::new();
        let mut by_exprs: Vec<PlanExpr> = Vec::new();
        // The columns the lookups take come first in the by, after the viewer
        // (docs/adr/0194, D3): a group of one binding's rows is then a group of
        // the rows of the plan with the values in place.
        let lookups = self.lookups.clone();
        for lookup in &lookups {
            by_paths.push(Some(lookup.path.clone()));
            by_exprs.push(lookup.column.clone());
        }
        for by in &group.by {
            let judged = self.judge(
                &scope,
                by,
                Expected::Hint(InferredType::Unknown),
                group.line,
            )?;
            self.compared(&judged, by, "a group is keyed by it", group.line)?;
            self.total(&judged, by, group.line)?;
            by_paths.push(expr::dotted_path(&judged.tree));
            by_exprs.push(self.expr(&judged, by, None, group.line)?);
        }
        let known = closure(by_paths.iter().flatten().cloned().collect(), &self.equal);
        let mut outputs: Vec<PlanAggregate> = Vec::new();
        let mut columns: Vec<PlanColumn> = Vec::new();
        let mut key_for: Vec<Option<String>> = vec![None; lookups.len() + group.by.len()];
        for (at, lookup) in lookups.iter().enumerate() {
            let name = carried_column(&lookup.name);
            key_for[at] = Some(name.clone());
            outputs.push(PlanAggregate::Field(PlanField {
                name: name.clone(),
                expr: lookup.column.clone(),
            }));
            columns.push(PlanColumn {
                name,
                ty: lookup.ty.clone(),
            });
        }
        for output in &group.outputs {
            let name = output.name();
            let line = output.line();
            let Some(place) = field_type(result, name) else {
                return Err(self.at(
                    ValidationError::AttributeRuleViolated {
                        element: format!("<sce:{}>", output.element()),
                        attr: "name".into(),
                        value: name.to_string(),
                        rule: format!(
                            "a column of the query is a field of the result's record '{}', \
                             which declares {}",
                            result.name,
                            field_names(result)
                        ),
                    },
                    line,
                ));
            };
            let aggregate = match output {
                ViewGroupOutput::Field(field) => {
                    let judged = self.judge(
                        &scope,
                        &field.expr,
                        Expected::Slot(InferredType::of_value(place)),
                        line,
                    )?;
                    self.stored(&judged, &field.expr, place, line)?;
                    let paths = maximal_paths(&judged.tree);
                    if let Some(free) = paths.iter().find(|p| !self.determined(p, &known)) {
                        return Err(self.at(
                            ValidationError::AttributeRuleViolated {
                                element: "<sce:field>".into(),
                                attr: "expr".into(),
                                value: field.expr.clone(),
                                rule: format!(
                                    "a field of a group reads only what the group's by \
                                     determines, and {free} is not determined by {}: read a \
                                     value of the group's rows by <sce:min>, <sce:max> or \
                                     <sce:nest>",
                                    group.by.join(", ")
                                ),
                            },
                            line,
                        ));
                    }
                    if let Some(path) = expr::dotted_path(&judged.tree) {
                        let given = closure(vec![path], &self.equal);
                        for (at, by_path) in by_paths.iter().enumerate() {
                            if key_for[at].is_none()
                                && by_path.as_ref().is_some_and(|b| given.contains(b))
                            {
                                key_for[at] = Some(name.to_string());
                            }
                        }
                    }
                    for (at, by) in group.by.iter().enumerate() {
                        let at = lookups.len() + at;
                        if key_for[at].is_none() && by.trim() == field.expr.trim() {
                            key_for[at] = Some(name.to_string());
                        }
                    }
                    let expr = self.expr(
                        &judged,
                        &field.expr,
                        Some(InferredType::of_value(place)),
                        line,
                    )?;
                    PlanAggregate::Field(plan_field(field, expr))
                }
                ViewGroupOutput::Count { .. } => {
                    self.held_count("count", name, place, &input_size, (1, 1), line)?;
                    PlanAggregate::Count {
                        name: name.to_string(),
                    }
                }
                ViewGroupOutput::Sum(field) => {
                    let judged = self.judge(
                        &scope,
                        &field.expr,
                        Expected::Hint(InferredType::Unknown),
                        line,
                    )?;
                    self.total(&judged, &field.expr, line)?;
                    let accumulator = self.sum(name, field, &judged, place, &input_size, line)?;
                    // Each decimal is added at the scale of the field, so the
                    // sum of the coefficients is the field's (docs/adr/0162, D11).
                    let added = match accumulator {
                        Accumulator::Decimal {
                            precision, scale, ..
                        } => DecimalType::new(precision, scale).map(InferredType::Decimal),
                        Accumulator::Integer { .. } | Accumulator::Floating { .. } => None,
                    };
                    PlanAggregate::Sum(PlanSum {
                        name: name.to_string(),
                        expr: self.expr(&judged, &field.expr, added, line)?,
                        accumulator,
                    })
                }
                ViewGroupOutput::Min(field) | ViewGroupOutput::Max(field) => {
                    // A minimum and a maximum compare by the one total comparison
                    // of D2, which every type has, a floating one by totalOrder;
                    // each is one of the values, so it is stored as they are.
                    let judged = self.judge(
                        &scope,
                        &field.expr,
                        Expected::Slot(InferredType::of_value(place)),
                        line,
                    )?;
                    self.compared(
                        &judged,
                        &field.expr,
                        "a minimum and a maximum compare the values of a group",
                        line,
                    )?;
                    self.stored(&judged, &field.expr, place, line)?;
                    let expr = self.expr(
                        &judged,
                        &field.expr,
                        Some(InferredType::of_value(place)),
                        line,
                    )?;
                    if matches!(output, ViewGroupOutput::Min(_)) {
                        PlanAggregate::Min(plan_field(field, expr))
                    } else {
                        PlanAggregate::Max(plan_field(field, expr))
                    }
                }
                ViewGroupOutput::Nest(nest) => PlanAggregate::Nest(self.nest(
                    &scope,
                    nest,
                    place,
                    result,
                    &input_size,
                    &input_key,
                )?),
            };
            outputs.push(aggregate);
            columns.push(PlanColumn {
                name: name.to_string(),
                ty: place.to_string(),
            });
        }
        let key: Vec<String> = if key_for.iter().all(Option::is_some) {
            key_for.into_iter().flatten().collect()
        } else {
            Vec::new()
        };
        self.state.push(StatePart {
            part: "group".into(),
            size: input_size.clone(),
            per_viewer: self.lifted,
        });
        let lifted = self.lifted_key(key.clone());
        let at = self.push(
            Operator::Group {
                input,
                by: by_exprs,
                outputs,
            },
            columns,
            lifted,
            input_size,
        );
        Ok((at, key))
    }

    /// What the sum `field`, of the value `judged` over up to `rows` rows and held
    /// in `place`, is kept in (D1): an integer sum in an integer `place` holds every
    /// sum it may reach, a floating sum is kept exactly in a long accumulator
    /// and rounded once into a floating `place`, and a decimal sum is exact in a
    /// decimal `place` ([`Self::decimal_sum`]).
    fn sum(
        &self,
        name: &str,
        field: &ViewOutputField,
        judged: &Judged,
        place: &ValueType,
        rows: &SizeTerm,
        line: Option<u32>,
    ) -> Result<Accumulator, Located<ForgeError>> {
        if let Some(format) = float_bits(judged.tree.ty) {
            let Some(rounds_to) = float_place_bits(place) else {
                return Err(self.at(
                    ValidationError::AttributeRuleViolated {
                        element: "<sce:sum>".into(),
                        attr: "name".into(),
                        value: name.to_string(),
                        rule: format!(
                            "a sum of floating numbers is rounded once into a field of a \
                             floating type, and this one is {place}"
                        ),
                    },
                    line,
                ));
            };
            return Ok(Accumulator::Floating {
                bits: long_accumulator_bits(format, rows.most()),
                format: rounds_to,
            });
        }
        if let InferredType::Decimal(ty) = judged.tree.ty.unwrap_optional().strip_quantity() {
            return self.decimal_sum(name, ty, place, rows, line);
        }
        let Some(range) = scope::value_range(judged.tree.ty) else {
            return Err(self.at(
                ValidationError::AttributeRuleViolated {
                    element: "<sce:sum>".into(),
                    attr: "expr".into(),
                    value: field.expr.clone(),
                    rule: format!(
                        "a sum is of numbers, and this is {}",
                        judged.tree.ty.describe()
                    ),
                },
                line,
            ));
        };
        let (least, most) = self.held_count("sum", name, place, rows, range, line)?;
        let (signed, bits) = int_bits(least, most);
        Ok(Accumulator::Integer { signed, bits })
    }

    /// What a sum of up to `rows` values of the decimal `ty` held in `place` is
    /// kept in (docs/adr/0162, D11): the sum of their coefficients at the scale of
    /// `place`, which has no fewer fraction digits than the values, so nothing is
    /// rounded, and holds the largest the group's largest count reaches.
    fn decimal_sum(
        &self,
        column: &str,
        ty: DecimalType,
        place: &ValueType,
        rows: &SizeTerm,
        line: Option<u32>,
    ) -> Result<Accumulator, Located<ForgeError>> {
        let held = match place {
            ValueType::Optional { elem } => elem.as_ref(),
            other => other,
        };
        let held = match held {
            ValueType::Decimal(held) if held.scale() >= ty.scale() => *held,
            _ => {
                return Err(self.at(
                    ValidationError::AttributeRuleViolated {
                        element: "<sce:sum>".into(),
                        attr: "name".into(),
                        value: column.to_string(),
                        rule: format!(
                            "a sum of {ty} is exact, held in a field of a decimal type of {} \
                             fraction digits or more, and this one is {place}",
                            ty.scale()
                        ),
                    },
                    line,
                ))
            }
        };
        let raise = 10u128.pow(u32::from(held.scale() - ty.scale()));
        let most = ty.largest_coefficient().checked_mul(rows.most().max(1));
        let coefficient = most
            .and_then(|most| most.checked_mul(raise))
            .filter(|most| *most <= held.largest_coefficient())
            .and_then(|most| i128::try_from(most).ok());
        let Some(coefficient) = coefficient else {
            let most = match most.and_then(|most| i128::try_from(most).ok()) {
                Some(most) => number_text(most, u32::from(ty.scale())),
                None => format!(
                    "a number of more than {} digits",
                    DecimalType::MAX_PRECISION
                ),
            };
            return Err(self.at(
                ValidationError::ViewAggregateMayOverflow {
                    view: self.view.name.clone(),
                    aggregate: "sum".into(),
                    column: column.to_string(),
                    ty: place.to_string(),
                    most: format!("{most}, over {rows} rows"),
                },
                line,
            ));
        };
        Ok(Accumulator::Decimal {
            precision: held.precision(),
            scale: held.scale(),
            bits: int_bits(-coefficient, coefficient).1,
        })
    }

    /// Refuse a count or a sum held in `place` that may not hold it: up to
    /// `rows` rows, each of a value in `range` (a count's each 1). The least
    /// and the most it may reach otherwise.
    fn held_count(
        &self,
        aggregate: &str,
        column: &str,
        place: &ValueType,
        rows: &SizeTerm,
        (low, high): (i128, i128),
        line: Option<u32>,
    ) -> Result<(i128, i128), Located<ForgeError>> {
        let Some((place_low, place_high)) = scope::place_range(place) else {
            return Err(self.at(
                ValidationError::AttributeRuleViolated {
                    element: format!("<sce:{aggregate}>"),
                    attr: "name".into(),
                    value: column.to_string(),
                    rule: format!(
                        "a {aggregate} is held in a field of an integer type, and this one is \
                         {place}"
                    ),
                },
                line,
            ));
        };
        let most_rows = i128::try_from(rows.most()).unwrap_or(i128::MAX);
        let least = low.min(low.saturating_mul(most_rows));
        let most = high.max(high.saturating_mul(most_rows));
        if least < place_low || most > place_high {
            return Err(self.at(
                ValidationError::ViewAggregateMayOverflow {
                    view: self.view.name.clone(),
                    aggregate: aggregate.to_string(),
                    column: column.to_string(),
                    ty: place.to_string(),
                    most: if least < place_low {
                        format!("{least}, over {rows} rows")
                    } else {
                        format!("{most}, over {rows} rows")
                    },
                },
                line,
            ));
        }
        Ok((least, most))
    }

    /// One key of an order, typed in `scope` and held to D1, by the one total
    /// comparison of D2 every type has: its absent value first under `asc` and
    /// last under `desc`, unless `absent first` or `absent last` says where,
    /// which only a key that may be absent says.
    fn order_key(
        &self,
        scope: &Scope,
        key: &ViewOrderKey,
        line: Option<u32>,
    ) -> Result<PlanOrderKey, Located<ForgeError>> {
        let judged = self.judge(
            scope,
            &key.expr,
            Expected::Hint(InferredType::Unknown),
            line,
        )?;
        self.compared(&judged, &key.expr, "rows are ordered by it", line)?;
        self.total(&judged, &key.expr, line)?;
        let may_be_absent = judged.tree.ty.is_optional() || judged.tree.ty == InferredType::Null;
        if key.absent.is_some() && !may_be_absent {
            return Err(self.at(
                ValidationError::AttributeRuleViolated {
                    element: "<sce:order>".into(),
                    attr: "by".into(),
                    value: key.expr.clone(),
                    rule: format!(
                        "absent first and absent last place an absent value, and `{}` is {}, \
                         which is never absent",
                        key.expr,
                        judged.tree.ty.describe()
                    ),
                },
                line,
            ));
        }
        let absent_first = match key.absent {
            Some(AbsentPlace::First) => true,
            Some(AbsentPlace::Last) => false,
            None => !key.descending,
        };
        Ok(PlanOrderKey {
            expr: self.expr(&judged, &key.expr, None, line)?,
            descending: key.descending,
            absent_first,
            from_key: false,
        })
    }

    /// Plan a nest of a group: its row record's fields from the group's rows,
    /// in the viewer's place first where the plan is lifted, then its order,
    /// completed by the key of those rows, cut at its bound, and its `total`
    /// (D1, D2). `place` is the field of the result's record that holds it: a
    /// record of the result's own scope that declares `rows`, a list of the
    /// nest's row record at its bound, and `total`, an unsigned integer that
    /// holds the group's largest count, the record the build generates for a
    /// nest.
    fn nest(
        &self,
        scope: &Scope,
        nest: &ViewNest,
        place: &ValueType,
        result: &ScopedRecord,
        rows: &SizeTerm,
        rows_key: &[String],
    ) -> Result<PlanNest, Located<ForgeError>> {
        let refuse = |rule: String| {
            self.at(
                ValidationError::AttributeRuleViolated {
                    element: "<sce:nest>".into(),
                    attr: "row".into(),
                    value: format!("record:{}", nest.row),
                    rule,
                },
                nest.line,
            )
        };
        let generated = format!(
            "a record of two fields, rows, a list<record:{}>{}, and total, an unsigned integer",
            nest.row, nest.bound
        );
        let held = match place {
            ValueType::Record { alias } => result.scope.records.get(alias),
            _ => None,
        };
        let Some(held) = held else {
            return Err(refuse(format!(
                "the result's record declares '{}' as {place}, and a nest is {generated}",
                nest.name
            )));
        };
        let rows_type = field_type(held, "rows");
        let total_type = field_type(held, "total");
        let rows_fit = matches!(
            rows_type,
            Some(ValueType::List { elem, max })
                if *max == nest.bound
                    && matches!(elem.as_ref(), ValueType::Record { alias } if *alias == nest.row)
        );
        if held.fields.len() != 2 || !rows_fit || total_type.is_none() {
            return Err(refuse(format!(
                "the result's record declares '{}' as the record '{}', and a nest is {generated}",
                nest.name, held.name
            )));
        }
        let total_bits = count_bits(rows.most());
        if let Some(total_type) = total_type {
            // An unsigned integer, never absent: a nest of no row counts 0.
            let present = !matches!(total_type, ValueType::Optional { .. });
            match scope::place_range(total_type).filter(|_| present) {
                Some((0, high)) => {
                    let most = i128::try_from(rows.most()).unwrap_or(i128::MAX);
                    if most > high {
                        return Err(self.at(
                            ValidationError::ViewAggregateMayOverflow {
                                view: self.view.name.clone(),
                                aggregate: "total".into(),
                                column: format!("{}.total", nest.name),
                                ty: total_type.to_string(),
                                most: format!("{most}, over {rows} rows"),
                            },
                            nest.line,
                        ));
                    }
                }
                _ => {
                    return Err(refuse(format!(
                        "the total of the nest '{}' counts its group's rows and is an unsigned \
                         integer, and the record declares it {total_type}",
                        nest.name
                    )))
                }
            }
        }
        let Some(record) = self.types.records.get(&nest.row) else {
            return Err(self.at(
                ValidationError::InvalidReference {
                    kind: ForgeKind::View,
                    name: nest.row.clone(),
                    what: "record of an event schema this document imports".into(),
                    available: self.types.records.keys().cloned().collect(),
                },
                nest.line,
            ));
        };
        let mut fields: Vec<PlanField> = Vec::new();
        for field in &nest.fields {
            let Some(field_place) = field_type(record, &field.name) else {
                return Err(self.at(
                    ValidationError::AttributeRuleViolated {
                        element: "<sce:field>".into(),
                        attr: "name".into(),
                        value: field.name.clone(),
                        rule: format!(
                            "a field of a nest is a field of its row record '{}', which declares {}",
                            record.name,
                            field_names(record)
                        ),
                    },
                    field.line,
                ));
            };
            let judged = self.judge(
                scope,
                &field.expr,
                Expected::Slot(InferredType::of_value(field_place)),
                field.line,
            )?;
            self.stored(&judged, &field.expr, field_place, field.line)?;
            let expr = self.expr(
                &judged,
                &field.expr,
                Some(InferredType::of_value(field_place)),
                field.line,
            )?;
            fields.push(plan_field(field, expr));
        }
        if let Some((missing, _)) = record
            .fields
            .iter()
            .find(|(name, _)| !nest.fields.iter().any(|f| f.name == *name))
        {
            return Err(refuse(format!(
                "the record '{}' declares the field '{missing}', which no field of the nest gives",
                record.name
            )));
        }
        let mut order: Vec<PlanOrderKey> = self.viewer_order_key().into_iter().collect();
        for key in &nest.order {
            order.push(self.order_key(scope, key, nest.line)?);
        }
        for key in rows_key {
            order.push(PlanOrderKey {
                expr: PlanExpr::name(key),
                descending: false,
                absent_first: true,
                from_key: true,
            });
        }
        let bound = PlanBound::of(&nest.bound);
        if nest.order.is_empty() && u128::from(bound.max) < rows.most() {
            return Err(self.at(
                ValidationError::ViewBoundWithoutOrder {
                    view: self.view.name.clone(),
                    what: format!("the nest '{}'", nest.name),
                    bound: bound.max,
                    most: format!("{rows} ({} rows)", rows.most()),
                },
                nest.line,
            ));
        }
        Ok(PlanNest {
            name: nest.name.clone(),
            record: nest.row.clone(),
            fields,
            order,
            bound,
            total_bits,
        })
    }

    /// Plan a select of the rows at `input` (D1): one row per row, and the key
    /// its fields give (D2).
    fn select(
        &mut self,
        input: OperatorId,
        selected: &[ViewOutputField],
        result: &ScopedRecord,
    ) -> Result<(OperatorId, Vec<String>), Located<ForgeError>> {
        let scope = self.rows_scope();
        let input_key = self.own_key(input);
        let size = self.operators[input].size.clone();
        let mut key_for: Vec<Option<String>> = vec![None; input_key.len()];
        let mut fields: Vec<PlanField> = Vec::new();
        let mut columns: Vec<PlanColumn> = Vec::new();
        // Each column a lookup takes is carried, after the viewer
        // (docs/adr/0194, D3).
        let carried: Vec<String> = self
            .lookups
            .iter()
            .map(|lookup| carried_column(&lookup.name))
            .collect();
        for (lookup, name) in self.lookups.iter().zip(&carried) {
            fields.push(PlanField {
                name: name.clone(),
                expr: lookup.column.clone(),
            });
            columns.push(PlanColumn {
                name: name.clone(),
                ty: lookup.ty.clone(),
            });
        }
        // So is the column a search looks into, which is no key of the rows.
        if let Some(search) = &self.search {
            fields.push(PlanField {
                name: carried_column(&search.name),
                expr: search.column.clone(),
            });
            columns.push(PlanColumn {
                name: carried_column(&search.name),
                ty: ValueType::JsonObject(Box::new(search.column_ty.clone())).to_string(),
            });
        }
        for field in selected {
            let Some(place) = field_type(result, &field.name) else {
                return Err(self.at(
                    ValidationError::AttributeRuleViolated {
                        element: "<sce:field>".into(),
                        attr: "name".into(),
                        value: field.name.clone(),
                        rule: format!(
                            "a column of the query is a field of the result's record '{}', \
                             which declares {}",
                            result.name,
                            field_names(result)
                        ),
                    },
                    field.line,
                ));
            };
            let judged = self.judge(
                &scope,
                &field.expr,
                Expected::Slot(InferredType::of_value(place)),
                field.line,
            )?;
            self.stored(&judged, &field.expr, place, field.line)?;
            let lowered = self.expr(
                &judged,
                &field.expr,
                Some(InferredType::of_value(place)),
                field.line,
            )?;
            if let Some(path) = expr::dotted_path(&judged.tree) {
                let given = closure(vec![path], &self.equal);
                for (at, key) in input_key.iter().enumerate() {
                    if key_for[at].is_none() && given.contains(key) {
                        key_for[at] = Some(field.name.clone());
                    }
                }
            }
            fields.push(plan_field(field, lowered));
            columns.push(PlanColumn {
                name: field.name.clone(),
                ty: place.to_string(),
            });
        }
        let key: Vec<String> = if !input_key.is_empty() && key_for.iter().all(Option::is_some) {
            key_for.into_iter().flatten().collect()
        } else {
            Vec::new()
        };
        let lifted = if key.is_empty() {
            self.lifted_key(Vec::new())
        } else {
            self.lifted_key(carried.into_iter().chain(key.iter().cloned()).collect())
        };
        let at = self.push(Operator::Select { input, fields }, columns, lifted, size);
        Ok((at, key))
    }
}

/// The columns of the rows of `alias` over `rows`, optional where it is the right
/// side of a left join.
fn alias_columns(alias: &str, rows: &TableRows, optional: bool) -> Vec<PlanColumn> {
    let spell = |ty: &str| {
        if optional && !ty.starts_with("optional<") {
            format!("optional<{ty}>")
        } else {
            ty.to_string()
        }
    };
    let mut columns = Vec::new();
    if let Some(key) = &rows.key_spelled {
        columns.push(PlanColumn {
            name: format!("{alias}.key"),
            ty: spell(key.as_str()),
        });
    }
    if let Some(row) = &rows.row_spelled {
        columns.push(PlanColumn {
            name: format!("{alias}.row"),
            ty: spell(row.as_str()),
        });
    }
    columns
}

/// The type the field `name` of `record` is declared with.
fn field_type<'r>(record: &'r ScopedRecord, name: &str) -> Option<&'r ValueType> {
    record
        .fields
        .iter()
        .find(|(field, _)| field == name)
        .map(|(_, ty)| ty)
}

/// The fields `record` declares, as a refusal lists them.
fn field_names(record: &ScopedRecord) -> String {
    record
        .fields
        .iter()
        .map(|(name, _)| name.as_str())
        .collect::<Vec<_>>()
        .join(", ")
}

/// A column of the document as the plan holds it, its expression `expr`.
fn plan_field(field: &ViewOutputField, expr: PlanExpr) -> PlanField {
    PlanField {
        name: field.name.clone(),
        expr,
    }
}

/// Whether `known` holds `path` or a value `path` is a part of.
fn covers(known: &[String], path: &str) -> bool {
    known.iter().any(|held| {
        path == held
            || path
                .strip_prefix(held.as_str())
                .is_some_and(|rest| rest.starts_with('.'))
    })
}

/// `start` and every path the equalities `equal` give of one it covers.
fn closure(mut known: Vec<String>, equal: &[(String, String)]) -> Vec<String> {
    loop {
        let mut grew = false;
        for (a, b) in equal {
            if covers(&known, a) && !known.contains(b) {
                known.push(b.clone());
                grew = true;
            }
            if covers(&known, b) && !known.contains(a) {
                known.push(a.clone());
                grew = true;
            }
        }
        if !grew {
            return known;
        }
    }
}

/// The paths `tree` reads, each the longest a member chain spells.
fn maximal_paths(tree: &TypedExpr) -> Vec<String> {
    if let Some(path) = expr::dotted_path(tree) {
        return vec![path];
    }
    let mut paths = Vec::new();
    let children = match &tree.kind {
        // A call's callee is a function's name, not a value a row holds.
        ExprKind::Call { args, .. } => args.iter().collect(),
        _ => tree.children(),
    };
    for child in children {
        paths.extend(maximal_paths(child));
    }
    paths
}

/// The value of the left side `tree` equates `right_key` with, where `tree`
/// is that equality or a conjunction holding it, and its other side reads no
/// name of `right_alias`: a join on the right side's key, which a left row meets
/// once at most. The value is its path, or its text where it is no path.
fn equated_with(tree: &TypedExpr, right_key: &str, right_alias: &str) -> Option<String> {
    match &tree.kind {
        ExprKind::Binary {
            op: BinOp::StrictEq,
            left,
            right,
        } => {
            let (l, r) = (expr::dotted_path(left), expr::dotted_path(right));
            if r.as_deref() == Some(right_key) && !reads_alias(left, right_alias) {
                return Some(l.unwrap_or_default());
            }
            if l.as_deref() == Some(right_key) && !reads_alias(right, right_alias) {
                return Some(r.unwrap_or_default());
            }
            None
        }
        ExprKind::Binary {
            op: BinOp::And,
            left,
            right,
        } => equated_with(left, right_key, right_alias)
            .or_else(|| equated_with(right, right_key, right_alias)),
        _ => None,
    }
}

/// The first JSON object of no schema `tree` compares with another, or reads a
/// member of, its names those of `scope`, and what the expression does with it: an
/// expression of a view does neither, the conjunct a parameter's search is having
/// been taken out of its where before.
fn json_object_use(scope: &Scope, tree: &TypedExpr) -> Option<(HeldJsonObject, &'static str)> {
    let (value, used) = match &tree.kind {
        ExprKind::Binary {
            op: BinOp::StrictEq | BinOp::StrictNeq,
            left,
            right,
        } if !scope.objects_of(right).is_empty() => {
            (Some(left.as_ref()), "it is compared with another")
        }
        ExprKind::Call { args, .. } => (args.first(), "a member of it is read"),
        _ => (None, ""),
    };
    value
        .and_then(|value| scope.objects_of(value).first().map(|held| (*held).clone()))
        .map(|held| (held, used))
        .or_else(|| {
            tree.children()
                .into_iter()
                .find_map(|child| json_object_use(scope, child))
        })
}

/// Every identifier `tree` reads, in the order it is written.
fn identifiers(tree: &TypedExpr, into: &mut Vec<String>) {
    if let ExprKind::Ident(name) = &tree.kind {
        into.push(name.clone());
    }
    for child in tree.children() {
        identifiers(child, into);
    }
}

/// The top-level conjuncts of `tree`, in the order they are written.
fn conjuncts_of<'t>(tree: &'t TypedExpr, into: &mut Vec<&'t TypedExpr>) {
    match &tree.kind {
        ExprKind::Binary {
            op: BinOp::And,
            left,
            right,
        } => {
            conjuncts_of(left, into);
            conjuncts_of(right, into);
        }
        _ => into.push(tree),
    }
}

/// The comparison `b OP' a` that `a OP b` is: an order comparison reversed,
/// any other as it is.
fn mirrored(op: BinOp) -> BinOp {
    match op {
        BinOp::Lt => BinOp::Gt,
        BinOp::LtEq => BinOp::GtEq,
        BinOp::Gt => BinOp::Lt,
        BinOp::GtEq => BinOp::LtEq,
        other => other,
    }
}

/// Each column of the result a field of `shape` gives as a column of the rows,
/// a path, by its name and that path, and whether it carries the column
/// unchanged into the result (docs/adr/0194, D2): every such field of a select,
/// and a field of a group whose by holds its column, the columns `lookups` take
/// among them, which the group's by gains (D3).
fn result_paths(shape: &ViewShape, lookups: &[Lookup]) -> Vec<(String, String, bool)> {
    let path = |text: &str| {
        expr::parse_to_ast(text)
            .ok()
            .and_then(|tree| expr::dotted_path(&tree))
    };
    match shape {
        ViewShape::Select(select) => select
            .fields
            .iter()
            .filter_map(|field| Some((field.name.clone(), path(&field.expr)?, true)))
            .collect(),
        ViewShape::Group(group) => {
            let by: Vec<String> = group
                .by
                .iter()
                .filter_map(|by| path(by))
                .chain(lookups.iter().map(|lookup| lookup.path.clone()))
                .collect();
            group
                .outputs
                .iter()
                .filter_map(|output| match output {
                    ViewGroupOutput::Field(field) => {
                        let column = path(&field.expr)?;
                        let unchanged = by.contains(&column);
                        Some((field.name.clone(), column, unchanged))
                    }
                    _ => None,
                })
                .collect()
        }
    }
}

/// Whether `tree` reads a name of `alias`.
fn reads_alias(tree: &TypedExpr, alias: &str) -> bool {
    matches!(&tree.kind, ExprKind::Ident(name) if name == alias)
        || tree
            .children()
            .into_iter()
            .any(|child| reads_alias(child, alias))
}

/// The width of a floating place, through an optional value.
fn float_place_bits(ty: &ValueType) -> Option<u8> {
    match ty {
        ValueType::Optional { elem } => float_place_bits(elem),
        ValueType::Scalar(SceType::Float32) => Some(32),
        ValueType::Scalar(SceType::Float64) => Some(64),
        _ => None,
    }
}

/// The width of a floating value, through an optional value.
fn float_bits(ty: InferredType) -> Option<u8> {
    match ty {
        InferredType::Float { bits }
        | InferredType::Optional(OptionalElem::Number(NumericBaseType::Float { bits })) => {
            Some(bits)
        }
        InferredType::UntypedFloat => Some(64),
        _ => None,
    }
}

/// The bits of a long accumulator (Kulisch and Miranker 1981) that holds the
/// exact sum of up to `rows` finite values of the IEEE 754 binary format of
/// `format` bits: every bit from the least of a subnormal to the most of the
/// largest finite value, as many more as the count of terms may carry, and a
/// sign.
fn long_accumulator_bits(format: u8, rows: u128) -> u32 {
    // The exponent range and the precision of binary32 and binary64.
    let (max_exponent, min_exponent, precision): (i32, i32, i32) = match format {
        32 => (127, -126, 24),
        _ => (1023, -1022, 53),
    };
    let span = (max_exponent + 1) - (min_exponent - precision + 1);
    let carry = 128 - rows.leading_zeros();
    u32::try_from(span).unwrap_or(u32::MAX) + carry + 1
}

/// Whether an integer that holds every value from `least` to `most` is signed,
/// and the fewest bits of one.
fn int_bits(least: i128, most: i128) -> (bool, u32) {
    if least >= 0 {
        (false, (128 - most.leading_zeros()).max(1))
    } else {
        let magnitude = most.max(-(least + 1));
        (true, 128 - magnitude.leading_zeros() + 1)
    }
}

/// The plan of a document of relations a read view is.
impl Read {
    fn relations(&self) -> Option<&RelationsPlan> {
        match &self.plan.body {
            super::plan::PlanBody::Relations(relations) => Some(relations),
            super::plan::PlanBody::Query(_) => None,
        }
    }

    /// Whether it is a query view that declares parameters (docs/adr/0194, D10).
    fn has_parameters(&self) -> bool {
        matches!(&self.plan.body, super::plan::PlanBody::Query(query) if !query.parameters.is_empty())
    }

    /// Whether it is a query view that keeps the rows of everyone once, beside its
    /// viewers' (docs/adr/0194, the amendment of 2026-12-27, A3).
    fn keeps_everyones_rows_once(&self) -> bool {
        matches!(
            &self.plan.body,
            super::plan::PlanBody::Query(query) if query.everyone == Some(EveryoneRows::Once)
        )
    }

    /// The record, the key and the bound of the result a read query view has.
    fn query_result(&self) -> Option<(&String, &Vec<String>, PlanBound)> {
        match &self.plan.body {
            super::plan::PlanBody::Query(query) => Some((
                &query.result.record,
                &query.result.key,
                query.result.bound.clone(),
            )),
            super::plan::PlanBody::Relations(_) => None,
        }
    }
}
