// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! A graph an algorithm's body declares over its own bounded tables, and the
//! statements that search it (docs/adr/0165, the amendment of 2026-12-22):
//! read and judged as a machine's are, by the same rules; lowered by the one
//! Rust spelling a machine's statement has, over working storage the
//! statement holds for itself; refused by name on every lane that lowers no
//! graph, and in the Interpreter's lowering; and costed by the library's term
//! over the bounds of the graph's tables, so the cost moves with the limit a
//! table's bound names.
//!
//! The lanes are read from the registry
//! (`sce_build::forge::codegen_matrix::GRAPH_BACKENDS`), never restated.

use std::path::{Path, PathBuf};
use std::process::Command;

use sce_build::forge::codegen_matrix::{ships_in_part, template_ships, GRAPH_BACKENDS};
use sce_build::forge::cost_term::{document_cost, ImportCost};
use sce_build::forge::error::{ForgeError, GenerateError};
use sce_build::forge::model::{ForgeDocument, ForgeKind};
use sce_build::forge::parser::parse_forge_with_imports;
use sce_build::generator::Language;
use sce_build::limits::Limits;
use sce_build::DocumentLabel;

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("sce-build has a parent")
        .to_path_buf()
}

/// The algorithm the cross-backend harness holds to its numerical reference:
/// who is above whom over reporting lines.
fn reports_above() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/static_datamodel/algorithm_reports_above.scxml")
}

/// An algorithm `reach_up` lent `people` and `lines`, both of the bounds
/// `lines_bound` and `people_bound` write, whose body is `body` and which
/// answers whether `up`, the set it searches into, holds the person 1.
fn algorithm(people_bound: &str, lines_bound: &str, body: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="algorithm" name="reach_up" version="1.0">
  <sce:signature>
    <sce:param name="people" type="set&lt;uint32&gt;[{people_bound}]"/>
    <sce:param name="lines" type="map&lt;uint32, uint32&gt;[{lines_bound}]"/>
    <sce:param name="below" type="uint32"/>
    <sce:return type="bool"/>
  </sce:signature>
  <sce:body>
    <sce:var name="up" type="set&lt;uint32&gt;[{people_bound}]"/>
{body}
    <sce:return expr="has(up, 1)"/>
  </sce:body>
</scxml>
"#
    )
}

/// The graph and the reach every accepted body here holds.
const REACH: &str = r#"    <sce:graph id="reporting" nodes="people" edges="lines" tail="key" head="row"/>
    <sce:reach graph="reporting" roots="below" reached="up"/>"#;

/// `document` written as `reach_up.scxml` in `dir`: its path.
fn written(dir: &Path, document: &str) -> PathBuf {
    let path = dir.join("reach_up.scxml");
    std::fs::write(&path, document).expect("write the algorithm");
    path
}

/// `sce-codegen --error-format=json <args> <path>`: whether it passed, and
/// what it printed.
fn run(args: &[&str], path: &Path) -> (bool, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_sce-codegen"))
        .arg("--workspace-root")
        .arg(repo_root())
        .arg("--error-format=json")
        .args(args)
        .arg(path)
        .output()
        .expect("invoke sce-codegen");
    (
        out.status.success(),
        String::from_utf8_lossy(&out.stderr).into_owned() + &String::from_utf8_lossy(&out.stdout),
    )
}

/// What `generate` for `language` writes of the document at `path` into
/// `out_dir`: whether it passed, and what it printed.
fn generate(language: Language, path: &Path, out_dir: &Path) -> (bool, String) {
    let out_dir = out_dir.to_str().expect("a utf-8 path");
    let mut args = vec!["generate", "-l", language.canonical_name(), "-o", out_dir];
    if language == Language::Go {
        args.extend(["--go-module-prefix", "example.test/generated"]);
    }
    run(&args, path)
}

/// Every lane that writes an algorithm, whole or in part, and lowers no
/// graph.
fn unlowered() -> impl Iterator<Item = Language> {
    Language::ALL.iter().copied().filter(|language| {
        !GRAPH_BACKENDS.contains(language)
            && (template_ships(ForgeKind::Algorithm, *language)
                || ships_in_part(ForgeKind::Algorithm, *language))
    })
}

/// The Rust `generate` writes for the reporting-lines fixture carries the
/// statement as a machine's is spelled, over working storage the block holds
/// for itself, made for the bounds the tables state: 16 people, 8 lines and
/// as many arcs. Turns red if the lowering of a statement in an algorithm
/// (`lower_rust_graph_search`) stops calling the shared spelling
/// (`rust_graph_statement`), sizes the storage by anything but the tables'
/// bounds, or reads a lent table through anything but its reference.
#[test]
fn rust_lowers_the_reach_by_the_spelling_a_machines_statement_has() {
    let out_dir = tempfile::tempdir().expect("an output directory");
    let (ok, printed) = generate(Language::Rust, &reports_above(), out_dir.path());
    assert!(ok, "Rust generates the algorithm:\n{printed}");
    let mut code = String::new();
    for entry in std::fs::read_dir(out_dir.path()).expect("read the output") {
        let file = entry.expect("an output file").path();
        if file.extension().is_some_and(|ext| ext == "rs") {
            code.push_str(&std::fs::read_to_string(&file).expect("read a generated file"));
        }
    }
    for held in [
        "let mut sce_graph_store = ::sce_forge_runtime::graph::GraphStore::<16, 8, 8>::new();",
        "let sce_scratch = ::sce_forge_runtime::graph::WorkingStore::lend(&mut sce_graph_store, ",
        ", lines, false);",
        "let mut sce_graph = ::sce_forge_runtime::graph::Ranked::new(",
        "sce_graph.breadth_first(::core::iter::once(sce_root));",
        "sce_graph.write_reached(&mut ",
    ] {
        assert!(code.contains(held), "the Rust holds `{held}`:\n{code}");
    }
}

/// docs/adr/0165, D7: every lane that writes an algorithm and lowers no graph
/// refuses one whose body searches a graph, by the statement's name, after
/// `check` accepted it. Turns red if `algorithm_unlowered` stops being asked
/// where a lane renders an algorithm, or is asked after a refusal of the maps
/// the graph reads.
#[test]
fn every_lane_that_lowers_no_graph_refuses_the_algorithm_by_the_statements_name() {
    let dir = tempfile::tempdir().expect("a scratch directory");
    let path = written(dir.path(), &algorithm("16", "8", REACH));
    let (ok, out) = run(&["check"], &path);
    assert!(ok, "check accepts the algorithm's graph:\n{out}");
    for language in unlowered() {
        let lane = language.canonical_name();
        let out_dir = tempfile::tempdir().expect("an output directory");
        let (ok, out) = generate(language, &path, out_dir.path());
        assert!(!ok, "{lane} lowers no graph yet:\n{out}");
        assert!(
            out.contains("generate/unsupported-feature")
                && out.contains("<sce:reach graph=")
                && out.contains(", a statement over a graph, ")
                && out.contains(&format!("has no {lane} lowering yet"))
                && out.contains("(docs/adr/0165, D7)"),
            "{lane} refuses the statement by name:\n{out}"
        );
    }
}

/// The Interpreter's lowering of an algorithm refuses a statement over a
/// graph as a backend does, under the name of the data model it lowers to.
/// Turns red if the Interpreter's judge of an algorithm stops asking
/// `algorithm_unlowered`.
#[test]
fn the_interpreters_lowering_refuses_the_algorithms_graph_by_name() {
    let dir = tempfile::tempdir().expect("a scratch directory");
    let path = written(dir.path(), &algorithm("16", "8", REACH));
    let refusal =
        sce_build::forge::static_js::lower_algorithm_document(path.to_str().expect("a utf-8 path"))
            .expect_err("the Interpreter's lowering lowers no graph");
    match refusal.error {
        ForgeError::Generate(refused) => match *refused {
            GenerateError::UnsupportedFeature { detail, .. } => assert!(
                detail.starts_with(
                    "<sce:reach graph=\"reporting\">, a statement over a graph, \
                     has no ecmascript lowering yet"
                ) && detail.ends_with("(docs/adr/0165, D7)"),
                "{detail}"
            ),
            other => panic!("refused as something other than a feature: {other:?}"),
        },
        other => panic!("refused by something other than the lowering: {other:?}"),
    }
}

/// The record `sce-codegen check` refuses the document at `path` with.
fn refused_record(path: &Path) -> serde_json::Value {
    let (ok, out) = run(&["check"], path);
    assert!(!ok, "check refuses the document:\n{out}");
    out.lines()
        .filter_map(|line| serde_json::from_str::<serde_json::Value>(line).ok())
        .find(|record| record.get("code").is_some())
        .unwrap_or_else(|| panic!("a diagnostic record:\n{out}"))
}

/// A rule of a graph in an algorithm is refused at the attribute that breaks
/// it, written on a row of its own: a table that is no map or set
/// (`nodes`), and a result that is a parameter (`reached`). Turns red if the
/// judge places a refusal at the element or at `<sce:body>` rather than at
/// the attribute's spelling (`algorithm_graph::placed`).
#[test]
fn a_graph_rule_of_an_algorithm_is_refused_at_the_attribute_that_breaks_it() {
    for (code, attribute, body) in [
        (
            "graph/table-not-map",
            r#"nodes="below""#,
            r#"    <sce:graph id="reporting" edges="lines" tail="key" head="row"
               nodes="below"/>
    <sce:reach graph="reporting" roots="below" reached="up"/>"#,
        ),
        (
            "graph/result-target",
            r#"reached="people""#,
            r#"    <sce:graph id="reporting" nodes="people" edges="lines" tail="key" head="row"/>
    <sce:reach graph="reporting" roots="below"
               reached="people"/>"#,
        ),
    ] {
        let dir = tempfile::tempdir().expect("a scratch directory");
        let document = algorithm("16", "8", body);
        let path = written(dir.path(), &document);
        let record = refused_record(&path);
        assert_eq!(record["code"], code, "{record}");
        let (row, line) = document
            .lines()
            .enumerate()
            .find(|(_, line)| line.contains(attribute))
            .expect("the attribute is written");
        assert_eq!(
            record["location"]["line"],
            serde_json::json!(row + 1),
            "{code}: placed on the row of `{attribute}`: {record}"
        );
        let from = line.find(attribute).expect("the attribute is on its row") + 1;
        let col = record["location"]["col"]
            .as_u64()
            .unwrap_or_else(|| panic!("{code}: a column: {record}")) as usize;
        assert!(
            (from..from + attribute.len()).contains(&col),
            "{code}: placed inside `{attribute}` (columns {from} to {}): {record}",
            from + attribute.len() - 1
        );
    }
}

const LABEL: DocumentLabel<'static> = DocumentLabel {
    identifier: "reach_up",
    diagnostic_label: "reach_up.scxml",
};

/// The cost term of the algorithm `text`, and its value at the build.
fn cost_of(text: &str) -> (String, Option<u128>) {
    let parsed = parse_forge_with_imports(text, LABEL)
        .unwrap_or_else(|e| panic!("the algorithm parses: {e:?}\n{text}"))
        .expect("a forge document");
    assert!(matches!(parsed.document, ForgeDocument::Algorithm(_)));
    match document_cost(&parsed.document, &parsed.imports, Path::new(".")) {
        Some(ImportCost::Algorithm(cost)) => (cost.term.to_string(), cost.term.at_build()),
        other => panic!("an algorithm has a cost: {other:?}"),
    }
}

/// docs/adr/0169, D2.5, and docs/adr/0165, the amendment of 2026-12-22: the
/// search is costed by the library's term over the lengths of the graph's
/// tables, `|lines|` among them, read at the bound each parameter states,
/// so its value moves with the number a build gives the limit the lines'
/// bound names. Turns red if the cost term reads a statement over a graph as
/// no work (`Analysis::own`'s `GraphSearch` arm) or reads its tables'
/// lengths as anything but terms of them (`Analysis::graph_search`).
#[test]
fn the_cost_of_a_search_moves_with_the_limit_of_its_tables_bound() {
    let text = algorithm("16", "reporting_lines=8", REACH);
    let at = |limits: &Limits| {
        let _scope = sce_build::limits::scope(limits);
        cost_of(&text)
    };
    let (term, at_eight) = at(&Limits::none());
    assert!(
        term.contains("|lines|") && term.contains("|people|"),
        "the term reads the length of each table: {term}"
    );
    let at_eight = at_eight.expect("a value at the build");
    let (_, at_sixty_four) = at(&Limits::parse(["reporting_lines=64"]).expect("a limit"));
    let at_sixty_four = at_sixty_four.expect("a value at the build");
    // Eight times the lines, each read and ranked once at least.
    assert!(
        at_sixty_four > at_eight + 56,
        "the cost moves with the limit: {at_eight} at 8, {at_sixty_four} at 64 ({term})"
    );
    // The same algorithm without the graph and its search costs less.
    let (_, without) = {
        let _scope = sce_build::limits::scope(&Limits::none());
        cost_of(&algorithm("16", "reporting_lines=8", ""))
    };
    assert!(
        without.expect("a value at the build") < at_eight,
        "a search costs more than nothing"
    );
}
