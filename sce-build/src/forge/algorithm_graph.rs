// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The judge of an algorithm's graphs and of the statements over them
//! (docs/adr/0165, D1, D3 and D6, amendment of 2026-12-22).
//!
//! An algorithm declares a graph over its own map or set parameters and
//! locals, `<sce:graph>` at the top of its body, and searches it with the
//! statements a statechart searches its graphs with; each is judged by the
//! rules a statechart's are ([`crate::forge::graph`]), in the scope of the
//! algorithm's names. Two passes:
//!
//! - **Where each stands** ([`judge_structure`]), once the body is read, as
//!   the map statements are: a graph at the top of the body, of an id no
//!   other graph has; a statement after the graph it names; each result a
//!   local of the body, never a parameter, whose slot its caller lends and
//!   whose bound only the call knows (D3), nor a loop's item; an `outcome` a
//!   local of the standard outcome enum; a prune over tables the algorithm
//!   may write.
//! - **What each holds** ([`check_algorithm`]), with the other judges of the
//!   body, before any lane renders it: the tables of a graph maps or sets
//!   that state their bounds, whose key is a value an expression computes;
//!   its `tail`, `head` and `weight` read over an entry of its `edges` and
//!   total; each statement's roots a vertex or a set of vertices; each result
//!   of the type its statement writes, of a bound that holds every vertex,
//!   read by nothing its statement reads; a distance that stays within its
//!   type.
//!
//! What it proves is what lets the lowering hold no error path
//! (docs/adr/0133, D1), as a statechart's statement holds none.

use crate::forge::algorithm_types::AlgorithmTypes;
use crate::forge::import_context::ImportContext;
use std::collections::{HashMap, HashSet};

use crate::attribute_spelling::{AttributeSpelling, AttributeSpellings};
use crate::forge::error::{ForgeError, Located, Placement, SourceLocation, ValidationError};
use crate::forge::expr::Expected;
use crate::forge::expression_site::ExpressionSite;

use crate::forge::graph::{
    computed, declared, distance_overflow, held_bound, holds_every_vertex, integer_range,
    is_result, outcome_type, read_by_its_statement, result_type, results_of, GraphLimits,
    ResultRole, Search, ENTRY_KEY, ENTRY_ROW, ORDER_OUTCOME_DOCUMENT, WEIGHT,
};
use crate::forge::model::{
    collect_algorithm_bindings, AlgorithmBinding, AlgorithmModel, AlgorithmSignature,
    AlgorithmStmt, AlgorithmValueType, GraphSearchStmt, SceType,
};
use crate::forge::narrowing::Statement;
use crate::forge::type_ctx::LoopVariables;
use crate::forge::types::{InferredType, TypeCtx};
use crate::forge::value_path::Place;
use crate::forge::value_type::{Bound, ValueType};
use crate::forge::view::scope::{judged_in, store_failure};
use crate::model::GraphDecl;

/// The limits the working storage of each graph `m`'s body declares is made
/// for (docs/adr/0165, D6, and its amendment of 2026-12-22), by the graph's
/// id: the bounds its two tables state, a parameter's the bound it states of
/// its argument (docs/adr/0169, D2.4), each at the build's limits. A graph
/// whose tables state none is refused where the body is judged, and has none
/// here.
pub fn graph_limits(m: &AlgorithmModel) -> HashMap<String, GraphLimits> {
    let names = Names::of(&m.body, &m.signature);
    let bound = |table: &str| {
        names
            .declared(table.trim())
            .and_then(AlgorithmValueType::stated_outer_bound)
            .map(|bound| bound.max)
    };
    m.body
        .iter()
        .filter_map(|stmt| match stmt {
            AlgorithmStmt::Graph(decl) => Some((
                decl.id.clone(),
                GraphLimits::of(bound(&decl.nodes)?, bound(&decl.edges)?, decl.symmetric),
            )),
            _ => None,
        })
        .collect()
}

/// The place the table `name` of an algorithm is in `ctx`: a map or a set
/// parameter or local, as every expression of the body reads it.
pub fn table_place(ctx: &TypeCtx<'_>, name: &str) -> Option<Place> {
    crate::forge::expr::written_place(name.trim())
        .and_then(|path| ctx.value_of(&path))
        .filter(|place| place.map_key().is_some())
}

/// The names an entry of the table `edges` is read by in a graph's `tail`,
/// `head` and `weight` (docs/adr/0165, D1): its key, `key`, and a map's
/// value, `row`, bound as a walk of the table binds its key and its item. The
/// one scope the judge and the lowering read them in.
pub fn entry_variables(edges: &Place) -> Option<LoopVariables> {
    let key = LoopVariables::of_place(ENTRY_KEY, None, Some(edges.map_key()?), None);
    Some(match edges.map_value() {
        Some(row) => LoopVariables::of_place(ENTRY_ROW, None, Some(row), None).with_key(key),
        None => key,
    })
}

/// An expression a graph statement of an algorithm holds, with where it is
/// written.
pub(crate) type Written<'a> = (&'a str, Option<&'a AttributeSpelling>);

/// The expressions the graph `decl` reads an entry of its `edges` by: its
/// `tail`, its `head` and, where it declares one, its `weight`.
pub(crate) fn decl_expressions(decl: &GraphDecl) -> Vec<Written<'_>> {
    [
        ("tail", &decl.tail),
        ("head", &decl.head),
        ("weight", &decl.weight),
    ]
    .into_iter()
    .filter(|(_, written)| !written.trim().is_empty())
    .map(|(attr, written)| (written.as_str(), decl.spellings.get(attr)))
    .collect()
}

/// Every expression `stmt` holds where it is a graph or a statement over one
/// (docs/adr/0165, amendment of 2026-12-22): a graph's [`decl_expressions`],
/// and the roots a statement names. Empty for any other statement. What reads
/// an algorithm's expressions statement by statement reads these too.
pub(crate) fn expressions(stmt: &AlgorithmStmt) -> Vec<Written<'_>> {
    match stmt {
        AlgorithmStmt::Graph(decl) => decl_expressions(decl),
        AlgorithmStmt::GraphSearch(search) if !search.statement.roots.trim().is_empty() => {
            vec![(
                search.statement.roots.as_str(),
                search.spellings.get("roots"),
            )]
        }
        _ => Vec::new(),
    }
}

/// `error`, placed on the attribute `attr` of an element whose attributes are
/// `spellings`, or on the element, at `at`, where it does not write the
/// attribute.
fn placed(
    spellings: &AttributeSpellings,
    at: Option<&SourceLocation>,
    attr: &str,
    error: ValidationError,
) -> ForgeError {
    let error: ForgeError = error.into();
    let (line, col) = match spellings.get(attr) {
        Some(spelling) => (Some(spelling.row()), Some(spelling.col())),
        None => (at.and_then(|at| at.line), at.and_then(|at| at.col)),
    };
    match line {
        None => error,
        line => error.placed(Placement {
            line,
            col,
            as_written: None,
            related: Vec::new(),
        }),
    }
}

/// A refusal of the graph `decl`, placed on its attribute `attr`.
fn at_graph(decl: &GraphDecl, attr: &str, error: ValidationError) -> ForgeError {
    placed(&decl.spellings, decl.source_location.as_ref(), attr, error)
}

/// A refusal of the statement `statement`, placed on its attribute `attr`.
fn at_statement(statement: &GraphSearchStmt, attr: &str, error: ValidationError) -> ForgeError {
    placed(
        &statement.spellings,
        statement.source_location.as_ref(),
        attr,
        error,
    )
}

/// The element a refusal of `statement` names it by, `sce:reach`.
fn element_of(statement: &GraphSearchStmt) -> String {
    format!("sce:{}", statement.search.element())
}

/// Each `<sce:prune>` of `body`, at any depth, given the tables of the graph
/// it names ([`crate::model::GraphStatement::pruned`]), read from the graphs
/// the body declares: the one reading of which tables a prune writes, as a
/// statechart's prune is given them ([`crate::forge::graph`]). A prune of no
/// graph the body declares is given none, and is refused where it is judged.
pub(crate) fn name_pruned_tables(body: &mut [AlgorithmStmt]) {
    fn walk(stmts: &mut [AlgorithmStmt], graphs: &[GraphDecl]) {
        for stmt in stmts {
            match stmt {
                AlgorithmStmt::GraphSearch(search) if search.search == Search::Prune => {
                    search.statement.pruned = graphs
                        .iter()
                        .find(|graph| graph.id == search.statement.graph.trim())
                        .map(|graph| graph.tables().into_iter().map(str::to_string).collect())
                        .unwrap_or_default();
                }
                AlgorithmStmt::If {
                    then_body,
                    else_body,
                    ..
                } => {
                    walk(then_body, graphs);
                    if let Some(else_body) = else_body {
                        walk(else_body, graphs);
                    }
                }
                AlgorithmStmt::While { body, .. } | AlgorithmStmt::Foreach { body, .. } => {
                    walk(body, graphs);
                }
                _ => {}
            }
        }
    }
    let graphs: Vec<GraphDecl> = body
        .iter()
        .filter_map(|stmt| match stmt {
            AlgorithmStmt::Graph(decl) => Some(decl.clone()),
            _ => None,
        })
        .collect();
    if !graphs.is_empty() {
        walk(body, &graphs);
    }
}

/// The names of an algorithm a statement over a graph may write or read:
/// its parameters, its locals with their types, and the names its loops bind.
struct Names<'a> {
    sig: &'a AlgorithmSignature,
    /// Each parameter's type as its `type` attribute writes it, the bound it
    /// states of its argument as its outermost (docs/adr/0169, D2.4).
    params: HashMap<&'a str, AlgorithmValueType>,
    locals: HashMap<&'a str, &'a AlgorithmValueType>,
    bound_by_loops: HashSet<&'a str>,
}

impl<'a> Names<'a> {
    fn of(body: &'a [AlgorithmStmt], sig: &'a AlgorithmSignature) -> Self {
        let mut bindings = Vec::new();
        collect_algorithm_bindings(body, &mut bindings);
        let mut locals = HashMap::new();
        let mut bound_by_loops = HashSet::new();
        for binding in bindings {
            match binding {
                AlgorithmBinding::Local { name, sce_type } => {
                    locals.insert(name, sce_type);
                }
                AlgorithmBinding::ForeachItem { name, .. }
                | AlgorithmBinding::ForeachKey { name, .. } => {
                    bound_by_loops.insert(name);
                }
                AlgorithmBinding::RecordLocal { .. } | AlgorithmBinding::UnionLocal { .. } => {}
            }
        }
        Self {
            sig,
            params: sig
                .params
                .iter()
                .map(|param| (param.name.as_str(), param.written_type()))
                .collect(),
            locals,
            bound_by_loops,
        }
    }

    /// The declared type of the parameter or the local `name`: a parameter's
    /// with the bound it states of its argument, which a call passes only an
    /// argument within (docs/adr/0169, D2.4).
    fn declared(&self, name: &str) -> Option<&AlgorithmValueType> {
        self.params
            .get(name)
            .or_else(|| self.locals.get(name).copied())
    }

    /// Whether `name` is a parameter of the algorithm.
    fn is_param(&self, name: &str) -> bool {
        self.sig.params.iter().any(|param| param.name == name)
    }
}

/// Where the graphs of an algorithm's body and the statements over them stand
/// (docs/adr/0165, amendment of 2026-12-22), judged once the body is read so
/// that every lane and `check` refuse the same documents: a graph at the top
/// of the body, of an id no other graph of it has; a statement after the
/// graph it names, at any depth; each result a local of the body, the
/// `outcome` one of the standard enum `enum_imports` names by the document it
/// imports (each import's alias and its `src`); and a prune over tables the
/// algorithm may write, its locals and its `inout` parameters.
pub(crate) fn judge_structure(
    body: &[AlgorithmStmt],
    sig: &AlgorithmSignature,
    enum_imports: &[(String, String)],
    doc_name: &str,
) -> Result<(), Located<ForgeError>> {
    let names = Names::of(body, sig);
    let judge = Structure {
        names: &names,
        enum_imports,
    };
    let mut graphs: Vec<&GraphDecl> = Vec::new();
    for stmt in body {
        if let AlgorithmStmt::Graph(decl) = stmt {
            if graphs.iter().any(|held| held.id == decl.id) {
                return Err(Located::in_file(
                    at_graph(
                        decl,
                        "id",
                        ValidationError::GraphDuplicateGraph {
                            graph: decl.id.clone(),
                        },
                    ),
                    doc_name,
                ));
            }
            graphs.push(decl);
            continue;
        }
        judge
            .statement(stmt, &graphs)
            .map_err(|refusal| Located::in_file(refusal, doc_name))?;
    }
    Ok(())
}

/// The walk of [`judge_structure`].
struct Structure<'s> {
    names: &'s Names<'s>,
    enum_imports: &'s [(String, String)],
}

impl Structure<'_> {
    /// `stmt` and the statements it holds, `graphs` the graphs the body
    /// declares before it.
    fn statement(&self, stmt: &AlgorithmStmt, graphs: &[&GraphDecl]) -> Result<(), ForgeError> {
        match stmt {
            // A graph names a relation every statement after it reads, so it
            // stands where the whole body sees it.
            AlgorithmStmt::Graph(decl) => Err(at_graph(
                decl,
                "id",
                ValidationError::AttributeRuleViolated {
                    element: format!("<sce:graph id=\"{}\">", decl.id),
                    attr: "id".to_string(),
                    value: decl.id.clone(),
                    rule: "declared at the top of the algorithm's <sce:body>, not inside a \
                           statement: a graph names the relation every statement after it \
                           reads (docs/adr/0165, amendment of 2026-12-22)"
                        .to_string(),
                },
            )),
            AlgorithmStmt::GraphSearch(search) => self.search(search, graphs),
            other => other
                .blocks()
                .into_iter()
                .flatten()
                .try_for_each(|inner| self.statement(inner, graphs)),
        }
    }

    fn search(&self, search: &GraphSearchStmt, graphs: &[&GraphDecl]) -> Result<(), ForgeError> {
        let element = element_of(search);
        let named = search.statement.graph.trim();
        let Some(graph) = graphs.iter().find(|held| held.id == named) else {
            return Err(at_statement(
                search,
                "graph",
                ValidationError::GraphUnknownGraph {
                    statement: element,
                    graph: named.to_string(),
                    declared: declared(graphs.iter().map(|held| held.id.as_str())),
                },
            ));
        };
        for result in &search.statement.results {
            let Some(role) = ResultRole::of_attr(&result.name) else {
                continue;
            };
            let name = result.variable.trim();
            if let Some(why) = self.not_a_local(name) {
                return Err(at_statement(
                    search,
                    role.attr(),
                    ValidationError::GraphResultTarget {
                        statement: element,
                        result: role.attr().to_string(),
                        variable: name.to_string(),
                        why,
                    },
                ));
            }
            if role == ResultRole::Outcome && !self.is_outcome(name) {
                return Err(at_statement(
                    search,
                    role.attr(),
                    ValidationError::GraphResultTypeMismatch {
                        statement: element,
                        result: role.attr().to_string(),
                        variable: name.to_string(),
                        expected: outcome_type(),
                        found: self
                            .names
                            .declared(name)
                            .map(AlgorithmValueType::as_attr)
                            .unwrap_or_default(),
                    },
                ));
            }
        }
        // A prune removes entries from both tables of its graph (D2,
        // "Removal"), which a parameter lets it do only where it is declared
        // `inout`, as a put and a remove (docs/adr/0108, D6).
        if search.search == Search::Prune {
            for table in graph.tables() {
                let table = table.trim();
                let written = self
                    .names
                    .sig
                    .params
                    .iter()
                    .find(|param| param.name == table)
                    .is_none_or(|param| param.written_in_place());
                if !written {
                    return Err(at_statement(
                        search,
                        "graph",
                        ValidationError::AlgorithmLvalueUnsupported {
                            target: table.to_string(),
                            restriction: format!(
                                "a prune removes entries from both tables of the graph '{}', and \
                                 a map or a set parameter is written only where it is declared \
                                 inout=\"true\" (docs/adr/0108, D6; docs/adr/0165, D2)",
                                graph.id
                            ),
                        },
                    ));
                }
            }
        }
        Ok(())
    }

    /// Why `name` is no local a result is written to whole, where it is not
    /// one (docs/adr/0165, D3 and its amendment of 2026-12-22).
    fn not_a_local(&self, name: &str) -> Option<String> {
        if name.contains(['[', '.']) {
            return Some(format!("`{name}` is a place inside a value"));
        }
        if self.names.is_param(name) {
            return Some(format!(
                "`{name}` is a parameter, whose slot its caller lends and whose bound only the \
                 call knows: a result is written whole to a local of the body, whose bound the \
                 build holds it to"
            ));
        }
        if self.names.bound_by_loops.contains(name) {
            return Some(format!(
                "`{name}` is bound by a <sce:foreach>, whose body reads it and does not write it"
            ));
        }
        if !self.names.locals.contains_key(name) {
            return Some(format!("`{name}` names no local of the algorithm"));
        }
        None
    }

    /// Whether the local `name` holds a value of the standard outcome enum,
    /// by the document the algorithm imports its enum from.
    fn is_outcome(&self, name: &str) -> bool {
        let Some(SceType::Enum(reference)) = self.names.locals.get(name).and_then(|ty| ty.scalar())
        else {
            return false;
        };
        self.enum_imports
            .iter()
            .any(|(alias, src)| *alias == reference.alias && src.trim() == ORDER_OUTCOME_DOCUMENT)
    }
}

/// What the judge proved of a graph of an algorithm, for the statements that
/// name it.
struct JudgedGraph<'m> {
    decl: &'m GraphDecl,
    /// A vertex: a key of `nodes`.
    vertex: ValueType,
    /// The bound of `nodes`.
    nodes_bound: Bound,
    /// The key of an entry of `edges`.
    edge_key: ValueType,
    /// The largest weight the build proves of an arc; `None` for a graph that
    /// declares no weight.
    largest_weight: Option<u128>,
}

/// Why an expression is no vertex of a graph.
enum Unfit {
    /// It is of another type: what it is.
    Type(String),
    /// It is of the type and may fail: why.
    MayFail(String),
}

/// What each graph of `m` and each statement over one holds (docs/adr/0165,
/// D1, D3 and D6, amendment of 2026-12-22), judged in the scope of the
/// algorithm's names, `imports` its own: the judge of a body the other judges
/// of an algorithm run beside ([`crate::forge::algorithm_judgement::judge_algorithm_body`]). `Ok` for a
/// body that declares no graph, where [`judge_structure`] has refused every
/// statement over one.
pub(crate) fn check_algorithm(
    m: &AlgorithmModel,
    imports: &[ImportContext],
) -> Result<(), ForgeError> {
    let decls: Vec<&GraphDecl> = m
        .body
        .iter()
        .filter_map(|stmt| match stmt {
            AlgorithmStmt::Graph(decl) => Some(decl),
            _ => None,
        })
        .collect();
    if decls.is_empty() {
        return Ok(());
    }
    let types = AlgorithmTypes::collect(m, imports)?;
    let ctx = types.type_ctx(m, imports);
    let names = Names::of(&m.body, &m.signature);
    let judge = Content {
        ctx: &ctx,
        names: &names,
    };
    let mut graphs = Vec::new();
    for decl in decls {
        graphs.push(judge.graph(decl)?);
    }
    judge.block(&m.body, &graphs)
}

/// The walk of [`check_algorithm`].
struct Content<'c, 'a> {
    ctx: &'c TypeCtx<'a>,
    names: &'c Names<'c>,
}

impl Content<'_, '_> {
    fn block(&self, stmts: &[AlgorithmStmt], graphs: &[JudgedGraph<'_>]) -> Result<(), ForgeError> {
        for stmt in stmts {
            if let AlgorithmStmt::GraphSearch(search) = stmt {
                self.statement(search, graphs)?;
            }
            for block in stmt.blocks() {
                self.block(block, graphs)?;
            }
        }
        Ok(())
    }

    /// The map or set parameter or local the attribute `attr` of `decl` names,
    /// as the place it is: one whose type states its bound, which the working
    /// storage of a search is made for where it runs (D6). A name of anything
    /// else is refused (`graph/table-not-map`), and a table that states no
    /// bound by the rule it breaks.
    fn table(&self, decl: &GraphDecl, attr: &str, name: &str) -> Result<ValueType, ForgeError> {
        let name = name.trim();
        let declared = self.names.declared(name);
        let not_a_table = |found: String| {
            at_graph(
                decl,
                attr,
                ValidationError::GraphTableNotMap {
                    graph: decl.id.clone(),
                    attr: attr.to_string(),
                    name: name.to_string(),
                    found,
                },
            )
        };
        let Some(ty) = declared else {
            return Err(not_a_table(format!(
                "'{name}' names no parameter or local of the algorithm"
            )));
        };
        if ty.map_key().is_none() {
            return Err(not_a_table(format!("'{name}' is of `{}`", ty.as_attr())));
        }
        // A bound of a generic's parameters or of an open value has its number
        // only in an instance or on an open; the storage is made for a number.
        let place = ty
            .stated_outer_bound()
            .filter(|bound| bound.expr.is_none() && bound.open.is_none())
            .and_then(|_| ty.clone().bounded().ok());
        place.ok_or_else(|| {
            at_graph(
                decl,
                attr,
                ValidationError::AttributeRuleViolated {
                    element: format!("<sce:graph id=\"{}\">", decl.id),
                    attr: attr.to_string(),
                    value: name.to_string(),
                    rule: format!(
                        "a map or a set whose type states its bound as a number or a limit, and \
                         `{}` states none: the working storage of a search over the graph is \
                         held where the search runs, made for the bound of each table \
                         (docs/adr/0165, D6)",
                        ty.as_attr()
                    ),
                },
            )
        })
    }

    /// The graph `decl`, judged: its tables maps or sets of the algorithm that
    /// state their bounds, whose vertices are values an expression computes;
    /// its `tail` and `head` vertices and its `weight` an unsigned integer,
    /// each read over an entry of its `edges` and total.
    fn graph<'m>(&self, decl: &'m GraphDecl) -> Result<JudgedGraph<'m>, ForgeError> {
        let nodes = self.table(decl, "nodes", &decl.nodes)?;
        let edges = self.table(decl, "edges", &decl.edges)?;
        let (Some(vertex), Some(nodes_bound)) = (nodes.map_key(), held_bound(&nodes)) else {
            return Err(at_graph(
                decl,
                "nodes",
                ValidationError::GraphTableNotMap {
                    graph: decl.id.clone(),
                    attr: "nodes".to_string(),
                    name: decl.nodes.trim().to_string(),
                    found: format!("'{}' is of `{nodes}`", decl.nodes.trim()),
                },
            ));
        };
        // A vertex an algorithm's entry gives is a value an expression
        // computes, which the one judge of an expression types; a value of an
        // enum or a record is read by judges of the body that bind no entry of
        // a graph.
        if !computed(vertex) {
            return Err(at_graph(
                decl,
                "nodes",
                ValidationError::AttributeRuleViolated {
                    element: format!("<sce:graph id=\"{}\">", decl.id),
                    attr: "nodes".to_string(),
                    value: decl.nodes.trim().to_string(),
                    rule: format!(
                        "a map or a set keyed by a number, a bool or a text, and its key is \
                         `{vertex}`: a vertex of an algorithm's graph is a value an expression \
                         computes (docs/adr/0165, amendment of 2026-12-22)"
                    ),
                },
            ));
        }
        let Some(edge_key) = edges.map_key() else {
            return Err(at_graph(
                decl,
                "edges",
                ValidationError::GraphTableNotMap {
                    graph: decl.id.clone(),
                    attr: "edges".to_string(),
                    name: decl.edges.trim().to_string(),
                    found: format!("'{}' is of `{edges}`", decl.edges.trim()),
                },
            ));
        };
        let row = edges.map_value();
        // The names an entry is read by hide nothing the algorithm declares: an
        // expression of the graph may read its other names too.
        for (name, bound) in [(ENTRY_KEY, true), (ENTRY_ROW, row.is_some())] {
            if bound && self.ctx.declares(name) {
                return Err(at_graph(
                    decl,
                    "edges",
                    ValidationError::AttributeRuleViolated {
                        element: format!("<sce:graph id=\"{}\">", decl.id),
                        attr: "edges".to_string(),
                        value: decl.edges.trim().to_string(),
                        rule: format!(
                            "a table whose entry the graph reads as `{ENTRY_KEY}` and, for a \
                             map, `{ENTRY_ROW}` (docs/adr/0165, D1), and `{name}` already names \
                             something of the algorithm, which the entry would hide: give that \
                             another name"
                        ),
                    },
                ));
            }
        }
        let variables = table_place(self.ctx, &decl.edges)
            .as_ref()
            .and_then(entry_variables)
            .ok_or_else(|| {
                at_graph(
                    decl,
                    "edges",
                    ValidationError::GraphTableNotMap {
                        graph: decl.id.clone(),
                        attr: "edges".to_string(),
                        name: decl.edges.trim().to_string(),
                        found: format!("'{}' is of `{edges}`", decl.edges.trim()),
                    },
                )
            })?;
        let entry = variables.bind(self.ctx);
        self.endpoint(&entry, decl, "tail", &decl.tail, vertex)?;
        self.endpoint(&entry, decl, "head", &decl.head, vertex)?;
        let largest_weight = self.weight(&entry, decl)?;
        Ok(JudgedGraph {
            decl,
            vertex: vertex.clone(),
            nodes_bound: nodes_bound.clone(),
            edge_key: edge_key.clone(),
            largest_weight,
        })
    }

    /// The `tail` or the `head` of `decl`, `written` in its attribute `attr`
    /// and read in `entry`: a vertex ([`vertex_value`]), refused as of
    /// another type (`graph/endpoint-type-mismatch`) or as one that may fail
    /// (`graph/expression-may-fail`).
    fn endpoint(
        &self,
        entry: &TypeCtx<'_>,
        decl: &GraphDecl,
        attr: &str,
        written: &str,
        vertex: &ValueType,
    ) -> Result<(), ForgeError> {
        match vertex_value(entry, written, decl.spellings.get(attr), vertex)? {
            Ok(()) => Ok(()),
            Err(Unfit::Type(found)) => Err(at_graph(
                decl,
                attr,
                ValidationError::GraphEndpointTypeMismatch {
                    graph: decl.id.clone(),
                    attr: attr.to_string(),
                    expr: written.trim().to_string(),
                    expected: vertex.to_string(),
                    found,
                },
            )),
            Err(Unfit::MayFail(why)) => Err(at_graph(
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

    /// The `weight` of `decl`, read in `entry`: an expression of an unsigned
    /// integer type that cannot fail (docs/adr/0165, D1 and D2), and the
    /// largest value the build proves of it (D6). `None` for a graph that
    /// declares none.
    fn weight(&self, entry: &TypeCtx<'_>, decl: &GraphDecl) -> Result<Option<u128>, ForgeError> {
        let written = decl.weight.trim();
        if written.is_empty() {
            return Ok(None);
        }
        let site = ExpressionSite::new(written, decl.spellings.get("weight"));
        let tree =
            crate::forge::expr::judged(written, entry, Expected::Hint(InferredType::Unknown))
                .map_err(|refusal| site.place(refusal))?;
        let not_unsigned = |found: String| {
            at_graph(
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
            tree.ty,
            InferredType::Int { signed: false, .. } | InferredType::UntypedInt
        );
        if !unsigned {
            return Err(not_unsigned(format!("a value of `{}`", tree.ty.describe())));
        }
        let judged = judged_in(written, entry, Expected::Slot(WEIGHT))
            .map_err(|refusal| site.place(refusal))?;
        if let Some(why) = &judged.may_fail {
            return Err(at_graph(
                decl,
                "weight",
                ValidationError::GraphExpressionMayFail {
                    at: format!("<sce:graph id=\"{}\"> weight", decl.id),
                    expr: written.to_string(),
                    why: why.clone(),
                },
            ));
        }
        match integer_range(&judged, tree.ty, entry) {
            Some((least, most)) if least >= 0 => Ok(Some(most.unsigned_abs())),
            Some((least, _)) => Err(not_unsigned(format!(
                "a number that may be {least}, below zero"
            ))),
            None => Err(not_unsigned(format!("a value of `{}`", tree.ty.describe()))),
        }
    }

    /// The statement `search` over a graph of `graphs`, judged
    /// (docs/adr/0165, D3 and D6): a shortest-paths search reads a weight; a
    /// search names a result; its roots are a vertex or a set of vertices, and
    /// total; each result is of the type the statement writes, of a bound that
    /// holds every vertex, and read by nothing the statement reads; and a
    /// distance it writes stays in its type.
    fn statement(
        &self,
        search: &GraphSearchStmt,
        graphs: &[JudgedGraph<'_>],
    ) -> Result<(), ForgeError> {
        let statement = &search.statement;
        let Some(graph) = graphs
            .iter()
            .find(|held| held.decl.id == statement.graph.trim())
        else {
            // Refused where the body was read ([`judge_structure`]).
            return Ok(());
        };
        let element = element_of(search);
        if search.search == Search::ShortestPaths && graph.largest_weight.is_none() {
            return Err(at_statement(
                search,
                "graph",
                ValidationError::GraphUnweighted {
                    graph: graph.decl.id.clone(),
                },
            ));
        }
        // A prune's effect is on its graph's tables, so it alone names no
        // result and is still a statement.
        if search.search != Search::Prune && statement.results.is_empty() {
            return Err(at_statement(
                search,
                "graph",
                ValidationError::GraphNoResult {
                    statement: element,
                    graph: graph.decl.id.clone(),
                    results: results_of(search.search),
                },
            ));
        }
        self.roots(search, &element, graph)?;
        for (at, result) in statement.results.iter().enumerate() {
            let Some(role) = ResultRole::of_attr(&result.name) else {
                continue;
            };
            let name = result.variable.trim();
            let refused = |error: ValidationError| at_statement(search, role.attr(), error);
            let earlier = statement.results[..at]
                .iter()
                .find(|other| other.variable.trim() == name)
                .map(|other| other.name.as_str());
            if let Some(why) = read_by_its_statement(name, statement, graph.decl, earlier) {
                return Err(refused(ValidationError::GraphResultAliasesInput {
                    statement: element.clone(),
                    result: role.attr().to_string(),
                    variable: name.to_string(),
                    why,
                }));
            }
            let declared = self.names.declared(name);
            let held = declared.and_then(|ty| ty.clone().bounded().ok());
            // The outcome's enum was judged where the body was read.
            let written = held.as_ref().is_some_and(|held| {
                is_result(role, held, &graph.vertex, &graph.edge_key, &|_| true)
            });
            let Some(held) = held.filter(|_| written) else {
                return Err(refused(ValidationError::GraphResultTypeMismatch {
                    statement: element.clone(),
                    result: role.attr().to_string(),
                    variable: name.to_string(),
                    expected: result_type(role, &graph.vertex, &graph.edge_key),
                    found: declared
                        .map(AlgorithmValueType::as_attr)
                        .unwrap_or_default(),
                }));
            };
            if let Some(bound) = held_bound(&held) {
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
                if let Some(largest) = graph.largest_weight {
                    if let Some(why) =
                        distance_overflow(largest, &graph.nodes_bound, &graph.decl.nodes)
                    {
                        return Err(refused(ValidationError::GraphLabelMayOverflow {
                            graph: graph.decl.id.clone(),
                            what: "a distance".to_string(),
                            why,
                        }));
                    }
                }
            }
        }
        Ok(())
    }

    /// The roots of `search` over `graph` (docs/adr/0165, D2): the name of a
    /// set parameter or local of vertices, or a vertex ([`vertex_value`]). A
    /// `<sce:topological-order>` that names none orders every vertex.
    fn roots(
        &self,
        search: &GraphSearchStmt,
        element: &str,
        graph: &JudgedGraph<'_>,
    ) -> Result<(), ForgeError> {
        let written = search.statement.roots.trim();
        if written.is_empty() {
            return Ok(());
        }
        let mismatch = |found: String| {
            at_statement(
                search,
                "roots",
                ValidationError::GraphRootsTypeMismatch {
                    statement: element.to_string(),
                    graph: graph.decl.id.clone(),
                    roots: written.to_string(),
                    expected: graph.vertex.to_string(),
                    found,
                },
            )
        };
        // A set of vertices is named whole, as a table is: a map, a set or a
        // list is no value an expression reads, and of the three only a set of
        // vertices is roots.
        if let Some(ty) = self
            .names
            .declared(written)
            .filter(|ty| ty.map_key().is_some() || ty.list_elem().is_some())
        {
            let vertices = matches!(
                ty.clone().bounded(),
                Ok(ValueType::Set { key, .. }) if *key == graph.vertex
            );
            return if vertices {
                Ok(())
            } else {
                Err(mismatch(format!(
                    "a parameter or local of `{}`",
                    ty.as_attr()
                )))
            };
        }
        match vertex_value(
            self.ctx,
            written,
            search.spellings.get("roots"),
            &graph.vertex,
        )? {
            Ok(()) => Ok(()),
            Err(Unfit::Type(found)) => Err(mismatch(found)),
            Err(Unfit::MayFail(why)) => Err(at_statement(
                search,
                "roots",
                ValidationError::GraphExpressionMayFail {
                    at: format!("<{element} graph=\"{}\"> roots", graph.decl.id),
                    expr: written.to_string(),
                    why,
                },
            )),
        }
    }
}

/// `written` judged in `ctx` as a vertex of a graph whose vertices are values
/// of `vertex`, a number, a bool or a text: the value of an expression of its
/// type that cannot fail and that the type holds every value of
/// (docs/adr/0133, D1). The outer refusal is the expression's own, as any
/// expression's is.
fn vertex_value(
    ctx: &TypeCtx<'_>,
    written: &str,
    spelling: Option<&AttributeSpelling>,
    vertex: &ValueType,
) -> Result<Result<(), Unfit>, ForgeError> {
    let written = written.trim();
    let site = ExpressionSite::new(written, spelling);
    let tree = crate::forge::expr::judged(written, ctx, Expected::Hint(InferredType::Unknown))
        .map_err(|refusal| site.place(refusal))?;
    let slot = InferredType::of_value(vertex);
    let of_slot = match slot {
        InferredType::Int { .. } => {
            matches!(tree.ty, InferredType::Int { .. } | InferredType::UntypedInt)
        }
        other => tree.ty == other,
    };
    if !of_slot {
        return Ok(Err(Unfit::Type(format!(
            "a value of `{}`",
            tree.ty.describe()
        ))));
    }
    let judged =
        judged_in(written, ctx, Expected::Slot(slot)).map_err(|refusal| site.place(refusal))?;
    let may_fail = judged
        .may_fail
        .clone()
        .or_else(|| store_failure(&judged, vertex));
    Ok(may_fail.map_or(Ok(()), |why| Err(Unfit::MayFail(why))))
}
