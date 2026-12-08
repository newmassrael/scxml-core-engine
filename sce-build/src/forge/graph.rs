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

use crate::forge::error::GenerateError;
use crate::forge::types::InferredType;
use crate::model::{Action, GraphDecl, SCXMLModel};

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
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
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
    let served = served_by();
    if let Some((search, action)) = first_statement(model) {
        let graph = action
            .graph_statement
            .as_ref()
            .map(|statement| statement.graph.as_str())
            .unwrap_or_default();
        return Err(GenerateError::unsupported_at(
            format!(
                "<sce:{} graph=\"{graph}\">, a statement over a graph, has no {lane} lowering \
                 yet: {served} (docs/adr/0165, D7)",
                search.element()
            ),
            action.source_location.clone(),
        ));
    }
    match model.graphs.first() {
        Some(graph) => Err(GenerateError::unsupported_at(
            format!(
                "<sce:{GRAPH_ELEMENT} id=\"{}\"> has no {lane} lowering yet: {served} \
                 (docs/adr/0165, D7)",
                graph.id
            ),
            graph.source_location.clone(),
        )),
        None => Ok(()),
    }
}

/// Which backends lower a graph, as a refusal says it.
fn served_by() -> String {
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
