// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The judge of a statechart's graphs and of the statements over them
//! (docs/adr/0165, D1, D3 and D6).
//!
//! A graph is judged once, where the document's variables have been, in the
//! scope every expression of the document is read in with the entry of its
//! `edges` bound beside it: `key`, and `row` for a map's value, as a
//! `<foreach>` over the table would bind its item and its key. What the judge
//! proves of it is kept ([`JudgedGraph`]) for the statements that name it: the
//! type of a vertex, the bound of the vertices, the type of an entry's key and
//! the largest weight an arc may have.
//!
//! A statement is judged where it stands, in the scope its neighbours are, so
//! its roots read a loop's item where it stands in the loop. Each refusal has a
//! code of its own (`graph/*`), placed on the attribute it is about. What the
//! statement is proved to be here is what lets its lowering hold no error path
//! (docs/adr/0133, D1): its expressions are total, each result is a variable
//! of the type the statement writes whose bound holds every vertex, and the
//! distance it sums stays within its type.

use super::{enum_fields, record_schema, Judge, ScopedNames};
use crate::attribute_spelling::AttributeSpelling;
use crate::forge::error::{ForgeError, Located, ValidationError};
use crate::forge::expr::{Expected, ExprKind};
use crate::forge::expression_site::ExpressionSite;
use crate::forge::graph::{
    ResultRole, Search, ENTRY_KEY, ENTRY_ROW, ORDER_OUTCOME_DOCUMENT, WEIGHT,
};
use crate::forge::model::SceType;
use crate::forge::type_ctx::LoopVariables;
use crate::forge::types::{InferredType, TypeCtx};
use crate::forge::value_path::Place;
use crate::forge::value_type::{bound_order, Bound, BoundOrder, ValueType};
use crate::forge::view::scope::{judged_in, store_failure, value_range, Judged};
use crate::model::{Action, GraphDecl, GraphStatement, SCXMLModel, Variable};

/// What the judge proved of a graph it accepted, for the statements that name
/// it.
pub(super) struct JudgedGraph {
    /// The declaration, as the document wrote it.
    decl: GraphDecl,
    /// A vertex: a key of `nodes`.
    vertex: Place,
    /// The bound of `nodes`, the most vertices there are.
    nodes_bound: Bound,
    /// The key of an entry of `edges`, which names an arc.
    edge_key: Place,
    /// The largest weight the build proves of an arc; `None` for a graph
    /// that declares no weight.
    largest_weight: Option<u128>,
}

/// Why an expression is no vertex of a graph.
enum Unfit {
    /// It is of another type: what it is.
    Type(String),
    /// It is of the type and may fail: why.
    MayFail(String),
}

/// The bound of the map, the set or the list `ty` is; `None` for any other
/// type.
fn held_bound(ty: &ValueType) -> Option<&Bound> {
    match ty {
        ValueType::Map { max, .. } | ValueType::Set { max, .. } | ValueType::List { max, .. } => {
            Some(max)
        }
        ValueType::Scalar(_)
        | ValueType::Text { .. }
        | ValueType::Regexp { .. }
        | ValueType::Bytes { .. }
        | ValueType::Optional { .. }
        | ValueType::Record { .. }
        | ValueType::Union { .. }
        | ValueType::Decimal(_)
        | ValueType::Param { .. }
        | ValueType::Inductive { .. } => None,
    }
}

/// Whether a result of the bound `result` holds an entry for every vertex of
/// a table of the bound `nodes` (docs/adr/0165, D6): the numbers the build
/// holds for both, after each limit a build moves, are compared, so two bounds
/// of one name always agree and two of different names agree in the builds
/// whose limits keep them so.
fn holds_every_vertex(result: &Bound, nodes: &Bound) -> bool {
    bound_order(nodes, result, &|_| 1) == BoundOrder::Fits
}

/// Whether a value of `ty` is one an expression computes: a number, a bool or
/// a text. Every other vertex is taken whole from a place that holds one, an
/// enum's value apart, which names its variant, and a record, which is taken
/// by its name as the key of a map takes one ([`Judge::record_vertex`]).
fn computed(ty: &ValueType) -> bool {
    match ty {
        ValueType::Text { .. } | ValueType::Regexp { .. } => true,
        ValueType::Scalar(scalar) => !matches!(scalar, SceType::Enum(_)),
        ValueType::Bytes { .. }
        | ValueType::Optional { .. }
        | ValueType::Record { .. }
        | ValueType::Union { .. }
        | ValueType::List { .. }
        | ValueType::Map { .. }
        | ValueType::Set { .. }
        | ValueType::Decimal(_)
        | ValueType::Param { .. }
        | ValueType::Inductive { .. } => false,
    }
}

/// The integers the expression `judged` may be, read in `ctx`: a literal's
/// own value, or what the interval analysis proves of it (docs/adr/0133, D1)
/// and failing that every value of the type it was judged at, held within the
/// values of `own`, the type the expression has before the place it is summed
/// in widens it. Each is a range the value lies in, so their meet is one.
fn integer_range(judged: &Judged, own: InferredType, ctx: &TypeCtx<'_>) -> Option<(i128, i128)> {
    if let ExprKind::NumberLit(literal) = &judged.tree.kind {
        return crate::forge::model::parse_int_literal(literal.trim()).map(|n| (n, n));
    }
    let proven = crate::forge::int_ranges::proven_range(&judged.tree, ctx)
        .or_else(|| value_range(judged.tree.ty));
    match (proven, value_range(own)) {
        (Some((least, most)), Some((own_least, own_most))) => {
            Some((least.max(own_least), most.min(own_most)))
        }
        (range, None) | (None, range) => range,
    }
}

/// Whether the expression `written` reads the name `name`, as its parsed tree
/// has it: `row` in `row.a`, and never `a`. An expression that does not parse
/// reads nothing, and is refused where it is judged.
fn reads(written: &str, name: &str) -> bool {
    crate::forge::expr::read_identifiers(written)
        .is_ok_and(|names| names.iter().any(|read| read == name))
}

/// The graphs `graphs` holds, as a refusal names what a document declares.
fn declared(graphs: &[JudgedGraph]) -> String {
    let ids: Vec<String> = graphs
        .iter()
        .map(|held| format!("'{}'", held.decl.id))
        .collect();
    match ids.as_slice() {
        [] => "no graph".to_string(),
        [one] => format!("the graph {one}"),
        many => format!("the graphs {}", many.join(", ")),
    }
}

/// The results `search` may name, as a refusal lists them: `hops, parent,
/// first or via`.
fn results_of(search: Search) -> String {
    let names: Vec<&str> = search.results().iter().map(|role| role.attr()).collect();
    match names.as_slice() {
        [] => String::new(),
        [one] => (*one).to_string(),
        [most @ .., last] => format!("{} or {last}", most.join(", ")),
    }
}

impl Judge<'_> {
    /// A refusal of the graph `decl`, placed on its attribute `attr`, or on
    /// the element where the document does not write the attribute.
    fn at_graph(
        &self,
        decl: &GraphDecl,
        attr: &str,
        error: ValidationError,
    ) -> Located<ForgeError> {
        let spelling = decl.spellings.get(attr);
        let at = decl.source_location.as_ref();
        Located::new(
            error.into(),
            self.diag_label,
            spelling
                .map(AttributeSpelling::row)
                .or_else(|| at.and_then(|at| at.line)),
            spelling
                .map(AttributeSpelling::col)
                .or_else(|| at.and_then(|at| at.col)),
        )
    }

    /// A refusal of the statement `action`, placed on its attribute `attr`,
    /// or on the element where the statement does not write the attribute.
    fn at_statement(
        &self,
        action: &Action,
        attr: &str,
        error: ValidationError,
    ) -> Located<ForgeError> {
        let spelling = action.spellings.get(attr);
        let at = action.source_location.as_ref();
        Located::new(
            error.into(),
            self.diag_label,
            spelling
                .map(AttributeSpelling::row)
                .or_else(|| at.and_then(|at| at.line)),
            spelling
                .map(AttributeSpelling::col)
                .or_else(|| at.and_then(|at| at.col)),
        )
    }

    /// Each graph `model` declares, judged in `ctx`, the scope of the
    /// document's variables, and kept for the statements that name it
    /// (docs/adr/0165, D1). A second graph of one id is refused where it is
    /// declared.
    pub(super) fn judge_graphs(
        &self,
        ctx: &TypeCtx<'_>,
        model: &SCXMLModel,
    ) -> Result<(), Located<ForgeError>> {
        for decl in &model.graphs {
            let taken = self
                .graphs
                .borrow()
                .iter()
                .any(|held| held.decl.id == decl.id);
            if taken {
                return Err(self.at_graph(
                    decl,
                    "id",
                    ValidationError::GraphDuplicateGraph {
                        graph: decl.id.clone(),
                    },
                ));
            }
            let judged = self.graph(ctx, decl)?;
            self.graphs.borrow_mut().push(judged);
        }
        Ok(())
    }

    /// The graph `decl`, judged: its two tables maps or sets of the
    /// document, its `tail` and `head` vertices, its `weight` an unsigned
    /// integer, and each of the three total.
    fn graph(
        &self,
        ctx: &TypeCtx<'_>,
        decl: &GraphDecl,
    ) -> Result<JudgedGraph, Located<ForgeError>> {
        let nodes = self.graph_table(decl, "nodes", &decl.nodes)?;
        let edges = self.graph_table(decl, "edges", &decl.edges)?;
        let not_a_table = |attr: &str, name: &str, held: &Place| {
            self.at_graph(
                decl,
                attr,
                ValidationError::GraphTableNotMap {
                    graph: decl.id.clone(),
                    attr: attr.to_string(),
                    name: name.trim().to_string(),
                    found: format!("'{}' is a variable of `{}`", name.trim(), held.ty),
                },
            )
        };
        let (Some(vertex), Some(nodes_bound)) = (nodes.map_key(), held_bound(&nodes.ty)) else {
            return Err(not_a_table("nodes", &decl.nodes, &nodes));
        };
        let Some(edge_key) = edges.map_key() else {
            return Err(not_a_table("edges", &decl.edges, &edges));
        };
        let row = edges.map_value();
        // The names an entry is read by hide nothing the document declares:
        // an expression of the graph may read the document's variables too.
        for (name, bound) in [(ENTRY_KEY, true), (ENTRY_ROW, row.is_some())] {
            if bound && ctx.declares(name) {
                let at = decl.source_location.as_ref();
                return Err(self.rule_at(
                    format!("<sce:graph id=\"{}\">", decl.id),
                    &format!(
                        "the expressions of a graph read an entry of its edges as `{ENTRY_KEY}` \
                         and, for a map, `{ENTRY_ROW}` (docs/adr/0165, D1), and `{name}` \
                         already names something of the document, which the entry would hide: \
                         give that another name"
                    ),
                    at.and_then(|at| at.line),
                    at.and_then(|at| at.col),
                    "",
                    name,
                ));
            }
        }
        let largest_weight = self.in_entry(ctx, &edge_key, row.as_ref(), |entry| {
            self.endpoint(entry, decl, "tail", &decl.tail, &vertex)?;
            self.endpoint(entry, decl, "head", &decl.head, &vertex)?;
            self.weight(entry, decl)
        })?;
        Ok(JudgedGraph {
            decl: decl.clone(),
            vertex,
            nodes_bound: nodes_bound.clone(),
            edge_key,
            largest_weight,
        })
    }

    /// The map or set variable the attribute `attr` of `decl` names, as a
    /// place; a name of anything else is refused (`graph/table-not-map`).
    fn graph_table(
        &self,
        decl: &GraphDecl,
        attr: &str,
        name: &str,
    ) -> Result<Place, Located<ForgeError>> {
        let name = name.trim();
        let held = self
            .scope
            .map_variable(name)
            .and_then(|(variable, _)| crate::forge::value_path::variable_place(variable));
        held.ok_or_else(|| {
            let found = match self.scope.variables.iter().find(|v| v.id == name) {
                Some(variable) => format!(
                    "'{name}' is a variable of `{}`",
                    variable
                        .value_type
                        .as_ref()
                        .map(crate::forge::model::AlgorithmValueType::as_attr)
                        .unwrap_or_default()
                ),
                None => format!("'{name}' names no variable of the document"),
            };
            self.at_graph(
                decl,
                attr,
                ValidationError::GraphTableNotMap {
                    graph: decl.id.clone(),
                    attr: attr.to_string(),
                    name: name.to_string(),
                    found,
                },
            )
        })
    }

    /// `judge` run in `ctx` with an entry of a graph's `edges` bound beside
    /// it: its key as `key` and, for a map, its value as `row`
    /// (docs/adr/0165, D1), each bound as a `<foreach>` over the table binds
    /// its key and its item ([`Judge::foreach`]), a record's fields and the
    /// enums they hold among it.
    fn in_entry<T>(
        &self,
        ctx: &TypeCtx<'_>,
        key: &Place,
        row: Option<&Place>,
        judge: impl FnOnce(&TypeCtx<'_>) -> T,
    ) -> T {
        let variable = |name: &str, place: &Place| {
            LoopVariables::of_place(
                name,
                None,
                Some(place.clone()),
                record_schema(self.scope, self.schemas, place),
            )
        };
        let variables = match row {
            Some(row) => variable(ENTRY_ROW, row).with_key(variable(ENTRY_KEY, key)),
            None => variable(ENTRY_KEY, key),
        };
        let entry = variables.bind(ctx);
        let bound: Vec<(&str, &Place)> = std::iter::once((ENTRY_KEY, key))
            .chain(row.map(|row| (ENTRY_ROW, row)))
            .collect();
        let mut records_bound = 0;
        let mut enum_paths_bound = 0;
        for (name, place) in &bound {
            let Some(alias) = self.statechart_record_alias(place) else {
                continue;
            };
            if let Some(schema) = self.lift_schemas.get(&alias) {
                let paths = enum_fields(name, schema);
                enum_paths_bound += paths.len();
                self.loop_enum_paths.borrow_mut().extend(paths);
            }
            self.loop_records
                .borrow_mut()
                .push(((*name).to_string(), alias));
            records_bound += 1;
        }
        self.loop_names
            .borrow_mut()
            .extend(bound.iter().map(|(name, _)| (*name).to_string()));
        let judged = judge(&entry);
        let kept = self.loop_names.borrow().len() - bound.len();
        self.loop_names.borrow_mut().truncate(kept);
        let kept = self.loop_enum_paths.borrow().len() - enum_paths_bound;
        self.loop_enum_paths.borrow_mut().truncate(kept);
        let kept = self.loop_records.borrow().len() - records_bound;
        self.loop_records.borrow_mut().truncate(kept);
        judged
    }

    /// The `tail` or the `head` of `decl`, `written` in its attribute `attr`
    /// and read in `entry`: a vertex ([`Self::vertex_value`]), refused as of
    /// another type (`graph/endpoint-type-mismatch`) or as one that may fail
    /// (`graph/expression-may-fail`).
    fn endpoint(
        &self,
        entry: &TypeCtx<'_>,
        decl: &GraphDecl,
        attr: &str,
        written: &str,
        vertex: &Place,
    ) -> Result<(), Located<ForgeError>> {
        let spelling = decl.spellings.get(attr);
        match self.vertex_value(entry, written, spelling, vertex)? {
            Ok(()) => Ok(()),
            Err(Unfit::Type(found)) => Err(self.at_graph(
                decl,
                attr,
                ValidationError::GraphEndpointTypeMismatch {
                    graph: decl.id.clone(),
                    attr: attr.to_string(),
                    expr: written.trim().to_string(),
                    expected: vertex.ty.to_string(),
                    found,
                },
            )),
            Err(Unfit::MayFail(why)) => Err(self.at_graph(
                decl,
                attr,
                ValidationError::GraphExpressionMayFail {
                    at: format!("<sce:graph id=\"{}\"> {attr}", decl.id),
                    expr: written.trim().to_string(),
                    why,
                },
            )),
        }
    }

    /// `written` judged in `ctx` as a vertex of a graph whose vertices are
    /// values of `vertex`, the key type of its `nodes`, as an assignment to a
    /// place of that type is judged and held total besides (docs/adr/0133,
    /// D1): a number, a bool or a text is the value of an expression of its
    /// type that cannot fail and that the type holds every value of; a value
    /// of an enum names its variant or a place that holds one; a record is
    /// named whole, as the key of a map is ([`Self::record_vertex`]); and every
    /// other vertex is taken whole from a place that holds a value of the
    /// type, since nothing in an expression makes one. The outer refusal is
    /// the expression's own, as any expression's is.
    fn vertex_value(
        &self,
        ctx: &TypeCtx<'_>,
        written: &str,
        spelling: Option<&AttributeSpelling>,
        vertex: &Place,
    ) -> Result<Result<(), Unfit>, Located<ForgeError>> {
        let written = written.trim();
        if let ValueType::Record { alias } = &vertex.ty {
            return Ok(self.record_vertex(ctx, written, spelling, alias, vertex));
        }
        let ty = self.expr(
            ctx,
            written,
            spelling,
            Expected::Hint(InferredType::Unknown),
        )?;
        let found = || format!("a value of `{}`", self.spelled_type(ctx, written, ty));
        let total = |expected: Expected| {
            judged_in(written, ctx, expected).map_err(|refusal| {
                Located::in_file(
                    ExpressionSite::new(written, spelling).place(refusal),
                    self.diag_label,
                )
            })
        };
        if let ValueType::Scalar(SceType::Enum(reference)) = &vertex.ty {
            if self
                .expr_of_enum(ctx, written, spelling, &reference.alias)
                .is_err()
            {
                return Ok(Err(Unfit::Type(found())));
            }
            let judged = total(Expected::Hint(InferredType::Unknown))?;
            return Ok(judged
                .may_fail
                .map_or(Ok(()), |why| Err(Unfit::MayFail(why))));
        }
        if computed(&vertex.ty) {
            let slot = InferredType::of_value(&vertex.ty);
            let of_slot = match slot {
                InferredType::Int { .. } => {
                    matches!(ty, InferredType::Int { .. } | InferredType::UntypedInt)
                }
                other => ty == other,
            };
            if !of_slot {
                return Ok(Err(Unfit::Type(found())));
            }
            let judged = total(Expected::Slot(slot))?;
            let may_fail = judged
                .may_fail
                .clone()
                .or_else(|| store_failure(&judged, &vertex.ty));
            return Ok(may_fail.map_or(Ok(()), |why| Err(Unfit::MayFail(why))));
        }
        let Some(held) = self.whole_place(ctx, written) else {
            return Ok(Err(Unfit::Type(found())));
        };
        let base = &self.scope.type_scope;
        let names = ScopedNames {
            from: crate::forge::value_path::scope_at(base, &held.scope),
            to: crate::forge::value_path::scope_at(base, &vertex.scope),
        };
        if crate::forge::value_type::fits(&held.ty, &vertex.ty, &names).is_err() {
            return Ok(Err(Unfit::Type(found())));
        }
        let judged = total(Expected::Hint(InferredType::Unknown))?;
        Ok(judged
            .may_fail
            .map_or(Ok(()), |why| Err(Unfit::MayFail(why))))
    }

    /// `written` as a vertex of a graph whose vertices are records of the
    /// schema `alias`, the key type `vertex` of its `nodes`: taken as the key
    /// of a map takes a record (docs/adr/0108, D3, [`Self::record_named`]), by
    /// the name of a record of the schema, a record variable, the item or the
    /// key a `<foreach>` binds, or an entry's `key` or `row`, or as the
    /// payload of the event the transition is on, taken whole. A record named
    /// whole is read where it is held, which cannot fail, and is what the
    /// lowering of a map's key lowers. Anything else is no vertex: a record a
    /// field holds among them, which no name holds whole.
    fn record_vertex(
        &self,
        ctx: &TypeCtx<'_>,
        written: &str,
        spelling: Option<&AttributeSpelling>,
        alias: &str,
        vertex: &Place,
    ) -> Result<(), Unfit> {
        if self
            .record_named("sce:graph", "vertex", written, spelling, alias, "")
            .is_ok()
        {
            return Ok(());
        }
        // A record of the vertices' schema that a place holds is told apart
        // from a value of another type by the rule a copy between two places
        // is judged by, whatever alias each document names the schema by.
        let base = &self.scope.type_scope;
        let of_the_schema = |held: &Place| {
            let names = ScopedNames {
                from: crate::forge::value_path::scope_at(base, &held.scope),
                to: crate::forge::value_path::scope_at(base, &vertex.scope),
            };
            crate::forge::value_type::fits(&held.ty, &vertex.ty, &names).is_ok()
        };
        Err(Unfit::Type(match self.whole_place(ctx, written) {
            Some(held) if of_the_schema(&held) => format!(
                "a record no name holds whole, where a record is taken by its name (a record \
                 variable of `{}`, the item or the key a <foreach> binds, an entry's \
                 `{ENTRY_KEY}` or `{ENTRY_ROW}`, or the payload of the event, `_event.data`)",
                vertex.ty
            ),
            Some(held) => format!("a value of `{}`", held.ty),
            None => "no record taken whole by its name".to_string(),
        }))
    }

    /// The `weight` of `decl`, read in `entry`: an expression of an unsigned
    /// integer type that cannot fail (docs/adr/0165, D1 and D2), and the
    /// largest value the build proves of it (D6). `None` for a graph that
    /// declares none.
    fn weight(
        &self,
        entry: &TypeCtx<'_>,
        decl: &GraphDecl,
    ) -> Result<Option<u128>, Located<ForgeError>> {
        let written = decl.weight.trim();
        if written.is_empty() {
            return Ok(None);
        }
        let spelling = decl.spellings.get("weight");
        let ty = self.expr(
            entry,
            written,
            spelling,
            Expected::Hint(InferredType::Unknown),
        )?;
        let not_unsigned = |found: String| {
            self.at_graph(
                decl,
                "weight",
                ValidationError::GraphWeightNotUnsignedInteger {
                    graph: decl.id.clone(),
                    expr: written.to_string(),
                    found,
                },
            )
        };
        let unsigned = matches!(
            ty,
            InferredType::Int { signed: false, .. } | InferredType::UntypedInt
        );
        if !unsigned {
            return Err(not_unsigned(format!(
                "a value of `{}`",
                self.spelled_type(entry, written, ty)
            )));
        }
        let judged = judged_in(written, entry, Expected::Slot(WEIGHT)).map_err(|refusal| {
            Located::in_file(
                ExpressionSite::new(written, spelling).place(refusal),
                self.diag_label,
            )
        })?;
        if let Some(why) = &judged.may_fail {
            return Err(self.at_graph(
                decl,
                "weight",
                ValidationError::GraphExpressionMayFail {
                    at: format!("<sce:graph id=\"{}\"> weight", decl.id),
                    expr: written.to_string(),
                    why: why.clone(),
                },
            ));
        }
        match integer_range(&judged, ty, entry) {
            Some((least, most)) if least >= 0 => Ok(Some(most.unsigned_abs())),
            Some((least, _)) => Err(not_unsigned(format!(
                "a number that may be {least}, below zero"
            ))),
            None => Err(not_unsigned(format!(
                "a value of `{}`",
                self.spelled_type(entry, written, ty)
            ))),
        }
    }

    /// The statement `action` over a graph, `search`, judged in `ctx`, the
    /// scope it stands in (docs/adr/0165, D3 and D6): the graph it names is
    /// one of the document's; a shortest-paths search reads a weight; a
    /// search names a result; its roots are a vertex or a set of vertices,
    /// and total; each result is a variable of the document that the
    /// statement does not read, of the type the statement writes and of a
    /// bound that holds every vertex; and a distance it writes stays in its
    /// type.
    pub(super) fn graph_statement(
        &self,
        ctx: &TypeCtx<'_>,
        action: &Action,
        search: Search,
    ) -> Result<(), Located<ForgeError>> {
        let Some(statement) = action.graph_statement.as_ref() else {
            return Ok(());
        };
        let element = format!("sce:{}", search.element());
        let graphs = self.graphs.borrow();
        let Some(graph) = graphs
            .iter()
            .find(|held| held.decl.id == statement.graph.trim())
        else {
            return Err(self.at_statement(
                action,
                "graph",
                ValidationError::GraphUnknownGraph {
                    statement: element,
                    graph: statement.graph.trim().to_string(),
                    declared: declared(&graphs),
                },
            ));
        };
        if search == Search::ShortestPaths && graph.largest_weight.is_none() {
            return Err(self.at_statement(
                action,
                "graph",
                ValidationError::GraphUnweighted {
                    graph: graph.decl.id.clone(),
                },
            ));
        }
        // A prune's effect is on its graph's tables, so it alone names no
        // result and is still a statement.
        if search != Search::Prune && statement.results.is_empty() {
            return Err(self.at_statement(
                action,
                "graph",
                ValidationError::GraphNoResult {
                    statement: element,
                    graph: graph.decl.id.clone(),
                    results: results_of(search),
                },
            ));
        }
        self.roots(ctx, action, &element, statement, graph)?;
        for (at, result) in statement.results.iter().enumerate() {
            let Some(role) = ResultRole::of_attr(&result.name) else {
                continue;
            };
            let name = result.variable.trim();
            let refused = |error: ValidationError| self.at_statement(action, role.attr(), error);
            let variable = self.result_variable(name).map_err(|why| {
                refused(ValidationError::GraphResultTarget {
                    statement: element.clone(),
                    result: role.attr().to_string(),
                    variable: name.to_string(),
                    why,
                })
            })?;
            let earlier = statement.results[..at]
                .iter()
                .find(|other| other.variable.trim() == name)
                .map(|other| other.name.as_str());
            if let Some(why) = read_by_its_statement(name, statement, graph, earlier) {
                return Err(refused(ValidationError::GraphResultAliasesInput {
                    statement: element.clone(),
                    result: role.attr().to_string(),
                    variable: name.to_string(),
                    why,
                }));
            }
            let held = crate::forge::value_path::variable_place(variable);
            let written = held
                .as_ref()
                .is_some_and(|held| self.is_result(role, &held.ty, graph));
            let Some(held) = held.filter(|_| written) else {
                return Err(refused(ValidationError::GraphResultTypeMismatch {
                    statement: element.clone(),
                    result: role.attr().to_string(),
                    variable: name.to_string(),
                    expected: result_type(role, graph),
                    found: variable
                        .value_type
                        .as_ref()
                        .map(crate::forge::model::AlgorithmValueType::as_attr)
                        .unwrap_or_default(),
                }));
            };
            if let Some(bound) = held_bound(&held.ty) {
                if !holds_every_vertex(bound, &graph.nodes_bound) {
                    return Err(refused(ValidationError::GraphResultBoundBelowNodes {
                        statement: element.clone(),
                        result: role.attr().to_string(),
                        variable: name.to_string(),
                        bound: bound.upper(),
                        nodes: graph.decl.nodes.trim().to_string(),
                        nodes_bound: graph.nodes_bound.upper(),
                    }));
                }
            }
            if role == ResultRole::Distance {
                self.distance_fits(action, graph)?;
            }
        }
        Ok(())
    }

    /// The roots of the statement `action` over `graph` (docs/adr/0165, D2):
    /// the name of a set variable of vertices, or a vertex
    /// ([`Self::vertex_value`]). A `<sce:topological-order>` that names none
    /// orders every vertex.
    fn roots(
        &self,
        ctx: &TypeCtx<'_>,
        action: &Action,
        element: &str,
        statement: &GraphStatement,
        graph: &JudgedGraph,
    ) -> Result<(), Located<ForgeError>> {
        let written = statement.roots.trim();
        if written.is_empty() {
            return Ok(());
        }
        let mismatch = |found: String| {
            self.at_statement(
                action,
                "roots",
                ValidationError::GraphRootsTypeMismatch {
                    statement: element.to_string(),
                    graph: graph.decl.id.clone(),
                    roots: written.to_string(),
                    expected: graph.vertex.ty.to_string(),
                    found,
                },
            )
        };
        // A set of vertices is named whole, as a table is: a map, a set or a
        // list is no value an expression reads, and of the three only a set of
        // vertices is roots.
        let named = self.scope.variables.iter().find(|v| v.id == written);
        let container = named
            .and_then(crate::forge::value_path::variable_place)
            .filter(|held| held.ty.is_container());
        if let (Some(variable), Some(held)) = (named, container) {
            let vertices =
                held.is_set() && held.map_key().is_some_and(|key| key.ty == graph.vertex.ty);
            return if vertices {
                Ok(())
            } else {
                Err(mismatch(format!(
                    "a variable of `{}`",
                    variable
                        .value_type
                        .as_ref()
                        .map(crate::forge::model::AlgorithmValueType::as_attr)
                        .unwrap_or_default()
                )))
            };
        }
        let spelling = action.spellings.get("roots");
        match self.vertex_value(ctx, written, spelling, &graph.vertex)? {
            Ok(()) => Ok(()),
            Err(Unfit::Type(found)) => Err(mismatch(found)),
            Err(Unfit::MayFail(why)) => Err(self.at_statement(
                action,
                "roots",
                ValidationError::GraphExpressionMayFail {
                    at: format!("<{element} graph=\"{}\"> roots", graph.decl.id),
                    expr: written.to_string(),
                    why,
                },
            )),
        }
    }

    /// The variable of the document a result names by `name`, or why it
    /// names none (docs/adr/0165, D3): a result is written whole to a variable
    /// that holds its bound, never to a place inside one or to a name a loop
    /// binds.
    fn result_variable(&self, name: &str) -> Result<&Variable, String> {
        if let Some(variable) = self.scope.variables.iter().find(|v| v.id == name) {
            return Ok(variable);
        }
        Err(if name.contains(['[', '.']) {
            format!("`{name}` is a place inside a variable")
        } else if self.loop_names.borrow().iter().any(|bound| bound == name) {
            format!("`{name}` is bound by a <foreach>, whose body reads it and does not write it")
        } else {
            format!("`{name}` names no variable of the document")
        })
    }

    /// Whether a variable of `held` is what the result `role` of a statement
    /// over `graph` is written to (docs/adr/0165, D3): a set of vertices, a
    /// map from a vertex to its label, its neighbour or its arc's key, a list
    /// of vertices, a count, or a value of the standard outcome enum.
    fn is_result(&self, role: ResultRole, held: &ValueType, graph: &JudgedGraph) -> bool {
        let vertex = &graph.vertex.ty;
        let keyed_to = |written: &ValueType| {
            matches!(
                held,
                ValueType::Map { key, value, .. } if **key == *vertex && **value == *written
            )
        };
        match role {
            ResultRole::Reached => matches!(held, ValueType::Set { key, .. } if **key == *vertex),
            ResultRole::Hops | ResultRole::Rank => keyed_to(&ValueType::Scalar(SceType::Uint32)),
            ResultRole::Distance => keyed_to(&ValueType::Scalar(SceType::Uint64)),
            ResultRole::Parent | ResultRole::First => keyed_to(vertex),
            ResultRole::Via => keyed_to(&graph.edge_key.ty),
            ResultRole::Cycle => matches!(held, ValueType::List { elem, .. } if **elem == *vertex),
            ResultRole::Removed => *held == ValueType::Scalar(SceType::Uint32),
            ResultRole::Outcome => match held {
                ValueType::Scalar(SceType::Enum(reference)) => self
                    .enum_documents
                    .get(&reference.alias)
                    .is_some_and(|document| document.key == ORDER_OUTCOME_DOCUMENT),
                ValueType::Scalar(_)
                | ValueType::Text { .. }
                | ValueType::Regexp { .. }
                | ValueType::Bytes { .. }
                | ValueType::Optional { .. }
                | ValueType::Record { .. }
                | ValueType::Union { .. }
                | ValueType::List { .. }
                | ValueType::Map { .. }
                | ValueType::Set { .. }
                | ValueType::Decimal(_)
                | ValueType::Param { .. }
                | ValueType::Inductive { .. } => false,
            },
        }
    }

    /// A `distance` the statement `action` over `graph` writes stays in a
    /// `uint64` (docs/adr/0165, D6): a least walk visits no vertex twice, so
    /// it has at most one arc fewer than the bound of the vertices, each of at
    /// most the largest weight the build proves. A sum that may pass a
    /// `uint64` is refused (`graph/label-may-overflow`): the width past it is
    /// a type no backend holds yet. The search itself sums a label in 128
    /// bits, which no weight of 64 over a bound of 32 passes, so a statement
    /// that names the tree and no distance is not asked this.
    fn distance_fits(
        &self,
        action: &Action,
        graph: &JudgedGraph,
    ) -> Result<(), Located<ForgeError>> {
        let Some(largest) = graph.largest_weight else {
            return Ok(());
        };
        let arcs = u128::from(graph.nodes_bound.max.saturating_sub(1));
        if arcs.saturating_mul(largest) <= u128::from(u64::MAX) {
            return Ok(());
        }
        Err(self.at_statement(
            action,
            "distance",
            ValidationError::GraphLabelMayOverflow {
                graph: graph.decl.id.clone(),
                what: "a distance".to_string(),
                why: format!(
                    "a path of at most {arcs} arcs, each of a weight of at most {largest}, may \
                     weigh more than a uint64 holds, and no backend holds a wider distance yet: \
                     lower the bound of '{}' or the type of the weight",
                    graph.decl.nodes.trim()
                ),
            },
        ))
    }
}

/// The type the result `role` of a statement over `graph` is written to, as a
/// refusal names it.
fn result_type(role: ResultRole, graph: &JudgedGraph) -> String {
    let vertex = &graph.vertex.ty;
    match role {
        ResultRole::Reached => format!("a `set<{vertex}>`"),
        ResultRole::Hops | ResultRole::Rank => format!("a `map<{vertex}, uint32>`"),
        ResultRole::Distance => format!("a `map<{vertex}, uint64>`"),
        ResultRole::Parent | ResultRole::First => format!("a `map<{vertex}, {vertex}>`"),
        ResultRole::Via => format!("a `map<{vertex}, {}>`", graph.edge_key.ty),
        ResultRole::Cycle => format!("a `list<{vertex}>`"),
        ResultRole::Removed => "a `uint32`".to_string(),
        ResultRole::Outcome => {
            format!("a value of the standard enum {ORDER_OUTCOME_DOCUMENT} (acyclic, cyclic)")
        }
    }
}

/// Which of what its statement reads the variable `name` is, if it is one
/// (docs/adr/0165, D3): a table of the graph, a variable the roots or an
/// expression of the graph read, or the variable of `earlier`, a result the
/// statement names before it.
fn read_by_its_statement(
    name: &str,
    statement: &GraphStatement,
    graph: &JudgedGraph,
    earlier: Option<&str>,
) -> Option<String> {
    let decl = &graph.decl;
    for (attr, table) in [("nodes", &decl.nodes), ("edges", &decl.edges)] {
        if table.trim() == name {
            return Some(format!("the {attr} of the graph '{}'", decl.id));
        }
    }
    if reads(&statement.roots, name) {
        return Some(format!(
            "read by the roots of the statement, `{}`",
            statement.roots.trim()
        ));
    }
    for (attr, expr) in [
        ("tail", &decl.tail),
        ("head", &decl.head),
        ("weight", &decl.weight),
    ] {
        if reads(expr, name) {
            return Some(format!(
                "read by the {attr} of the graph '{}', `{}`",
                decl.id,
                expr.trim()
            ));
        }
    }
    earlier.map(|other| format!("the statement's `{other}` too"))
}
