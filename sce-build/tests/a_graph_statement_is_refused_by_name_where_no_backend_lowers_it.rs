// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! A backend that lowers no graph refuses a document that holds one by the
//! element's name (docs/adr/0165, D7): by the first statement over a graph the
//! document holds, or by the first graph it declares where it holds no
//! statement. The refusal is a lane's, `generate/unsupported-feature`, raised
//! where the lane begins to render the document and after the document was
//! judged as it is on every lane, so `check` accepts what each such lane
//! refuses. The Interpreter's lowering refuses the same way, by its own name.
//!
//! The lanes are read from the registry
//! (`sce_build::forge::codegen_matrix::GRAPH_BACKENDS`), never restated: a
//! lane that begins to lower a graph leaves the refusals here in the commit
//! that adds it to the list.

use std::path::{Path, PathBuf};
use std::process::Command;

use sce_build::forge::codegen_matrix::GRAPH_BACKENDS;
use sce_build::forge::error::{ForgeError, GenerateError};
use sce_build::generator::Language;

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("sce-build has a parent")
        .to_path_buf()
}

/// The graph every document here declares: the links of a set of routers,
/// each from its key to its value.
const GRAPH: &str = r#"<sce:graph id="net" nodes="routers" edges="links" tail="key" head="row"/>"#;

/// A statement over the graph, after an assignment that is none.
const STATEMENT: &str = r#"<assign location="origin" expr="2"/>
      <sce:reach graph="net" roots="origin" reached="seen"/>"#;

/// A `datamodel="sce-static"` statechart whose root carries `graphs` and
/// whose one transition runs `statements`.
fn document(graphs: &str, statements: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" datamodel="sce-static" initial="open" name="routes">
  <datamodel>
    <data id="routers" sce:type="set&lt;uint32&gt;[8]"/>
    <data id="links" sce:type="map&lt;uint32, uint32&gt;[16]"/>
    <data id="origin" sce:type="uint32" expr="1"/>
    <data id="seen" sce:type="set&lt;uint32&gt;[8]"/>
  </datamodel>
  {graphs}
  <state id="open">
    <transition event="topology.changed" type="internal">
      {statements}
    </transition>
  </state>
</scxml>
"#
    )
}

/// `document` written as `routes.scxml` in `dir`: its path.
fn written(dir: &Path, document: &str) -> PathBuf {
    let path = dir.join("routes.scxml");
    std::fs::write(&path, document).expect("write the statechart");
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

/// What `generate` for `language` prints of the document at `path`, which
/// it must refuse.
fn refused_by(language: Language, path: &Path) -> String {
    let lane = language.canonical_name();
    let out_dir = tempfile::tempdir().expect("an output directory");
    let out_dir = out_dir.path().to_str().expect("a utf-8 path").to_string();
    let mut args = vec!["generate", "-l", lane, "-o", out_dir.as_str()];
    if language == Language::Go {
        args.extend(["--go-module-prefix", "example.test/generated"]);
    }
    let (ok, out) = run(&args, path);
    assert!(!ok, "{lane} lowers no graph yet:\n{out}");
    out
}

/// The lanes that lower no graph.
fn unlowered() -> impl Iterator<Item = Language> {
    Language::ALL
        .iter()
        .copied()
        .filter(|language| !GRAPH_BACKENDS.contains(language))
}

/// What the Interpreter's lowering refuses the document at `path` with.
fn interpreter_refusal(path: &Path) -> String {
    let refusal =
        sce_build::forge::static_js::lower_file(path.to_str().expect("a utf-8 path"), Vec::new())
            .expect_err("the Interpreter's lowering lowers no graph");
    match refusal.error {
        ForgeError::Generate(refused) => match *refused {
            GenerateError::UnsupportedFeature { detail, .. } => detail,
            other => panic!("refused as something other than a feature: {other:?}"),
        },
        other => panic!("refused by something other than the lowering: {other:?}"),
    }
}

#[test]
fn every_lane_that_lowers_no_graph_refuses_a_statement_over_one_by_name() {
    let dir = tempfile::tempdir().expect("a scratch directory");
    let path = written(dir.path(), &document(GRAPH, STATEMENT));
    let (ok, out) = run(&["check"], &path);
    assert!(ok, "check accepts the statement over a graph:\n{out}");
    for language in unlowered() {
        let lane = language.canonical_name();
        let out = refused_by(language, &path);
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

#[test]
fn every_lane_that_lowers_no_graph_refuses_a_graph_no_statement_reads_by_name() {
    let dir = tempfile::tempdir().expect("a scratch directory");
    let path = written(dir.path(), &document(GRAPH, ""));
    let (ok, out) = run(&["check"], &path);
    assert!(ok, "check accepts the graph no statement reads:\n{out}");
    for language in unlowered() {
        let lane = language.canonical_name();
        let out = refused_by(language, &path);
        assert!(
            out.contains("generate/unsupported-feature")
                && out.contains("<sce:graph id=")
                && !out.contains(", a statement over a graph, ")
                && out.contains(&format!("has no {lane} lowering yet"))
                && out.contains("(docs/adr/0165, D7)"),
            "{lane} refuses the graph by name:\n{out}"
        );
    }
}

/// The Interpreter runs the document its lowering writes, and the lowering
/// writes no graph: it refuses the statement, and the graph no statement
/// reads, as a backend does, under the name of the data model it lowers to.
#[test]
fn the_interpreters_lowering_refuses_a_graph_by_name() {
    let dir = tempfile::tempdir().expect("a scratch directory");
    let path = written(dir.path(), &document(GRAPH, STATEMENT));
    assert_eq!(
        interpreter_refusal(&path),
        format!(
            "<sce:reach graph=\"net\">, a statement over a graph, has no ecmascript lowering \
             yet: {} (docs/adr/0165, D7)",
            served()
        )
    );

    let dir = tempfile::tempdir().expect("a scratch directory");
    let path = written(dir.path(), &document(GRAPH, ""));
    assert_eq!(
        interpreter_refusal(&path),
        format!(
            "<sce:graph id=\"net\"> has no ecmascript lowering yet: {} (docs/adr/0165, D7)",
            served()
        )
    );
}

/// Which backends lower a graph, as a refusal says it.
fn served() -> String {
    if GRAPH_BACKENDS.is_empty() {
        return "no backend lowers a graph".to_string();
    }
    let lanes: Vec<&str> = GRAPH_BACKENDS
        .iter()
        .map(|language| language.canonical_name())
        .collect();
    format!("a graph is lowered for {}", lanes.join(", "))
}

/// A document that holds neither a graph nor a statement over one is refused
/// by no lane for one: the refusal is of the element, not of the data model.
#[test]
fn a_document_without_a_graph_is_refused_by_no_lane_for_one() {
    let dir = tempfile::tempdir().expect("a scratch directory");
    let path = written(
        dir.path(),
        &document("", r#"<assign location="origin" expr="2"/>"#),
    );
    for &language in Language::ALL {
        let lane = language.canonical_name();
        let out_dir = tempfile::tempdir().expect("an output directory");
        let out_dir = out_dir.path().to_str().expect("a utf-8 path").to_string();
        let mut args = vec!["generate", "-l", lane, "-o", out_dir.as_str()];
        if language == Language::Go {
            args.extend(["--go-module-prefix", "example.test/generated"]);
        }
        let (_, out) = run(&args, &path);
        assert!(
            !out.contains("(docs/adr/0165, D7)"),
            "{lane} names a graph the document does not hold:\n{out}"
        );
    }
    let lowered =
        sce_build::forge::static_js::lower_file(path.to_str().expect("a utf-8 path"), Vec::new());
    if let Err(refusal) = &lowered {
        assert!(
            !format!("{:?}", refusal.error).contains("(docs/adr/0165, D7)"),
            "the Interpreter's lowering names a graph the document does not hold: {:?}",
            refusal.error
        );
    }
}
