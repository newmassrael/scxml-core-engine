// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! A graph is a name for the relation the build reads off two of a machine's
//! tables (docs/adr/0165, D1), declared by one `<sce:graph>` on the document
//! root, and five statements read it and write named variables whole (D3). The
//! declaration and each statement reach the model, the page and the page's
//! reader as the document wrote them; what the grammar cannot state is refused
//! where the element is read, and what the types and the bounds do not prove
//! is refused where the document is judged, each by a code of its own
//! (`graph/*`). Rust lowers what is accepted (D7): each statement a block that
//! holds no error path, over a working storage the machine keeps (D6).

use std::path::{Path, PathBuf};
use std::process::Command;

use sce_build::forge::diagnostic::SingleDiagnostic;
use sce_build::forge::error::{ForgeError, ValidationError, XmlError};
use sce_build::forge::graph::{ResultRole, Search};
use sce_build::forge::model::ForgeDocument;
use sce_build::forge::page::{normalise_page, write_page, Word, EN, LEXICONS, SHAPES};
use sce_build::forge::pseudo::{render, render_nodes, Deployment};
use sce_build::internal_queue_bound::InternalQueueBound;
use sce_build::model::{Action, GraphStatement, SCXMLModel};
use sce_build::parser::SCXMLParser;
use sce_build::scxml_semantic::ScxmlSemanticError;

/// The tables every document here declares: the routers, a set of their
/// numbers; the links, each from one router to another at a weight; the map of
/// each router's parent; and a variable for every result a statement names.
const TABLES: &str = r#"<data id="routers" sce:type="set&lt;uint32&gt;[routers_max=8]"/>
    <data id="links" sce:type="map&lt;uint32, uint32&gt;[links_max=16]"/>
    <data id="origin" sce:type="uint32" expr="1"/>
    <data id="seen" sce:type="set&lt;uint32&gt;[routers_max=8]"/>
    <data id="hops" sce:type="map&lt;uint32, uint32&gt;[routers_max=8]"/>
    <data id="up" sce:type="map&lt;uint32, uint32&gt;[routers_max=8]"/>
    <data id="hop" sce:type="map&lt;uint32, uint32&gt;[routers_max=8]"/>
    <data id="through" sce:type="map&lt;uint32, uint32&gt;[routers_max=8]"/>
    <data id="cost" sce:type="map&lt;uint32, uint64&gt;[routers_max=8]"/>
    <data id="rank" sce:type="map&lt;uint32, uint32&gt;[routers_max=8]"/>
    <data id="ring" sce:type="list&lt;uint32&gt;[routers_max=8]"/>
    <data id="dropped" sce:type="uint32" expr="0"/>"#;

/// The graphs the documents here declare: `net`, directed and weighted, each
/// link from its key to its value at a weight of one more than its key; and
/// `mesh`, the same links read both ways.
const GRAPHS: &str = r#"<sce:graph id="net" nodes="routers" edges="links" tail="key" head="row"
             weight="1"/>
  <sce:graph id="mesh" nodes="routers" edges="links" tail="key" head="row"
             symmetric="true"/>"#;

/// A statechart of `datamodel` that declares `tables`, whose root carries
/// `graphs` after them and whose one transition runs `statements`.
fn document(datamodel: &str, tables: &str, graphs: &str, statements: &str) -> String {
    let declared = if tables.is_empty() {
        String::new()
    } else {
        format!("<datamodel>\n    {tables}\n  </datamodel>")
    };
    format!(
        r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" datamodel="{datamodel}" initial="open" name="routes">
  {declared}
  {graphs}
  <state id="open">
    <transition event="topology.changed" type="internal">
      {statements}
    </transition>
  </state>
</scxml>"#
    )
}

/// One statement of each kind, each naming every result its kind writes.
const STATEMENTS: &str = r#"<sce:prune graph="net" roots="origin" removed="dropped"/>
      <sce:reach graph="net" roots="origin" reached="seen"/>
      <sce:breadth-first graph="mesh" roots="origin" hops="hops" parent="up" first="hop"
                         via="through"/>
      <sce:shortest-paths graph="net" roots="origin" distance="cost"/>
      <sce:topological-order graph="net" rank="rank" cycle="ring"/>"#;

fn parsed(graphs: &str, statements: &str) -> SCXMLModel {
    SCXMLParser::new()
        .parse_string(
            &document("sce-static", TABLES, graphs, statements),
            "routes",
        )
        .unwrap_or_else(|e| panic!("the document parses: {:?}", e.error))
}

/// The refusal of the document of `datamodel` that declares `tables`,
/// carries `graphs` and runs `statements`.
fn refusal(datamodel: &str, tables: &str, graphs: &str, statements: &str) -> ForgeError {
    SCXMLParser::new()
        .parse_string(&document(datamodel, tables, graphs, statements), "routes")
        .expect_err("the document is refused")
        .error
}

/// The statements of the document's one transition, in the order written.
fn statements_of(model: &SCXMLModel) -> &[Action] {
    &model.states["open"].transitions[0].actions
}

/// The statement `action` holds.
fn statement(action: &Action) -> &GraphStatement {
    action
        .graph_statement
        .as_ref()
        .unwrap_or_else(|| panic!("<{}> holds a statement", action.action_type))
}

#[test]
fn a_document_without_a_graph_declares_none() {
    assert!(parsed("", "").graphs.is_empty());
}

/// A graph as the document writes it: `id`, `nodes`, `edges`, `tail`,
/// `head`, `weight` and whether it is `symmetric`.
type Written<'a> = (&'a str, &'a str, &'a str, &'a str, &'a str, &'a str, bool);

#[test]
fn each_graph_is_read_in_document_order_with_every_attribute() {
    let model = parsed(GRAPHS, "");
    let read: Vec<Written<'_>> = model
        .graphs
        .iter()
        .map(|graph| {
            (
                graph.id.as_str(),
                graph.nodes.as_str(),
                graph.edges.as_str(),
                graph.tail.as_str(),
                graph.head.as_str(),
                graph.weight.as_str(),
                graph.symmetric,
            )
        })
        .collect();
    assert_eq!(
        read,
        vec![
            ("net", "routers", "links", "key", "row", "1", false),
            ("mesh", "routers", "links", "key", "row", "", true),
        ]
    );
}

/// A statement as the document writes it: which it is, its `graph`, its
/// `roots`, and each result it names with the variable it is written to.
type Stated<'a> = (Search, &'a str, &'a str, Vec<(&'a str, &'a str)>);

#[test]
fn each_statement_is_read_with_its_graph_its_roots_and_the_results_it_names() {
    let model = parsed(GRAPHS, STATEMENTS);
    let read: Vec<Stated<'_>> = statements_of(&model)
        .iter()
        .map(|action| {
            let held = statement(action);
            (
                Search::of(action).expect("each is a statement over a graph"),
                held.graph.as_str(),
                held.roots.as_str(),
                held.results
                    .iter()
                    .map(|result| (result.name.as_str(), result.variable.as_str()))
                    .collect(),
            )
        })
        .collect();
    assert_eq!(
        read,
        vec![
            (Search::Prune, "net", "origin", vec![("removed", "dropped")]),
            (Search::Reach, "net", "origin", vec![("reached", "seen")]),
            (
                Search::BreadthFirst,
                "mesh",
                "origin",
                vec![
                    ("hops", "hops"),
                    ("parent", "up"),
                    ("first", "hop"),
                    ("via", "through")
                ]
            ),
            (
                Search::ShortestPaths,
                "net",
                "origin",
                vec![("distance", "cost")]
            ),
            (
                Search::TopologicalOrder,
                "net",
                "",
                vec![("rank", "rank"), ("cycle", "ring")]
            ),
        ]
    );
}

/// docs/adr/0165, D3: a statement is a writer of every result it names, and a
/// prune of its graph's two tables, once where one table is both.
#[test]
fn a_statement_writes_its_results_and_a_prune_its_graphs_tables() {
    let model = parsed(GRAPHS, STATEMENTS);
    let written: Vec<Vec<(&str, &str, &str)>> = statements_of(&model)
        .iter()
        .map(sce_build::forge::graph::written_places)
        .collect();
    assert_eq!(
        written,
        vec![
            vec![
                ("<sce:prune>", "removed", "dropped"),
                ("<sce:prune>", "graph", "routers"),
                ("<sce:prune>", "graph", "links"),
            ],
            vec![("<sce:reach>", "reached", "seen")],
            vec![
                ("<sce:breadth-first>", "hops", "hops"),
                ("<sce:breadth-first>", "parent", "up"),
                ("<sce:breadth-first>", "first", "hop"),
                ("<sce:breadth-first>", "via", "through"),
            ],
            vec![("<sce:shortest-paths>", "distance", "cost")],
            vec![
                ("<sce:topological-order>", "rank", "rank"),
                ("<sce:topological-order>", "cycle", "ring"),
            ],
        ]
    );

    let one_table = parsed(
        r#"<sce:graph id="tree" nodes="up" edges="up" tail="row" head="key"/>"#,
        r#"<sce:prune graph="tree" roots="origin"/>"#,
    );
    assert_eq!(
        sce_build::forge::graph::written_places(&statements_of(&one_table)[0]),
        vec![("<sce:prune>", "graph", "up")],
        "a table that is both is written once"
    );
}

/// The element names, the action tags and the results each statement admits
/// are one table ([`Search`]): every element reads back as its statement, and
/// no result is admitted by a statement the record does not give it to.
#[test]
fn the_five_statements_are_named_once() {
    for search in Search::ALL {
        assert_eq!(Search::of_element(search.element()), Some(search));
        assert_eq!(Search::of_action_type(search.action_type()), Some(search));
        assert_eq!(search.written(), format!("<sce:{}>", search.element()));
        assert!(
            Action::TAGS.contains(&search.action_type()),
            "{} is a tag an action holds",
            search.action_type()
        );
        assert_eq!(
            Action::authored_fields(search.action_type()),
            ["graph_statement"]
        );
    }
    for role in ResultRole::ALL {
        assert_eq!(ResultRole::of_attr(role.attr()), Some(role));
        let admitted_by: Vec<Search> = Search::ALL
            .into_iter()
            .filter(|search| search.results().contains(&role))
            .collect();
        let expected: &[Search] = match role {
            ResultRole::Reached => &[Search::Reach],
            ResultRole::Hops => &[Search::BreadthFirst],
            ResultRole::Distance => &[Search::ShortestPaths],
            ResultRole::Parent | ResultRole::First | ResultRole::Via => {
                &[Search::BreadthFirst, Search::ShortestPaths]
            }
            ResultRole::Rank | ResultRole::Cycle | ResultRole::Outcome => {
                &[Search::TopologicalOrder]
            }
            ResultRole::Removed => &[Search::Prune],
        };
        assert_eq!(admitted_by, expected, "{}", role.attr());
    }
}

/// A graph is a relation over map or set variables, which exist under
/// `datamodel="sce-static"` alone: under any other, the declaration and each
/// statement are refused by name. The documents declare no table, so that
/// nothing but the graph or the statement is there to refuse.
#[test]
fn a_graph_and_a_statement_are_refused_outside_the_static_datamodel() {
    for (graphs, statements, construct) in [
        (GRAPHS, "", "<sce:graph>"),
        (
            "",
            r#"<sce:reach graph="net" roots="1" reached="seen"/>"#,
            "<sce:reach>",
        ),
        ("", r#"<sce:prune graph="net" roots="1"/>"#, "<sce:prune>"),
    ] {
        match refusal("null", "", graphs, statements) {
            ForgeError::Scxml(refused) => match *refused {
                ScxmlSemanticError::StaticDatamodelRule {
                    construct: named,
                    datamodel,
                    ..
                } => assert_eq!(
                    (named.as_str(), datamodel.as_str()),
                    (construct, "null"),
                    "{construct}"
                ),
                other => panic!("{construct}: refused as {other:?}"),
            },
            other => panic!("{construct}: refused as {other:?}"),
        }
    }
}

/// What the grammar requires of an element is refused by the schema where the
/// schema is checked and by the reader where it is not; either way, never
/// read as a graph of no tables or a search from no roots.
#[test]
fn a_graph_or_a_statement_that_leaves_out_what_it_is_read_by_is_refused() {
    for (graphs, statements, element, attribute) in [
        (
            r#"<sce:graph id="net" nodes="routers" edges="links" tail="key"/>"#,
            "",
            "<sce:graph>",
            "head",
        ),
        (
            r#"<sce:graph id="net" edges="links" tail="key" head="row"/>"#,
            "",
            "<sce:graph>",
            "nodes",
        ),
        (
            GRAPHS,
            r#"<sce:reach roots="origin" reached="seen"/>"#,
            "<sce:reach>",
            "graph",
        ),
        (
            GRAPHS,
            r#"<sce:shortest-paths graph="net" distance="cost"/>"#,
            "<sce:shortest-paths>",
            "roots",
        ),
    ] {
        match refusal("sce-static", TABLES, graphs, statements) {
            ForgeError::Validation(refused) => match *refused {
                ValidationError::MissingAttribute {
                    element: named,
                    attr,
                } => assert_eq!(
                    (named.as_str(), attr.as_str()),
                    (element, attribute),
                    "{element} without {attribute}"
                ),
                other => panic!("{element} without {attribute}: refused as {other:?}"),
            },
            ForgeError::Xml(XmlError::SchemaValidation(_)) => {}
            other => panic!("{element} without {attribute}: refused as {other:?}"),
        }
    }
}

/// A value the grammar states a rule for is refused by the schema where the
/// schema is checked, and by the reader where it is not; either way, never
/// read.
#[test]
fn a_graph_whose_id_is_no_identifier_is_refused() {
    for id in ["1st", "two words", "a-b", ""] {
        let graph = format!(
            r#"<sce:graph id="{id}" nodes="routers" edges="links" tail="key" head="row"/>"#
        );
        match refusal("sce-static", TABLES, &graph, "") {
            ForgeError::Validation(refused) => match *refused {
                ValidationError::AttributeRuleViolated {
                    element,
                    attr,
                    value,
                    ..
                } => assert_eq!(
                    (element.as_str(), attr.as_str(), value.as_str()),
                    ("<sce:graph>", "id", id)
                ),
                other => panic!("`{id}`: refused as {other:?}"),
            },
            ForgeError::Xml(XmlError::SchemaValidation(_)) => {}
            other => panic!("`{id}`: refused as {other:?}"),
        }
    }
    for id in ["net", "_net", "net_2", "N"] {
        assert!(sce_build::forge::graph::is_graph_id(id), "{id}");
    }
}

/// A result of another statement written on this one is refused, so that a
/// build without the schema does not drop a result its author named.
#[test]
fn a_result_of_another_statement_is_refused_where_it_is_written() {
    for (statement, element, attribute) in [
        (
            r#"<sce:reach graph="net" roots="origin" reached="seen" hops="hops"/>"#,
            "<sce:reach>",
            "hops",
        ),
        (
            r#"<sce:breadth-first graph="net" roots="origin" distance="cost"/>"#,
            "<sce:breadth-first>",
            "distance",
        ),
        (
            r#"<sce:prune graph="net" roots="origin" reached="seen"/>"#,
            "<sce:prune>",
            "reached",
        ),
    ] {
        match refusal("sce-static", TABLES, GRAPHS, statement) {
            ForgeError::Validation(refused) => match *refused {
                ValidationError::AttributeRuleViolated {
                    element: named,
                    attr,
                    ..
                } => assert_eq!(
                    (named.as_str(), attr.as_str()),
                    (element, attribute),
                    "{statement}"
                ),
                other => panic!("{statement}: refused as {other:?}"),
            },
            ForgeError::Xml(XmlError::SchemaValidation(_)) => {}
            other => panic!("{statement}: refused as {other:?}"),
        }
    }
}

/// A `<sce:topological-order>` may leave its roots out, and then orders
/// every vertex; no other statement may.
#[test]
fn only_a_topological_order_may_leave_its_roots_out() {
    for search in Search::ALL {
        assert_eq!(
            search.roots_may_be_absent(),
            search == Search::TopologicalOrder,
            "{}",
            search.element()
        );
    }
    let model = parsed(
        GRAPHS,
        r#"<sce:topological-order graph="net" roots="origin" rank="rank"/>"#,
    );
    assert_eq!(statement(&statements_of(&model)[0]).roots, "origin");
}

/// The lines of `page` under the line `head`, each without its indent, as
/// many as `count`.
fn under<'a>(page: &'a str, head: &str, count: usize) -> Vec<&'a str> {
    let lines: Vec<&str> = page.lines().map(str::trim).collect();
    let at = lines
        .iter()
        .position(|line| *line == head)
        .unwrap_or_else(|| panic!("no line `{head}` on the page:\n{page}"));
    lines[at + 1..].iter().take(count).copied().collect()
}

#[test]
fn every_graph_and_statement_is_on_the_page_and_reads_back_whole() {
    let model = parsed(GRAPHS, STATEMENTS);
    let page =
        render(&ForgeDocument::Statechart(Box::new(model.clone()))).expect("the document renders");
    let blocks: [(&str, &[&str]); 7] = [
        (
            "graph net:",
            &[
                "nodes routers",
                "edges links",
                "tail key",
                "head row",
                "weight 1",
            ],
        ),
        (
            "graph mesh:",
            &[
                "nodes routers",
                "edges links",
                "tail key",
                "head row",
                "symmetric",
            ],
        ),
        ("prune net:", &["roots origin", "removed dropped"]),
        ("reach net:", &["roots origin", "reached seen"]),
        (
            "breadth-first mesh:",
            &[
                "roots origin",
                "hops hops",
                "parent up",
                "first hop",
                "via through",
            ],
        ),
        ("shortest-paths net:", &["roots origin", "distance cost"]),
        ("topological-order net:", &["rank rank", "cycle ring"]),
    ];
    for (head, lines) in blocks {
        assert_eq!(under(&page, head, lines.len()), lines, "{head}\n{page}");
    }
    let back = match sce_build::forge::unpseudo::parse(&page).expect("the page reads back") {
        ForgeDocument::Statechart(back) => *back,
        other => panic!("the page read back as {:?}", other.kind()),
    };
    assert_eq!(
        serde_json::to_value(&back.graphs).expect("serializes"),
        serde_json::to_value(&model.graphs).expect("serializes"),
    );
    let stated = |model: &SCXMLModel| -> Vec<serde_json::Value> {
        statements_of(model)
            .iter()
            .map(|action| {
                serde_json::json!({
                    "type": action.action_type,
                    "statement": serde_json::to_value(statement(action)).expect("serializes"),
                })
            })
            .collect()
    };
    assert_eq!(stated(&back), stated(&model));
}

/// The default lexicon names each statement by its element, so the page and
/// the document say one word; and the page in every shape and every lexicon is
/// the canonical page under other words.
#[test]
fn a_statement_keeps_its_word_in_every_shape_and_lexicon() {
    for (search, word) in [
        (Search::Reach, Word::Reach),
        (Search::BreadthFirst, Word::BreadthFirst),
        (Search::ShortestPaths, Word::ShortestPaths),
        (Search::TopologicalOrder, Word::TopologicalOrder),
        (Search::Prune, Word::Prune),
    ] {
        assert_eq!((EN.word)(word), search.element());
    }
    assert_eq!(
        (EN.word)(Word::Graph),
        sce_build::forge::graph::GRAPH_ELEMENT
    );

    let document = ForgeDocument::Statechart(Box::new(parsed(GRAPHS, STATEMENTS)));
    let canonical = render(&document).expect("the document renders");
    let nodes = render_nodes(&document, &Deployment::default()).expect("the document renders");
    for shape in SHAPES {
        for lexicon in LEXICONS {
            let page = write_page(&nodes, *shape, lexicon).unwrap_or_else(|refusal| {
                panic!(
                    "the {} shape writes the {} page: {refusal:?}",
                    shape.name(),
                    lexicon.name
                )
            });
            let read = normalise_page(&page).unwrap_or_else(|refusal| {
                panic!(
                    "the {} page in the {} shape reads back: {refusal:?}\n{page}",
                    lexicon.name,
                    shape.name()
                )
            });
            assert_eq!(
                read,
                canonical,
                "the {} page in the {} shape",
                lexicon.name,
                shape.name()
            );
        }
    }
}

/// Variables beside [`TABLES`] that the refusals below name: a text and a set
/// of texts, which are no vertex of a graph over numbers; a signed number; a
/// set too small to hold every router; a table of maps; and a map whose values
/// are 64-bit weights.
const MORE: &str = r#"<data id="label" sce:type="string[8]" expr="''"/>
    <data id="names" sce:type="set&lt;string[8]&gt;[routers_max=8]"/>
    <data id="delta" sce:type="int32" expr="0"/>
    <data id="few" sce:type="set&lt;uint32&gt;[4]"/>
    <data id="trees" sce:type="map&lt;uint32, map&lt;uint32, uint64&gt;[routers_max=8]&gt;[routers_max=8]"/>
    <data id="heavy" sce:type="map&lt;uint32, uint64&gt;[links_max=16]"/>"#;

/// The code the judge refuses the document of `graphs` and `statements`
/// with, over [`TABLES`] and [`MORE`], and what the refusal says.
fn refused_as(graphs: &str, statements: &str) -> (&'static str, String) {
    let tables = format!("{TABLES}\n    {MORE}");
    let error = refusal("sce-static", &tables, graphs, statements);
    (error.diagnostic_payload().code.as_str(), error.to_string())
}

/// The document of `graphs` and `statements` over [`TABLES`] and [`MORE`] is
/// judged and accepted.
fn accepted(graphs: &str, statements: &str) {
    let tables = format!("{TABLES}\n    {MORE}");
    if let Err(refused) = SCXMLParser::new().parse_string(
        &document("sce-static", &tables, graphs, statements),
        "routes",
    ) {
        panic!(
            "the document is accepted:\n{graphs}\n{statements}\n{:?}",
            refused.error
        );
    }
}

/// Each of `cases`, graphs and statements, is refused with `code`, its
/// message holding the words beside it.
fn each_is_refused_as(code: &str, cases: &[(&str, &str, &str)]) {
    for (graphs, statements, words) in cases {
        let (refused, message) = refused_as(graphs, statements);
        assert_eq!(refused, code, "{graphs}\n{statements}\n{message}");
        assert!(
            message.contains(words),
            "the refusal of\n{graphs}\n{statements}\nsays `{words}`: {message}"
        );
    }
}

/// A graph over [`TABLES`]' routers and links with the attributes `rest`.
fn graph_with(rest: &str) -> String {
    format!(r#"<sce:graph id="odd" nodes="routers" edges="links" {rest}/>"#)
}

/// docs/adr/0165, D1: `nodes` and `edges` name maps or sets of the document.
#[test]
fn a_graph_over_what_is_no_map_or_set_is_refused() {
    each_is_refused_as(
        "graph/table-not-map",
        &[
            (
                r#"<sce:graph id="odd" nodes="origin" edges="links" tail="key" head="row"/>"#,
                "",
                "'origin' is a variable of `uint32`",
            ),
            (
                r#"<sce:graph id="odd" nodes="routers" edges="ring" tail="key" head="key"/>"#,
                "",
                "edges=\"ring\"",
            ),
            (
                r#"<sce:graph id="odd" nodes="nowhere" edges="links" tail="key" head="row"/>"#,
                "",
                "'nowhere' names no variable of the document",
            ),
        ],
    );
}

/// docs/adr/0165, D1: `tail` and `head` are of the key type of `nodes`.
#[test]
fn an_end_of_an_arc_that_is_no_vertex_is_refused() {
    each_is_refused_as(
        "graph/endpoint-type-mismatch",
        &[
            (
                graph_with(r#"tail="key" head="row === 1""#).as_str(),
                "",
                "head=\"row === 1\"",
            ),
            (
                graph_with(r#"tail="label" head="row""#).as_str(),
                "",
                "the key type of the graph's nodes",
            ),
            (
                r#"<sce:graph id="odd" nodes="names" edges="links" tail="key" head="row"/>"#,
                "",
                "tail=\"key\"",
            ),
        ],
    );
}

/// docs/adr/0165, D1 and D2: a weight is of an unsigned integer type.
#[test]
fn a_weight_that_is_no_unsigned_integer_is_refused() {
    each_is_refused_as(
        "graph/weight-not-unsigned-integer",
        &[
            (
                graph_with(r#"tail="key" head="row" weight="delta""#).as_str(),
                "",
                "weight=\"delta\"",
            ),
            (
                graph_with(r#"tail="key" head="row" weight="row === 1""#).as_str(),
                "",
                "a weight is a value of an unsigned integer type",
            ),
        ],
    );
}

/// docs/adr/0165, D1 and D3; docs/adr/0133, D1: each expression a statement
/// reads is one the build proves total, since a statement holds no error path.
#[test]
fn an_expression_of_a_graph_that_may_fail_is_refused() {
    each_is_refused_as(
        "graph/expression-may-fail",
        &[
            (
                graph_with(r#"tail="key + 1" head="row""#).as_str(),
                "",
                "<sce:graph id=\"odd\"> tail=\"key + 1\" may fail",
            ),
            (
                graph_with(r#"tail="key" head="row" weight="row / key""#).as_str(),
                "",
                "weight=\"row / key\" may fail",
            ),
            (
                GRAPHS,
                r#"<sce:reach graph="net" roots="origin + 1" reached="seen"/>"#,
                "<sce:reach graph=\"net\"> roots=\"origin + 1\" may fail",
            ),
        ],
    );
}

/// docs/adr/0165, D1: a graph's id is unique among the document's graphs.
#[test]
fn a_second_graph_of_one_id_is_refused() {
    each_is_refused_as(
        "graph/duplicate-graph",
        &[(
            r#"<sce:graph id="net" nodes="routers" edges="links" tail="key" head="row"/>
  <sce:graph id="net" nodes="routers" edges="links" tail="row" head="key"/>"#,
            "",
            "<sce:graph id=\"net\">",
        )],
    );
}

/// docs/adr/0165, D3: a statement names a graph of the document.
#[test]
fn a_statement_over_no_graph_of_the_document_is_refused() {
    each_is_refused_as(
        "graph/unknown-graph",
        &[
            (
                GRAPHS,
                r#"<sce:reach graph="nowhere" roots="origin" reached="seen"/>"#,
                "declares the graphs 'net', 'mesh'",
            ),
            (
                "",
                r#"<sce:prune graph="net" roots="origin"/>"#,
                "declares no graph",
            ),
        ],
    );
}

/// docs/adr/0165, D2: roots are a vertex or a set of vertices.
#[test]
fn roots_that_are_no_vertex_and_no_set_of_them_are_refused() {
    each_is_refused_as(
        "graph/roots-type-mismatch",
        &[
            (
                GRAPHS,
                r#"<sce:reach graph="net" roots="label" reached="seen"/>"#,
                "roots=\"label\"",
            ),
            (
                GRAPHS,
                r#"<sce:reach graph="net" roots="names" reached="seen"/>"#,
                "the roots are a variable of `set<string[8]>",
            ),
            (
                GRAPHS,
                r#"<sce:reach graph="net" roots="hops" reached="seen"/>"#,
                "or a set of it",
            ),
            (
                GRAPHS,
                r#"<sce:reach graph="net" roots="ring" reached="seen"/>"#,
                "the roots are a variable of `list<uint32>",
            ),
        ],
    );
    accepted(
        GRAPHS,
        r#"<sce:breadth-first graph="mesh" roots="seen" hops="hops"/>
      <sce:breadth-first graph="mesh" roots="7" hops="hops"/>"#,
    );
}

/// A record of two numbers, a place on a grid, the payload of `event`.
fn site_schema(name: &str, event: &str) -> String {
    format!(
        r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="event-schema" name="{name}" sce:event-name="{event}">
  <datamodel>
    <data id="x" sce:type="uint32" sce:direction="in"/>
    <data id="y" sce:type="uint32" sce:direction="in"/>
  </datamodel>
</scxml>"#
    )
}

/// A payload of `topology.changed` that holds a place in its field `at`.
const MOVED_SCHEMA: &str = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="event-schema" name="grid_moved" sce:event-name="topology.changed">
  <sce:import kind="event-schema" src="grid_site.scxml" as="Site"/>
  <datamodel>
    <data id="at" sce:type="record:Site" sce:direction="in"/>
  </datamodel>
</scxml>"#;

/// A statechart whose vertices are places, records of `grid_site`: `sites`
/// the places, `ways` each place's way to another, and `here` one place. Its
/// root carries `graph`, its one transition, on `topology.changed`, whose
/// payload is the schema `payload`, runs `statements`. Written in `dir`
/// beside the schemas it imports.
fn grid(dir: &Path, payload: &str, graph: &str, statements: &str) -> PathBuf {
    for (name, text) in [
        ("grid_site", site_schema("grid_site", "site.seen")),
        (
            "grid_changed",
            site_schema("grid_changed", "topology.changed"),
        ),
        ("grid_moved", MOVED_SCHEMA.to_string()),
    ] {
        std::fs::write(dir.join(format!("{name}.scxml")), text).expect("write a schema");
    }
    let path = dir.join("grid.scxml");
    let text = format!(
        r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" datamodel="sce-static" initial="open" name="grid">
  <sce:import kind="event-schema" src="grid_site.scxml" as="Site"/>
  <sce:import kind="event-schema" src="{payload}.scxml" as="Changed"/>
  <datamodel>
    <data id="sites" sce:type="set&lt;record:Site&gt;[4]"/>
    <data id="ways" sce:type="map&lt;record:Site, record:Site&gt;[4]"/>
    <data id="found" sce:type="set&lt;record:Site&gt;[4]"/>
    <data id="here" sce:type="record:Site">
      <sce:set name="x" expr="0"/>
      <sce:set name="y" expr="0"/>
    </data>
  </datamodel>
  {graph}
  <state id="open">
    <transition event="topology.changed" type="internal">
      {statements}
    </transition>
  </state>
</scxml>"#
    );
    std::fs::write(&path, text).expect("write the statechart");
    path
}

/// The graph of [`grid`]: each way an arc from its key to its value.
const GRID: &str = r#"<sce:graph id="grid" nodes="sites" edges="ways" tail="key" head="row"/>"#;

/// The code and the words the judge refuses the statechart at `path` with.
fn file_refused_as(path: &Path) -> (&'static str, String) {
    let error = SCXMLParser::new()
        .parse_file(path.to_str().expect("a utf-8 path"))
        .expect_err("the document is refused")
        .error;
    (error.diagnostic_payload().code.as_str(), error.to_string())
}

/// docs/adr/0165, D1 and D2, with docs/adr/0108, D3: a vertex that is a
/// record is taken as the key of a map takes one, by the name of a record of
/// the schema, an entry's `key` or `row` among them, or as the payload taken
/// whole; a record a field holds, which no name holds whole, is no vertex.
/// Rust lends the numbering each entry's record where the walk binds it.
#[test]
fn a_vertex_that_is_a_record_is_taken_by_its_name() {
    let dir = tempfile::tempdir().expect("a scratch directory");
    let named = grid(
        dir.path(),
        "grid_changed",
        GRID,
        r#"<sce:reach graph="grid" roots="here" reached="found"/>
      <sce:reach graph="grid" roots="_event.data" reached="found"/>"#,
    );
    let (ok, printed, code) = rust_of(&named);
    assert!(ok, "Rust generates a graph over records:\n{printed}");
    let reach = lowered(&code, "reach", "grid");
    for held in [
        // Each end binds only the half of the entry its vertex reads.
        "|&key, _, sce_vertex| sce_vertex.of(&key)",
        "|_, &row, sce_vertex| sce_vertex.of(&row)",
        "let sce_root = &",
        "sce_graph.write_reached(&mut self.v_found);",
    ] {
        assert!(reach.contains(held), "no `{held}` in:\n{reach}");
    }

    let through_a_field = grid(
        dir.path(),
        "grid_moved",
        GRID,
        r#"<sce:reach graph="grid" roots="_event.data.at" reached="found"/>"#,
    );
    let (code, message) = file_refused_as(&through_a_field);
    assert_eq!(code, "graph/roots-type-mismatch", "{message}");
    assert!(
        message.contains("roots=\"_event.data.at\"") && message.contains("by its name"),
        "{message}"
    );

    let a_number = grid(
        dir.path(),
        "grid_changed",
        r#"<sce:graph id="grid" nodes="sites" edges="ways" tail="key" head="here.x"/>"#,
        r#"<sce:reach graph="grid" roots="here" reached="found"/>"#,
    );
    let (code, message) = file_refused_as(&a_number);
    assert_eq!(code, "graph/endpoint-type-mismatch", "{message}");
    assert!(
        message.contains("head=\"here.x\"") && message.contains("it is a value of `uint32`"),
        "{message}"
    );
}

/// docs/adr/0165, D3 and D6: each result is a variable of the type its
/// statement writes.
#[test]
fn a_result_of_another_type_than_its_statement_writes_is_refused() {
    each_is_refused_as(
        "graph/result-type-mismatch",
        &[
            (
                GRAPHS,
                r#"<sce:reach graph="net" roots="origin" reached="hops"/>"#,
                "the statement writes a `set<uint32>` there",
            ),
            (
                GRAPHS,
                r#"<sce:shortest-paths graph="net" roots="origin" distance="hops"/>"#,
                "the statement writes a `map<uint32, uint64>` there",
            ),
            (
                GRAPHS,
                r#"<sce:breadth-first graph="mesh" roots="origin" hops="cost"/>"#,
                "the statement writes a `map<uint32, uint32>` there",
            ),
            (
                GRAPHS,
                r#"<sce:topological-order graph="net" cycle="seen"/>"#,
                "the statement writes a `list<uint32>` there",
            ),
            (
                GRAPHS,
                r#"<sce:topological-order graph="net" outcome="dropped"/>"#,
                "sce:std/graph/order_outcome.scxml",
            ),
            (
                GRAPHS,
                r#"<sce:prune graph="net" roots="origin" removed="delta"/>"#,
                "the statement writes a `uint32` there",
            ),
        ],
    );
}

/// docs/adr/0165, D6: a result holds an entry for every vertex, so its bound
/// is at least the bound of the graph's nodes.
#[test]
fn a_result_whose_bound_is_below_its_graphs_nodes_is_refused() {
    each_is_refused_as(
        "graph/result-bound-below-nodes",
        &[(
            GRAPHS,
            r#"<sce:reach graph="net" roots="origin" reached="few"/>"#,
            "'few' holds at most 4 and the graph's nodes 'routers' at most routers_max=8",
        )],
    );
    // A graph over the smaller set is held by it, and by a larger one.
    accepted(
        r#"<sce:graph id="small" nodes="few" edges="links" tail="key" head="row"/>"#,
        r#"<sce:reach graph="small" roots="origin" reached="seen"/>"#,
    );
}

/// docs/adr/0165, D3: a result is written whole to a variable of the
/// document.
#[test]
fn a_result_that_names_no_variable_of_the_document_is_refused() {
    each_is_refused_as(
        "graph/result-target",
        &[
            (
                GRAPHS,
                r#"<sce:reach graph="net" roots="origin" reached="nowhere"/>"#,
                "`nowhere` names no variable of the document",
            ),
            (
                GRAPHS,
                r#"<sce:shortest-paths graph="net" roots="origin" distance="trees[origin]"/>"#,
                "`trees[origin]` is a place inside a variable",
            ),
            (
                GRAPHS,
                r#"<foreach array="routers" item="start">
        <sce:reach graph="net" roots="start" reached="start"/>
      </foreach>"#,
                "`start` is bound by a <foreach>",
            ),
        ],
    );
}

/// docs/adr/0165, D3: a result is nothing its statement reads, and no other
/// result of it.
#[test]
fn a_result_its_own_statement_reads_is_refused() {
    each_is_refused_as(
        "graph/result-aliases-input",
        &[
            (
                GRAPHS,
                r#"<sce:reach graph="net" roots="origin" reached="routers"/>"#,
                "'routers' is the nodes of the graph 'net'",
            ),
            (
                r#"<sce:graph id="tree" nodes="up" edges="up" tail="row" head="key"/>"#,
                r#"<sce:breadth-first graph="tree" roots="origin" parent="up"/>"#,
                "'up' is the nodes of the graph 'tree'",
            ),
            (
                GRAPHS,
                r#"<sce:prune graph="net" roots="dropped" removed="dropped"/>"#,
                "read by the roots of the statement, `dropped`",
            ),
            (
                graph_with(r#"tail="origin" head="row""#).as_str(),
                r#"<sce:prune graph="odd" roots="1" removed="origin"/>"#,
                "read by the tail of the graph 'odd', `origin`",
            ),
            (
                GRAPHS,
                r#"<sce:breadth-first graph="mesh" roots="origin" parent="up" first="up"/>"#,
                "the statement's `parent` too",
            ),
        ],
    );
}

/// docs/adr/0165, D3: a search names a result; a prune, whose effect is on its
/// graph's tables, need name none.
#[test]
fn a_search_that_names_no_result_is_refused() {
    each_is_refused_as(
        "graph/no-result",
        &[
            (
                GRAPHS,
                r#"<sce:breadth-first graph="mesh" roots="origin"/>"#,
                "name hops, parent, first or via",
            ),
            (
                GRAPHS,
                r#"<sce:topological-order graph="net"/>"#,
                "name rank, cycle or outcome",
            ),
        ],
    );
    accepted(GRAPHS, r#"<sce:prune graph="net" roots="origin"/>"#);
}

/// docs/adr/0165, D3: a shortest-paths search reads a weight.
#[test]
fn a_shortest_paths_search_over_a_graph_of_no_weight_is_refused() {
    each_is_refused_as(
        "graph/unweighted",
        &[(
            GRAPHS,
            r#"<sce:shortest-paths graph="mesh" roots="origin" distance="cost"/>"#,
            "<sce:shortest-paths graph=\"mesh\">",
        )],
    );
}

/// docs/adr/0165, D6: a distance is the sum of at most one arc fewer than the
/// bound of the vertices, each of at most the largest weight the build proves,
/// and is refused where that may pass its type. A weight of 32 bits over the
/// same vertices always fits, and the tree of a search, which is written as
/// keys, is asked nothing of the sum.
#[test]
fn a_distance_that_may_pass_its_type_is_refused() {
    let far = r#"<sce:graph id="far" nodes="routers" edges="heavy" tail="key" head="key"
             weight="row"/>"#;
    each_is_refused_as(
        "graph/label-may-overflow",
        &[(
            far,
            r#"<sce:shortest-paths graph="far" roots="origin" distance="cost"/>"#,
            "a path of at most 7 arcs, each of a weight of at most 18446744073709551615",
        )],
    );
    accepted(
        far,
        r#"<sce:shortest-paths graph="far" roots="origin" parent="up" first="hop"/>"#,
    );
    accepted(
        r#"<sce:graph id="near" nodes="routers" edges="links" tail="key" head="row"
             weight="row"/>"#,
        r#"<sce:shortest-paths graph="near" roots="origin" distance="cost" parent="up"/>"#,
    );
}

/// The committed machine of the router's table names every construct at once,
/// over records, and is judged and accepted whole.
#[test]
fn the_router_fixture_is_judged_and_accepted() {
    let model = SCXMLParser::new()
        .parse_file(router_fixture().to_str().expect("a utf-8 path"))
        .unwrap_or_else(|e| panic!("the router's table is accepted: {:?}", e.error));
    let ids: Vec<&str> = model.graphs.iter().map(|graph| graph.id.as_str()).collect();
    assert_eq!(ids, ["net", "mesh", "family"]);
}

/// The committed machine of the router's table.
fn router_fixture() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/graph_machine/router_table.scxml")
}

/// The Rust `sce-codegen generate` writes for the statechart at `path`:
/// whether it passed, what it printed, and every Rust file it wrote, joined.
fn rust_of(path: &Path) -> (bool, String, String) {
    let repo_root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("sce-build has a parent");
    let out_dir = tempfile::tempdir().expect("an output directory");
    let out = Command::new(env!("CARGO_BIN_EXE_sce-codegen"))
        .arg("--workspace-root")
        .arg(repo_root)
        .arg("--error-format=json")
        .args(["generate", "-l", "rust", "-o"])
        .arg(out_dir.path())
        .arg(path)
        .output()
        .expect("invoke sce-codegen");
    let printed =
        String::from_utf8_lossy(&out.stderr).into_owned() + &String::from_utf8_lossy(&out.stdout);
    let mut code = String::new();
    for entry in std::fs::read_dir(out_dir.path()).expect("read the output") {
        let file = entry.expect("an output file").path();
        if file.extension().is_some_and(|ext| ext == "rs") {
            code.push_str(&std::fs::read_to_string(&file).expect("read a generated file"));
        }
    }
    (out.status.success(), printed, code)
}

/// [`rust_of`] the `sce-static` document over [`TABLES`] that carries `graphs`
/// and runs `statements`, which Rust must generate.
fn generated(graphs: &str, statements: &str) -> String {
    let dir = tempfile::tempdir().expect("a scratch directory");
    let path = dir.path().join("routes.scxml");
    std::fs::write(&path, document("sce-static", TABLES, graphs, statements))
        .expect("write the statechart");
    let (ok, printed, code) = rust_of(&path);
    assert!(ok, "Rust generates the document:\n{printed}");
    code
}

/// The block `<sce:{element} graph="{graph}">` is lowered to in `code`, which
/// stands bare after the comment that names it: nothing receives a failure
/// from it.
fn lowered<'a>(code: &'a str, element: &str, graph: &str) -> &'a str {
    let named = format!("// docs/adr/0165: <sce:{element} graph=\"{graph}\">");
    let at = code
        .find(&named)
        .unwrap_or_else(|| panic!("no `{named}` in:\n{code}"));
    let rest = &code[at + named.len()..];
    let open = rest.find('{').expect("the statement is a block");
    assert!(
        rest[..open].trim().is_empty(),
        "`{named}` is received by `{}`:\n{code}",
        rest[..open].trim()
    );
    let mut depth = 0usize;
    for (offset, character) in rest[open..].char_indices() {
        match character {
            '{' => depth += 1,
            '}' => {
                depth -= 1;
                if depth == 0 {
                    return &rest[open..open + offset + 1];
                }
            }
            _ => {}
        }
    }
    panic!("the block of `{named}` does not end in:\n{code}")
}

/// docs/adr/0165, D3, D6 and D7: Rust generates each statement as a block over
/// the machine's own tables, in the one working storage the machine keeps,
/// made for the widest of its graphs (eight routers, sixteen links, and the
/// thirty-two arcs `mesh` reads them as) and written where the machine is
/// built. The block holds no error path (docs/adr/0133, D1): no value says
/// whether it failed, nothing ends its block, and nothing in it is tried.
#[test]
fn each_statement_is_generated_for_rust_as_a_block_that_holds_no_error_path() {
    let code = generated(GRAPHS, STATEMENTS);
    for held in [
        "sce_graph_store: <SceStorage as ::sce_forge_runtime::graph::GraphWorking>::Store<8, 16, \
         32>,",
        " as ::sce_forge_runtime::graph::WorkingStore>::write_new(::core::ptr::addr_of_mut!((*\
         sce_policy).sce_graph_store));",
    ] {
        assert!(
            code.contains(held),
            "no `{held}` in the generated Rust:\n{code}"
        );
    }
    let net = "::sce_forge_runtime::graph::WorkingStore::lend(&mut self.sce_graph_store, \
               &self.v_routers, &self.v_links, false);";
    let mesh = "::sce_forge_runtime::graph::WorkingStore::lend(&mut self.sce_graph_store, \
                &self.v_routers, &self.v_links, true);";
    let from_origin = "let sce_root = &";
    let statements: [(&str, &str, &[&str]); 5] = [
        (
            "prune",
            "net",
            &[
                net,
                from_origin,
                "::sce_forge_runtime::graph::Ranked::new(&self.v_routers, &self.v_links, ",
                "sce_graph.breadth_first(::core::iter::once(sce_root));",
                "sce_graph.into_marks()",
                "self.v_dropped = ::sce_forge_runtime::graph::sweep(&mut self.v_routers, &mut \
                 self.v_links, sce_marked);",
            ],
        ),
        (
            "reach",
            "net",
            &[
                net,
                from_origin,
                "sce_graph.breadth_first(::core::iter::once(sce_root));",
                "sce_graph.write_reached(&mut self.v_seen);",
            ],
        ),
        (
            "breadth-first",
            "mesh",
            &[
                mesh,
                "sce_graph.breadth_first(::core::iter::once(sce_root));",
                "sce_graph.write_hops(&mut self.v_hops);",
                "sce_graph.write_parent(&mut self.v_up);",
                "sce_graph.write_first(&mut self.v_hop);",
                "sce_graph.write_via(&mut self.v_through);",
            ],
        ),
        (
            "shortest-paths",
            "net",
            &[
                net,
                "sce_graph.shortest_paths(::core::iter::once(sce_root));",
                "sce_graph.write_distance(&mut self.v_cost);",
            ],
        ),
        (
            "topological-order",
            "net",
            &[
                net,
                "sce_graph.topological_order();",
                "sce_graph.write_rank(&mut self.v_rank);",
                "sce_graph.write_cycle(&mut self.v_ring);",
            ],
        ),
    ];
    for (element, graph, held) in statements {
        let block = lowered(&code, element, graph);
        for fragment in held {
            assert!(
                block.contains(fragment),
                "no `{fragment}` in <sce:{element}>:\n{block}"
            );
        }
        for path in ["sce_failed", "'action_block", "error.execution", "?"] {
            assert!(
                !block.contains(path),
                "<sce:{element}> holds an error path, `{path}`:\n{block}"
            );
        }
    }
    // An order of every vertex names no root, and a graph of no weight is
    // searched with every arc weighing alike.
    let order = lowered(&code, "topological-order", "net");
    assert!(!order.contains("sce_root"), "{order}");
    let hops = lowered(&code, "breadth-first", "mesh");
    assert!(hops.contains("|_, _| 0"), "{hops}");
}

/// docs/adr/0165, D2: a set of vertices named as the roots is searched from
/// whole, and a statement that names no `removed` drops the count.
#[test]
fn a_set_of_roots_is_walked_where_the_machine_holds_it() {
    let code = generated(
        GRAPHS,
        r#"<sce:reach graph="net" roots="routers" reached="seen"/>
      <sce:prune graph="net" roots="seen"/>"#,
    );
    let reach = lowered(&code, "reach", "net");
    assert!(
        reach.contains("sce_graph.breadth_first(self.v_routers.iter());")
            && !reach.contains("sce_root"),
        "{reach}"
    );
    let prune = lowered(&code, "prune", "net");
    assert!(
        prune.contains("sce_graph.breadth_first(self.v_seen.iter());")
            && prune.contains(
                "let _ = ::sce_forge_runtime::graph::sweep(&mut self.v_routers, &mut self.v_links, \
                 sce_marked);"
            ),
        "{prune}"
    );
}

/// The comparison the tables of [`ordered_net`] name as their order
/// (docs/adr/0207, D2): the higher number first, the reverse of the one
/// comparison a graph numbers its vertices by.
const ID_AFTER: &str = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="algorithm" name="id_after">
  <sce:signature>
    <sce:param name="a" type="uint32"/>
    <sce:param name="b" type="uint32"/>
    <sce:return type="bool"/>
  </sce:signature>
  <sce:body>
    <sce:return expr="a &gt; b"/>
  </sce:body>
</scxml>"#;

/// A statechart whose graph is declared over tables that name an order: the
/// routers, the links, and the results `seen` and `hops` are walked the
/// higher number first (`IdAfter`), and `up` in the order of its puts.
/// Written in `dir` beside the comparison it imports.
fn ordered_net(dir: &Path) -> PathBuf {
    std::fs::write(dir.join("id_after.scxml"), ID_AFTER).expect("write the comparison");
    let path = dir.join("routes.scxml");
    let text = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" datamodel="sce-static" initial="open" name="routes">
  <sce:import kind="algorithm" src="id_after.scxml" as="IdAfter"/>
  <datamodel>
    <data id="routers" sce:type="set&lt;uint32, order:IdAfter&gt;[8]"/>
    <data id="links" sce:type="map&lt;uint32, uint32, order:IdAfter&gt;[16]"/>
    <data id="origin" sce:type="uint32" expr="1"/>
    <data id="seen" sce:type="set&lt;uint32, order:IdAfter&gt;[8]"/>
    <data id="hops" sce:type="map&lt;uint32, uint32, order:IdAfter&gt;[8]"/>
    <data id="up" sce:type="map&lt;uint32, uint32&gt;[8]"/>
    <data id="dropped" sce:type="uint32" expr="0"/>
  </datamodel>
  <sce:graph id="net" nodes="routers" edges="links" tail="key" head="row"/>
  <state id="open">
    <transition event="topology.changed" type="internal">
      <sce:prune graph="net" roots="origin" removed="dropped"/>
      <sce:reach graph="net" roots="origin" reached="seen"/>
      <sce:breadth-first graph="net" roots="seen" hops="hops" parent="up"/>
    </transition>
  </state>
</scxml>"#;
    std::fs::write(&path, text).expect("write the statechart");
    path
}

/// docs/adr/0165, "A table or a result whose type names its order", with
/// docs/adr/0207, D1: a graph declared over a map and a set whose types name
/// a comparison is judged as one over tables of the put order, and Rust
/// generates it over the machine's own tables, held in the types of that
/// order: each statement reads, writes and prunes them where the machine
/// holds them, and names no order, the runtime's adapter taking a table of
/// any. Red if the judge refuses a table or a result for the order its type
/// names, or if a statement reads one through anything but the field that
/// holds it.
#[test]
fn a_graph_over_tables_that_name_their_order_is_generated_over_those_tables() {
    let dir = tempfile::tempdir().expect("a scratch directory");
    let path = ordered_net(dir.path());
    let (ok, printed, code) = rust_of(&path);
    assert!(
        ok,
        "a graph over tables that name their order is judged and generated:\n{printed}"
    );
    for held in [
        "pub struct RoutesIdAfterOrder;",
        "impl ::sce_rust_runtime::MapOrder<u32> for RoutesIdAfterOrder {",
        "v_routers: ::sce_rust_runtime::BoundedSet<u32, 8, SceStorage, RoutesIdAfterOrder>,",
        "v_links: ::sce_rust_runtime::BoundedMap<u32, u32, 16, SceStorage, RoutesIdAfterOrder>,",
        "v_seen: ::sce_rust_runtime::BoundedSet<u32, 8, SceStorage, RoutesIdAfterOrder>,",
        "v_hops: ::sce_rust_runtime::BoundedMap<u32, u32, 8, SceStorage, RoutesIdAfterOrder>,",
        "v_up: ::sce_rust_runtime::BoundedMap<u32, u32, 8, SceStorage>,",
    ] {
        assert!(
            code.contains(held),
            "no `{held}` in the generated Rust:\n{code}"
        );
    }
    let lent = "::sce_forge_runtime::graph::WorkingStore::lend(&mut self.sce_graph_store, \
                &self.v_routers, &self.v_links, false);";
    let statements: [(&str, &[&str]); 3] = [
        (
            "prune",
            &[
                lent,
                "::sce_forge_runtime::graph::Ranked::new(&self.v_routers, &self.v_links, ",
                "self.v_dropped = ::sce_forge_runtime::graph::sweep(&mut self.v_routers, &mut \
                 self.v_links, sce_marked);",
            ],
        ),
        (
            "reach",
            &[
                lent,
                "::sce_forge_runtime::graph::Ranked::new(&self.v_routers, &self.v_links, ",
                "sce_graph.write_reached(&mut self.v_seen);",
            ],
        ),
        (
            "breadth-first",
            &[
                lent,
                "sce_graph.breadth_first(self.v_seen.iter());",
                "sce_graph.write_hops(&mut self.v_hops);",
                "sce_graph.write_parent(&mut self.v_up);",
            ],
        ),
    ];
    for (element, held) in statements {
        let block = lowered(&code, element, "net");
        for fragment in held {
            assert!(
                block.contains(fragment),
                "no `{fragment}` in <sce:{element}>:\n{block}"
            );
        }
        for named in ["RoutesIdAfterOrder", "PutOrder"] {
            assert!(
                !block.contains(named),
                "<sce:{element}> names the order of a table, `{named}`:\n{block}"
            );
        }
    }
}

/// docs/adr/0165, D6: a document that declares no graph keeps no working
/// storage.
#[test]
fn a_document_without_a_graph_keeps_no_working_storage() {
    let code = generated("", r#"<assign location="origin" expr="2"/>"#);
    assert!(!code.contains("sce_graph_store"), "{code}");
    assert!(!code.contains("sce_forge_runtime::graph"), "{code}");
}

/// docs/adr/0165, D3, with docs/adr/0133, D2: a statement over a graph raises
/// nothing, so the internal queue's bound is the one the document has without
/// it, in a document that names `error.execution`, where a statement that
/// could fail would count one more event.
#[test]
fn a_statement_leaves_the_internal_queue_bound_unchanged() {
    let bound = |statements: &str| {
        let text = document("sce-static", TABLES, GRAPHS, statements).replace(
            r#"<state id="open">"#,
            r#"<state id="open">
    <transition event="error.execution" type="internal"/>
    <transition event="again" type="internal"/>"#,
        );
        let model = SCXMLParser::new()
            .parse_string(&text, "routes")
            .unwrap_or_else(|e| panic!("the document parses: {:?}", e.error));
        InternalQueueBound::of(&model)
    };
    let raise = r#"<raise event="again"/>"#;
    let without = bound(raise);
    assert!(
        without.depth().is_some_and(|depth| depth > 0),
        "the document's own raise is counted: {without:?}"
    );
    assert_eq!(bound(&format!("{raise}\n      {STATEMENTS}")), without);
}

/// docs/adr/0165, D3, with docs/adr/0108, D6 item 3: a statement is a writer
/// of every result it names, and a prune of its graph's two tables, so a
/// `<foreach>` over a map a statement in its body writes walks a copy of the
/// map, and one whose body's statement writes another walks the map itself.
#[test]
fn a_foreach_over_a_map_a_statement_in_its_body_writes_copies_the_map() {
    let over = |map: &str, statement: &str| {
        generated(
            GRAPHS,
            &format!("<foreach array=\"{map}\" item=\"r\">\n        {statement}\n      </foreach>"),
        )
    };
    let result = over(
        "seen",
        r#"<sce:reach graph="net" roots="r" reached="seen"/>"#,
    );
    assert!(
        result.contains("let sce_walk_0 = self.v_seen.clone();"),
        "the loop whose statement writes `seen` walks no copy of it:\n{result}"
    );
    let pruned = over("routers", r#"<sce:prune graph="net" roots="r"/>"#);
    assert!(
        pruned.contains("let sce_walk_0 = self.v_routers.clone();"),
        "the loop whose statement prunes `routers` walks no copy of it:\n{pruned}"
    );
    let another = over(
        "routers",
        r#"<sce:reach graph="net" roots="r" reached="seen"/>"#,
    );
    assert!(
        !another.contains("sce_walk_"),
        "a loop copies a map no statement in its body writes:\n{another}"
    );
}

/// docs/adr/0165, D3, and docs/adr/0151, D9: a statement over a graph writes
/// its result whole and gives the circuit of a view over that result the
/// change of no entry, so the block it lowers to is followed by the statement
/// that builds the view again, before the statement after it reads the view.
/// Red if a statement over a graph is no writer of its results where the
/// views a machine holds are kept.
#[test]
fn a_view_over_a_result_is_built_again_after_the_statement_that_writes_it() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/graph_machine/router_nearest.scxml");
    let (ok, printed, code) = rust_of(&path);
    assert!(
        ok,
        "Rust generates the machine that holds the view:\n{printed}"
    );
    assert!(
        code.contains("let _ = self.sce_view_nearest.costs(key, None, Some(value));"),
        "the view is built from every entry of the result:\n{code}"
    );
    let block = lowered(&code, "shortest-paths", "net");
    let after = code
        .split_once(block)
        .expect("the block is a part of the code")
        .1;
    assert_eq!(
        after.lines().map(str::trim).find(|line| !line.is_empty()),
        Some("self.sce_rebuild_view_nearest();"),
        "the view is built again right after the statement:\n{code}"
    );
}

/// The committed machine of the router's table is generated for Rust whole:
/// graphs over records, a root read from an event's payload, a tree per root
/// in a `<foreach>`, an order's outcome and a map of parents pruned as one
/// table.
#[test]
fn the_router_fixture_is_generated_for_rust() {
    let (ok, printed, code) = rust_of(&router_fixture());
    assert!(ok, "Rust generates the router's table:\n{printed}");
    for held in [
        "::Store<8, 16, 32>,",
        "::sce_forge_runtime::graph::sweep_one_table(&mut self.v_parents, sce_marked);",
        "sce_graph.shortest_paths(::core::iter::once(sce_root));",
        "sce_graph.write_cycle(&mut self.v_ring);",
        "self.v_order = if sce_graph.acyclic() {",
    ] {
        assert!(
            code.contains(held),
            "no `{held}` in the generated Rust:\n{code}"
        );
    }
}

/// docs/adr/0165, D9: no model of a document that holds a graph is written
/// yet. The model holds no map and no set (docs/adr/0156, D17), the tables a
/// graph is declared over, and a statement over one is an element of
/// executable content with no translation, which the model refuses by its
/// name: never a model of the part of the document it can write. Red if a
/// statement over a graph is passed over where a block is translated.
#[test]
fn the_formal_model_refuses_each_statement_over_a_graph_by_name() {
    use sce_build::formal::document_model;

    let path = router_fixture();
    let model = document_model::read_document(
        path.to_str().expect("a utf-8 path"),
        document_model::Reading::default(),
    )
    .unwrap_or_else(|e| panic!("the router's table reads: {:?}", e.error));
    let refused = document_model::write(&model, "router_table.scxml", Default::default())
        .expect_err("a document that holds a graph has no model yet")
        .to_string();
    for search in Search::ALL {
        let named = format!("<{}>, which has no translation", search.action_type());
        assert!(
            refused.contains(&named),
            "the model names {}:\n{refused}",
            search.written()
        );
    }
}
