// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! The graphs a statechart declares and the statements that read them
//! (docs/adr/0165), as the parser, the judge and every lowering name them.
//!
//! A graph is a `<sce:graph>` on the root, read by the parser into
//! [`GraphDecl`]; a statement over one is one of five elements, read into an
//! [`Action`] whose [`Action::graph_statement`] holds what it names. What
//! follows from the elements' names is here, said once:
//!
//! - **The five statements** ([`Search`]): each one's element, its action tag
//!   and the results it may name ([`ResultRole`]).
//! - **What a statement writes** ([`written_places`]): each result's variable,
//!   and for a `<sce:prune>` the two tables of its graph
//!   ([`name_pruned_tables`]), the one list every reader of a statement's
//!   writes takes.
//! - **The refusal of a lane that lowers none** ([`unlowered`]), by the
//!   element's name (docs/adr/0165, D7).
//! - **The names an entry is read by** ([`ENTRY_KEY`], [`ENTRY_ROW`]) and the
//!   standard enum of an order's outcome ([`ORDER_OUTCOME_DOCUMENT`]).
//! - **The limits a machine's working storage is made for** ([`GraphLimits`]),
//!   the widest of its graphs' (D6).

use crate::forge::error::{ForgeError, GenerateError, Located, ValidationError};
use crate::forge::expr::ExprKind;
use crate::forge::model::SceType;
use crate::forge::types::{InferredType, TypeCtx};
use crate::forge::value_type::{bound_order, Bound, BoundOrder, ValueType};
use crate::forge::view::scope::{value_range, Judged};
use crate::model::{Action, GraphDecl, GraphResult, GraphStatement, SCXMLModel};

/// The local name of the element that declares a graph, `<sce:graph>`.
pub const GRAPH_ELEMENT: &str = "graph";

/// The name an expression of a graph, its `tail`, `head` or `weight`, reads
/// the key of an entry of its `edges` by (docs/adr/0165, D1).
pub const ENTRY_KEY: &str = "key";

/// The name an expression of a graph reads the value of an entry of its
/// `edges` by, where `edges` is a map; a set's entry has none.
pub const ENTRY_ROW: &str = "row";

/// The standard enum a `<sce:topological-order>` writes its `outcome` as
/// (docs/adr/0165, D3): `acyclic` where the order took every vertex, `cyclic`
/// where a cycle kept some from it. Imported as any enum is, as a map's
/// outcomes are ([`crate::forge::static_datamodel::PUT_OUTCOME_DOCUMENT`]).
pub const ORDER_OUTCOME_DOCUMENT: &str = "sce:std/graph/order_outcome.scxml";

/// The type an arc's weight is summed in (docs/adr/0165, D2 and D6), the
/// widest an unsigned integer of the language is: what a `weight` is judged
/// and lowered as, a weight of a narrower type being a value of it.
pub(crate) const WEIGHT: InferredType = InferredType::Int {
    signed: false,
    bits: 64,
};

/// The variant of [`ORDER_OUTCOME_DOCUMENT`] an order that took every vertex
/// of its scope is written as, by its declared name.
pub const ORDER_ACYCLIC: &str = "acyclic";

/// The variant an order that a cycle kept some vertex from is written as.
pub const ORDER_CYCLIC: &str = "cyclic";

/// Whether `id` may name a graph (docs/adr/0165, D1): an ASCII letter or
/// `_`, then ASCII letters, digits or `_`, the pattern the grammar gives the
/// attribute (`schemas/sce-forge-ext.xsd`), so that a statement names its
/// graph by one word and a page writes it as one.
pub fn is_graph_id(id: &str) -> bool {
    let mut chars = id.chars();
    chars
        .next()
        .is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
}

/// The five statements over a graph (docs/adr/0165, D3).
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
pub enum Search {
    /// `<sce:reach>`: the vertices a walk from the roots reaches.
    Reach,
    /// `<sce:breadth-first>`: the fewest arcs to each, and the tree of them.
    BreadthFirst,
    /// `<sce:shortest-paths>`: the least weight to each, and the tree of it.
    ShortestPaths,
    /// `<sce:topological-order>`: a rank for each vertex, or the cycle that
    /// leaves some without one.
    TopologicalOrder,
    /// `<sce:prune>`: the removal of what the roots do not reach from the
    /// graph's two tables.
    Prune,
}

impl Search {
    /// Every statement, in the order docs/adr/0165, D3 lists them.
    pub const ALL: [Search; 5] = [
        Search::Reach,
        Search::BreadthFirst,
        Search::ShortestPaths,
        Search::TopologicalOrder,
        Search::Prune,
    ];

    /// The element's local name, as a document writes it after `sce:`.
    pub fn element(self) -> &'static str {
        match self {
            Search::Reach => "reach",
            Search::BreadthFirst => "breadth-first",
            Search::ShortestPaths => "shortest-paths",
            Search::TopologicalOrder => "topological-order",
            Search::Prune => "prune",
        }
    }

    /// The element as a refusal names it.
    pub fn written(self) -> &'static str {
        match self {
            Search::Reach => "<sce:reach>",
            Search::BreadthFirst => "<sce:breadth-first>",
            Search::ShortestPaths => "<sce:shortest-paths>",
            Search::TopologicalOrder => "<sce:topological-order>",
            Search::Prune => "<sce:prune>",
        }
    }

    /// The tag its [`Action`] carries ([`Action::TAGS`]).
    pub fn action_type(self) -> &'static str {
        match self {
            Search::Reach => "sce_reach",
            Search::BreadthFirst => "sce_breadth_first",
            Search::ShortestPaths => "sce_shortest_paths",
            Search::TopologicalOrder => "sce_topological_order",
            Search::Prune => "sce_prune",
        }
    }

    /// The statement an element of the local name `element` is.
    pub fn of_element(element: &str) -> Option<Search> {
        Search::ALL
            .into_iter()
            .find(|search| search.element() == element)
    }

    /// The statement an action of the tag `action_type` is.
    pub fn of_action_type(action_type: &str) -> Option<Search> {
        Search::ALL
            .into_iter()
            .find(|search| search.action_type() == action_type)
    }

    /// The statement `action` is, `None` for every other action.
    pub fn of(action: &Action) -> Option<Search> {
        Search::of_action_type(&action.action_type)
    }

    /// The results the statement may name, in the order D3 lists them: the
    /// order [`crate::model::GraphStatement::results`] keeps.
    pub fn results(self) -> &'static [ResultRole] {
        match self {
            Search::Reach => &[ResultRole::Reached],
            Search::BreadthFirst => &[
                ResultRole::Hops,
                ResultRole::Parent,
                ResultRole::First,
                ResultRole::Via,
            ],
            Search::ShortestPaths => &[
                ResultRole::Distance,
                ResultRole::Parent,
                ResultRole::First,
                ResultRole::Via,
            ],
            Search::TopologicalOrder => &[ResultRole::Rank, ResultRole::Cycle, ResultRole::Outcome],
            Search::Prune => &[ResultRole::Removed],
        }
    }

    /// Whether the statement may leave its roots out: a
    /// `<sce:topological-order>` that names none orders every vertex. Every
    /// other statement searches from its roots, and names them.
    pub fn roots_may_be_absent(self) -> bool {
        matches!(self, Search::TopologicalOrder)
    }
}

/// A result a statement over a graph names, by the attribute that names it
/// (docs/adr/0165, D3).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResultRole {
    /// `reached`: the set of the vertices reached.
    Reached,
    /// `hops`: the fewest arcs from a root to each vertex reached.
    Hops,
    /// `distance`: the least weight of a walk from a root to each.
    Distance,
    /// `parent`: the vertex before each on its walk.
    Parent,
    /// `first`: the first vertex after the root on each one's walk.
    First,
    /// `via`: the key of the entry of `edges` each one's walk enters it by.
    Via,
    /// `rank`: each ordered vertex's place in the order.
    Rank,
    /// `cycle`: the vertices of a cycle the order could not pass.
    Cycle,
    /// `outcome`: whether the order took every vertex.
    Outcome,
    /// `removed`: how many entries a prune removed.
    Removed,
}

impl ResultRole {
    /// Every result, in the order docs/adr/0165, D3 names them.
    pub const ALL: [ResultRole; 10] = [
        ResultRole::Reached,
        ResultRole::Hops,
        ResultRole::Distance,
        ResultRole::Parent,
        ResultRole::First,
        ResultRole::Via,
        ResultRole::Rank,
        ResultRole::Cycle,
        ResultRole::Outcome,
        ResultRole::Removed,
    ];

    /// The attribute that names the result on its statement.
    pub fn attr(self) -> &'static str {
        match self {
            ResultRole::Reached => "reached",
            ResultRole::Hops => "hops",
            ResultRole::Distance => "distance",
            ResultRole::Parent => "parent",
            ResultRole::First => "first",
            ResultRole::Via => "via",
            ResultRole::Rank => "rank",
            ResultRole::Cycle => "cycle",
            ResultRole::Outcome => "outcome",
            ResultRole::Removed => "removed",
        }
    }

    /// The result the attribute `attr` names.
    pub fn of_attr(attr: &str) -> Option<ResultRole> {
        ResultRole::ALL.into_iter().find(|role| role.attr() == attr)
    }
}

/// The limits the working storage of a machine's graphs is made for
/// (docs/adr/0165, D6): the most vertices, the most entries of `edges`, and
/// the most arcs, which are the entries, or twice them on a symmetric graph.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GraphLimits {
    /// The most vertices: the bound of `nodes`.
    pub vertices: u64,
    /// The most entries of `edges`: its bound.
    pub entries: u64,
    /// The most arcs.
    pub arcs: u64,
}

impl GraphLimits {
    /// The limits of a graph whose `nodes` hold at most `vertices` keys and
    /// whose `edges` at most `entries` entries, each two arcs where the graph
    /// is `symmetric`.
    pub fn of(vertices: u32, entries: u32, symmetric: bool) -> Self {
        let entries = u64::from(entries);
        GraphLimits {
            vertices: u64::from(vertices),
            entries,
            arcs: if symmetric { 2 * entries } else { entries },
        }
    }

    /// The limits that hold both `self` and `other`: what the one working
    /// storage of a machine's several graphs is made for, since no two
    /// statements run at once.
    pub fn widest(self, other: GraphLimits) -> Self {
        GraphLimits {
            vertices: self.vertices.max(other.vertices),
            entries: self.entries.max(other.entries),
            arcs: self.arcs.max(other.arcs),
        }
    }

    /// The limits that hold every graph of `graphs`, `bound` answering the
    /// bound of the table a name names, at the number the build gave it.
    /// `None` for a document that declares no graph, which keeps no working
    /// storage.
    pub fn of_graphs(graphs: &[GraphDecl], bound: &dyn Fn(&str) -> u32) -> Option<Self> {
        graphs
            .iter()
            .map(|graph| GraphLimits::of(bound(&graph.nodes), bound(&graph.edges), graph.symmetric))
            .reduce(GraphLimits::widest)
    }
}

impl GraphDecl {
    /// The tables the graph reads, `nodes` and then `edges`, once where one
    /// table is both.
    pub fn tables(&self) -> Vec<&str> {
        if self.nodes == self.edges {
            vec![self.nodes.as_str()]
        } else {
            vec![self.nodes.as_str(), self.edges.as_str()]
        }
    }
}

/// Each place the statement `action` writes, as the element and the attribute
/// that names it, and the place as written: the variable of each result, and
/// for a `<sce:prune>` each table of its graph, named by `graph`
/// ([`name_pruned_tables`]). Empty for an action that is no statement over a
/// graph. The one reading of what such a statement writes, for the rules of
/// what a statement may write, for what ends a proven fact, and for the map a
/// `<foreach>` around it walks a copy of.
pub fn written_places(action: &Action) -> Vec<(&'static str, &'static str, &str)> {
    let (Some(search), Some(statement)) = (Search::of(action), action.graph_statement.as_ref())
    else {
        return Vec::new();
    };
    let results = statement.results.iter().filter_map(|result| {
        ResultRole::of_attr(&result.name)
            .map(|role| (search.written(), role.attr(), result.variable.as_str()))
    });
    let tables = statement
        .pruned
        .iter()
        .map(|table| (search.written(), "graph", table.as_str()));
    results.chain(tables).collect()
}

/// Each `<sce:prune>` of `model` given the tables its graph declares
/// ([`crate::model::GraphStatement::pruned`]), read from the document's
/// declarations: the one reading of which tables a prune writes, so that what
/// the judge and every lowering take the statement to write is the
/// declaration's own. A prune of no graph the document declares is given none,
/// and is refused where it is judged.
pub(crate) fn name_pruned_tables(model: &mut SCXMLModel) {
    fn walk(actions: &mut [Action], graphs: &[GraphDecl]) {
        for action in actions {
            let prunes = Search::of(action) == Some(Search::Prune);
            if let Some(statement) = action.graph_statement.as_mut().filter(|_| prunes) {
                statement.pruned = graphs
                    .iter()
                    .find(|graph| graph.id == statement.graph)
                    .map(|graph| graph.tables().into_iter().map(str::to_string).collect())
                    .unwrap_or_default();
            }
            for block in action.nested_blocks_mut() {
                walk(block, graphs);
            }
        }
    }
    let graphs = &model.graphs;
    for mut block in crate::model::content_blocks_mut(&mut model.states, &mut model.history_states)
    {
        walk(block.actions(), graphs);
    }
}

/// The first statement over a graph `model` holds, in the order a reader
/// meets them from the top of the document, with the statement it is.
pub fn first_statement(model: &SCXMLModel) -> Option<(Search, &Action)> {
    let mut found = None;
    for block in model.content_blocks_in_document_order() {
        for action in block.actions() {
            action.walk(&mut |nested| {
                if found.is_none() {
                    found = Search::of(nested).map(|search| (search, nested));
                }
            });
        }
        if found.is_some() {
            break;
        }
    }
    found
}

/// The refusal of a document that holds a graph, or a statement over one, on
/// the lane `lane`, which lowers neither (docs/adr/0165, D7): by the name of
/// the first statement the document holds, or of the first graph it declares
/// where it holds no statement. Asked where a lane's lowering of a
/// `sce-static` document begins, after the document was judged as it is on
/// every lane and before the lane reads the document's maps, so that the
/// document is refused for the graph on every lane that lowers none. The
/// caller asks whether its lane is one
/// ([`crate::forge::codegen_matrix::GRAPH_BACKENDS`]); this answers for the
/// document. `Ok` for a document that holds neither.
pub(crate) fn unlowered(model: &SCXMLModel, lane: &str) -> Result<(), GenerateError> {
    if let Some((search, action)) = first_statement(model) {
        let graph = action
            .graph_statement
            .as_ref()
            .map(|statement| statement.graph.as_str())
            .unwrap_or_default();
        return Err(statement_unlowered(
            search,
            graph,
            lane,
            action.source_location.clone(),
        ));
    }
    match model.graphs.first() {
        Some(graph) => Err(graph_unlowered(graph, lane)),
        None => Ok(()),
    }
}

/// [`unlowered`] for an algorithm (docs/adr/0165, amendment of 2026-12-22):
/// the refusal of `m`, whose body declares a graph or holds a statement over
/// one, on the lane `lane`, which lowers neither, by the name of the first
/// statement its body holds, at any depth, or of the first graph it declares
/// where it holds none. Asked before the lane reads the algorithm's maps, so
/// that the algorithm is refused for the graph on every lane that lowers none,
/// as a statechart is. `Ok` for an algorithm that holds neither.
pub(crate) fn algorithm_unlowered(
    m: &crate::forge::model::AlgorithmModel,
    lane: &str,
) -> Result<(), GenerateError> {
    use crate::forge::model::AlgorithmStmt;
    use crate::forge::narrowing::Statement;
    fn first(stmts: &[AlgorithmStmt]) -> Option<&crate::forge::model::GraphSearchStmt> {
        stmts.iter().find_map(|stmt| match stmt {
            AlgorithmStmt::GraphSearch(search) => Some(search),
            other => other.blocks().into_iter().find_map(first),
        })
    }
    if let Some(search) = first(&m.body) {
        return Err(algorithm_statement_unlowered(search, lane));
    }
    match m.body.iter().find_map(|stmt| match stmt {
        AlgorithmStmt::Graph(decl) => Some(decl),
        _ => None,
    }) {
        Some(graph) => Err(graph_unlowered(graph, lane)),
        None => Ok(()),
    }
}

/// The refusal of the statement `search` of an algorithm on the lane `lane`,
/// where it is written.
pub(crate) fn algorithm_statement_unlowered(
    search: &crate::forge::model::GraphSearchStmt,
    lane: &str,
) -> GenerateError {
    statement_unlowered(
        search.search,
        &search.statement.graph,
        lane,
        search.source_location.clone(),
    )
}

/// The refusal of the statement `search` over the graph `graph` on the lane
/// `lane`, at `at`: the one wording of a statechart's and an algorithm's.
fn statement_unlowered(
    search: Search,
    graph: &str,
    lane: &str,
    at: Option<crate::forge::error::SourceLocation>,
) -> GenerateError {
    GenerateError::unsupported_at(
        format!(
            "<sce:{} graph=\"{graph}\">, a statement over a graph, has no {lane} lowering \
             yet: {} (docs/adr/0165, D7)",
            search.element(),
            served_by()
        ),
        at,
    )
}

/// The refusal of the graph `graph` on the lane `lane`, where it is declared.
fn graph_unlowered(graph: &GraphDecl, lane: &str) -> GenerateError {
    GenerateError::unsupported_at(
        format!(
            "<sce:{GRAPH_ELEMENT} id=\"{}\"> has no {lane} lowering yet: {} \
             (docs/adr/0165, D7)",
            graph.id,
            served_by()
        ),
        graph.source_location.clone(),
    )
}

/// Which backends lower a graph, as a refusal says it.
pub(crate) fn served_by() -> String {
    let served: Vec<&'static str> = crate::forge::codegen_matrix::GRAPH_BACKENDS
        .iter()
        .map(|language| language.canonical_name())
        .collect();
    if served.is_empty() {
        "no backend lowers a graph".to_string()
    } else {
        format!("a graph is lowered for {}", served.join(", "))
    }
}

/// The graph `child` declares, `<sce:graph id nodes edges tail head [weight]
/// [symmetric]>` (docs/adr/0165, D1), read where a statechart's root and an
/// algorithm's body declare one alike: one that leaves out what the relation
/// is read by, or whose `id` is no identifier, is refused here. What each
/// attribute names and holds is judged where its scope is known.
pub(crate) fn read_decl(
    child: &roxmltree::Node,
    source_name: &str,
) -> Result<GraphDecl, Located<ForgeError>> {
    const ELEMENT: &str = "<sce:graph>";
    let required = |attr: &str| {
        child.attribute(attr).map(str::to_string).ok_or_else(|| {
            crate::forge::parser::located(
                child,
                source_name,
                ValidationError::MissingAttribute {
                    element: ELEMENT.to_string(),
                    attr: attr.to_string(),
                },
            )
        })
    };
    let id = required("id")?;
    if !is_graph_id(&id) {
        return Err(crate::forge::parser::located(
            child,
            source_name,
            ValidationError::AttributeRuleViolated {
                element: ELEMENT.to_string(),
                attr: "id".to_string(),
                value: id,
                rule: "an identifier: a letter or '_', then letters, digits or '_'".to_string(),
            },
        ));
    }
    Ok(GraphDecl {
        id,
        nodes: required("nodes")?,
        edges: required("edges")?,
        tail: required("tail")?,
        head: required("head")?,
        weight: child.attribute("weight").unwrap_or("").to_string(),
        symmetric: crate::forge::parser::read_boolean_attr(
            child,
            source_name,
            ELEMENT,
            "symmetric",
        )?,
        source_location: crate::parser::source_location_of(child, source_name),
        spellings: crate::attribute_spelling::AttributeSpellings::of(child),
    })
}

/// A statement over a graph, `node`, read as the statement `search`
/// (docs/adr/0165, D3), where a statechart and an algorithm hold one alike:
/// its `graph`, its `roots`, and each result of the statement it names. A
/// result of another statement written on this one is refused here, where the
/// element is read, so that a build without the schema does not drop a result
/// its author named; the pruned tables are named once every graph in scope is
/// read ([`name_pruned_tables`]).
pub(crate) fn read_statement(
    search: Search,
    node: &roxmltree::Node,
    source_name: &str,
) -> Result<GraphStatement, Located<ForgeError>> {
    let element = search.written();
    let missing = |attr: &str| {
        crate::forge::parser::located(
            node,
            source_name,
            ValidationError::MissingAttribute {
                element: element.to_string(),
                attr: attr.to_string(),
            },
        )
    };
    let graph = node.attribute("graph").ok_or_else(|| missing("graph"))?;
    let roots = match node.attribute("roots") {
        Some(roots) => roots,
        None if search.roots_may_be_absent() => "",
        None => return Err(missing("roots")),
    };
    let admitted = search.results();
    if let Some((role, variable)) = ResultRole::ALL
        .into_iter()
        .filter(|role| !admitted.contains(role))
        .find_map(|role| node.attribute(role.attr()).map(|variable| (role, variable)))
    {
        let names: Vec<String> = admitted
            .iter()
            .map(|role| format!("`{}`", role.attr()))
            .collect();
        return Err(crate::forge::parser::located(
            node,
            source_name,
            ValidationError::AttributeRuleViolated {
                element: element.to_string(),
                attr: role.attr().to_string(),
                value: variable.to_string(),
                rule: format!(
                    "one of the results {element} writes ({}); `{}` is a result of another \
                     statement over a graph",
                    names.join(", "),
                    role.attr()
                ),
            },
        ));
    }
    let results = admitted
        .iter()
        .filter_map(|role| {
            node.attribute(role.attr()).map(|variable| GraphResult {
                name: role.attr().to_string(),
                variable: variable.to_string(),
            })
        })
        .collect();
    Ok(GraphStatement {
        graph: graph.to_string(),
        roots: roots.to_string(),
        results,
        pruned: Vec::new(),
    })
}

// The rules a graph and a statement over one are judged by (docs/adr/0165, D1,
// D3 and D6), said once for a statechart's judge
// (`crate::forge::static_datamodel`) and an algorithm's
// (`crate::forge::algorithm_graph`): each reads the types its own scope gives
// and hands them here.

/// The bound of the map, the set or the list `ty` is; `None` for any other
/// type.
pub(crate) fn held_bound(ty: &ValueType) -> Option<&Bound> {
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
        | ValueType::JsonObject(_)
        | ValueType::Inductive { .. } => None,
    }
}

/// Whether a result of the bound `result` holds an entry for every vertex of
/// a table of the bound `nodes` (docs/adr/0165, D6): the numbers the build
/// holds for both, after each limit a build moves, are compared, so two bounds
/// of one name always agree and two of different names agree in the builds
/// whose limits keep them so.
pub(crate) fn holds_every_vertex(result: &Bound, nodes: &Bound) -> bool {
    bound_order(nodes, result, &|_| 1) == BoundOrder::Fits
}

/// Whether a value of `ty` is one an expression computes: a number, a bool or
/// a text. Every other vertex is taken whole from a place that holds one, an
/// enum's value apart, which names its variant.
pub(crate) fn computed(ty: &ValueType) -> bool {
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
        | ValueType::JsonObject(_)
        | ValueType::Inductive { .. } => false,
    }
}

/// The integers the expression `judged` may be, read in `ctx`: a literal's
/// own value, or what the interval analysis proves of it (docs/adr/0133, D1)
/// and failing that every value of the type it was judged at, held within the
/// values of `own`, the type the expression has before the place it is summed
/// in widens it. Each is a range the value lies in, so their meet is one.
pub(crate) fn integer_range(
    judged: &Judged,
    own: InferredType,
    ctx: &TypeCtx<'_>,
) -> Option<(i128, i128)> {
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
pub(crate) fn reads(written: &str, name: &str) -> bool {
    crate::forge::expr::read_identifiers(written)
        .is_ok_and(|names| names.iter().any(|read| read == name))
}

/// The graphs of the ids `ids`, as a refusal names what is declared.
pub(crate) fn declared<'a>(ids: impl IntoIterator<Item = &'a str>) -> String {
    let ids: Vec<String> = ids.into_iter().map(|id| format!("'{id}'")).collect();
    match ids.as_slice() {
        [] => "no graph".to_string(),
        [one] => format!("the graph {one}"),
        many => format!("the graphs {}", many.join(", ")),
    }
}

/// The results `search` may name, as a refusal lists them: `hops, parent,
/// first or via`.
pub(crate) fn results_of(search: Search) -> String {
    let names: Vec<&str> = search.results().iter().map(|role| role.attr()).collect();
    match names.as_slice() {
        [] => String::new(),
        [one] => (*one).to_string(),
        [most @ .., last] => format!("{} or {last}", most.join(", ")),
    }
}

/// Whether a place of `held` is what the result `role` of a statement over a
/// graph whose vertices are values of `vertex` and whose `edges` are keyed by
/// `edge_key` is written to (docs/adr/0165, D3): a set of vertices, a map
/// from a vertex to its label, its neighbour or its arc's key, a list of
/// vertices, a count, or a value of the standard outcome enum, which
/// `outcome` tells by the alias of the enum a place holds a value of.
pub(crate) fn is_result(
    role: ResultRole,
    held: &ValueType,
    vertex: &ValueType,
    edge_key: &ValueType,
    outcome: &dyn Fn(&str) -> bool,
) -> bool {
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
        ResultRole::Via => keyed_to(edge_key),
        ResultRole::Cycle => matches!(held, ValueType::List { elem, .. } if **elem == *vertex),
        ResultRole::Removed => *held == ValueType::Scalar(SceType::Uint32),
        ResultRole::Outcome => match held {
            ValueType::Scalar(SceType::Enum(reference)) => outcome(&reference.alias),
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
            | ValueType::JsonObject(_)
            | ValueType::Inductive { .. } => false,
        },
    }
}

/// The type the result `role` of a statement over a graph whose vertices are
/// values of `vertex` and whose `edges` are keyed by `edge_key` is written
/// to, as a refusal names it.
pub(crate) fn result_type(role: ResultRole, vertex: &ValueType, edge_key: &ValueType) -> String {
    match role {
        ResultRole::Reached => format!("a `set<{vertex}>`"),
        ResultRole::Hops | ResultRole::Rank => format!("a `map<{vertex}, uint32>`"),
        ResultRole::Distance => format!("a `map<{vertex}, uint64>`"),
        ResultRole::Parent | ResultRole::First => format!("a `map<{vertex}, {vertex}>`"),
        ResultRole::Via => format!("a `map<{vertex}, {edge_key}>`"),
        ResultRole::Cycle => format!("a `list<{vertex}>`"),
        ResultRole::Removed => "a `uint32`".to_string(),
        ResultRole::Outcome => outcome_type(),
    }
}

/// The type an `outcome` is written to, as a refusal names it: a value of the
/// standard enum of an order's outcome.
pub(crate) fn outcome_type() -> String {
    format!("a value of the standard enum {ORDER_OUTCOME_DOCUMENT} (acyclic, cyclic)")
}

/// Which of what its statement reads the place `name` is, if it is one
/// (docs/adr/0165, D3): a table of the graph `decl`, a place the roots or an
/// expression of the graph read, or the place of `earlier`, a result the
/// statement names before it.
pub(crate) fn read_by_its_statement(
    name: &str,
    statement: &GraphStatement,
    decl: &GraphDecl,
    earlier: Option<&str>,
) -> Option<String> {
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

/// Why a `distance` a statement over a graph writes may pass a `uint64`
/// (docs/adr/0165, D6), where it may: a least walk visits no vertex twice, so
/// it has at most one arc fewer than `nodes_bound`, the bound of the
/// vertices, the table `nodes`, each of at most `largest`, the largest weight
/// the build proves. `None` where the sum stays within one.
pub(crate) fn distance_overflow(largest: u128, nodes_bound: &Bound, nodes: &str) -> Option<String> {
    let arcs = u128::from(nodes_bound.max.saturating_sub(1));
    if arcs.saturating_mul(largest) <= u128::from(u64::MAX) {
        return None;
    }
    Some(format!(
        "a path of at most {arcs} arcs, each of a weight of at most {largest}, may weigh more \
         than a uint64 holds, and no backend holds a wider distance yet: lower the bound of \
         '{}' or the type of the weight",
        nodes.trim()
    ))
}
