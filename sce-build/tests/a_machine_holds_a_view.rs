// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// A machine that holds a view (docs/adr/0151, D9): a `sce-static` statechart's
// `<data id sce:view="Alias">` holds the value of the view it imports under `Alias`
// over the map and set variables its `<sce:bind>` children name. Its bindings are
// judged where the document is read (`view/binding-mismatch`), nothing else writes
// it (`view/assigned`), the Rust lane keeps it by the view's circuit and every
// other lane refuses it by name (`view/backend-unsupported`), and the formal model
// refuses it as a construct it writes no translation of yet.
//
// The machine is `sce-build/tests/fixtures/view_machine/held_board.scxml`; each case
// that is refused is that document with one thing changed, beside the documents it
// imports. backends/rust/scenarios/tests/view.rs runs the Rust machine.

use std::path::{Path, PathBuf};
use std::process::Command;

use sce_build::forge::standard_host::HostLane;
use sce_build::formal::{document_model, self_composed};
use sce_build::generator::Language;
use tempfile::tempdir;

fn sce_codegen_bin() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_sce-codegen"))
}

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("sce-build has a parent")
        .to_path_buf()
}

fn fixtures() -> PathBuf {
    repo_root().join("sce-build/tests/fixtures/view_machine")
}

/// The documents `held_board.scxml` imports, written beside each case.
const IMPORTED: [&str; 5] = [
    "held_task.scxml",
    "held_task_due.scxml",
    "held_task_put.scxml",
    "held_task_removed.scxml",
    "first_due.scxml",
];

/// The machine as the fixture writes it.
fn board() -> String {
    std::fs::read_to_string(fixtures().join("held_board.scxml")).expect("the fixture reads")
}

/// The machine with `from` written `to`, which it holds once.
fn changed(from: &str, to: &str) -> String {
    let text = board();
    assert_eq!(
        text.matches(from).count(),
        1,
        "the fixture holds `{from}` once"
    );
    text.replace(from, to)
}

/// The binding of `board` as the fixture writes it.
const BINDING: &str = r#"    <data id="board" sce:view="FirstDue">
      <sce:bind table="tasks" expr="tasks"/>
    </data>"#;

/// Run `sce-codegen <args...> held_board.scxml` with JSON diagnostics, `doc` written
/// beside the documents it imports, and return `(exit_ok, output, every file the run
/// wrote under `-o`, joined)`. `out` asks for `-o` to a directory of the run's own.
fn run(args: &[&str], out: bool, doc: &str) -> (bool, String, String) {
    run_beside(args, out, doc, &[])
}

/// [`run`], with the documents `beside`, each a file's name and its text, in place
/// of those the machine imports under the same name.
fn run_beside(
    args: &[&str],
    out: bool,
    doc: &str,
    beside: &[(&str, String)],
) -> (bool, String, String) {
    let dir = tempdir().expect("tempdir");
    for name in IMPORTED {
        std::fs::copy(fixtures().join(name), dir.path().join(name)).expect("copy an import");
    }
    for (name, text) in beside {
        std::fs::write(dir.path().join(name), text).expect("write an import");
    }
    let path = dir.path().join("held_board.scxml");
    std::fs::write(&path, doc).expect("write the machine");
    let out_dir = dir.path().join("out");
    std::fs::create_dir_all(&out_dir).expect("out dir");
    let mut command = Command::new(sce_codegen_bin());
    command
        .arg("--workspace-root")
        .arg(repo_root())
        .arg("--error-format=json")
        .args(args);
    if out {
        command.arg("-o").arg(&out_dir);
    }
    let output = command.arg(&path).output().expect("invoke sce-codegen");
    let mut written = String::new();
    for entry in std::fs::read_dir(&out_dir).expect("read out").flatten() {
        if let Ok(text) = std::fs::read_to_string(entry.path()) {
            written.push_str(&text);
        }
    }
    (
        output.status.success(),
        String::from_utf8_lossy(&output.stderr).into_owned()
            + &String::from_utf8_lossy(&output.stdout),
        written,
    )
}

/// docs/adr/0151, D9: the machine as the fixture writes it is judged whole, and its
/// value reads as a record of `rows` and `total`. Red if the variable is refused,
/// or its value is not a record an expression reads.
#[test]
fn a_view_bound_to_its_tables_is_read_as_a_record() {
    let (ok, out, _) = run(&["check"], false, &board());
    assert!(ok, "the judge takes a view bound to its one table:\n{out}");
}

/// docs/adr/0151, D9: each binding that does not cover the view's tables, once each,
/// with a variable of the type the view declares, is `view/binding-mismatch`, naming
/// what is wrong with it. Red if any check of the binding is dropped.
#[test]
fn a_binding_that_does_not_cover_the_tables_is_refused_by_name() {
    let unbound = r#"    <data id="board" sce:view="FirstDue"/>"#;
    let twice = r#"    <data id="board" sce:view="FirstDue">
      <sce:bind table="tasks" expr="tasks"/>
      <sce:bind table="tasks" expr="tasks"/>
    </data>"#;
    let no_table = r#"    <data id="board" sce:view="FirstDue">
      <sce:bind table="tasks" expr="tasks"/>
      <sce:bind table="projects" expr="tasks"/>
    </data>"#;
    let follows = r#"    <data id="board" sce:view="FirstDue">
      <sce:bind table="tasks" expr="tasks" follows="journal"/>
    </data>"#;
    let not_a_view = r#"    <data id="board" sce:view="Task">
      <sce:bind table="tasks" expr="tasks"/>
    </data>"#;
    let nothing = r#"    <data id="board" sce:view="Board">
      <sce:bind table="tasks" expr="tasks"/>
    </data>"#;
    let cases = [
        (changed(BINDING, unbound), "is bound to no variable"),
        (changed(BINDING, twice), "is bound twice"),
        (
            changed(BINDING, no_table),
            "is declared by no view the variable holds or reads",
        ),
        (changed(BINDING, follows), "follows 'journal'"),
        (changed(BINDING, not_a_view), "which is no view"),
        (
            changed(BINDING, nothing),
            "the document imports nothing under 'Board'",
        ),
        (
            changed(
                r#"<data id="tasks" sce:type="map&lt;uint64, record:Task&gt;[tasks_max=16]"/>"#,
                r#"<data id="tasks" sce:type="map&lt;uint32, record:Task&gt;[tasks_max=16]"/>"#,
            ),
            "a table is bound to a variable of its type",
        ),
        (
            changed(
                r#"  <sce:import kind="event-schema" src="held_task_due.scxml" as="TaskDue"/>
"#,
                "",
            ),
            "which the statechart imports under no alias",
        ),
    ];
    for (doc, said) in cases {
        let (ok, out, _) = run(&["check"], false, &doc);
        assert!(
            !ok && out.contains("\"code\":\"view/binding-mismatch\"") && out.contains(said),
            "refused as view/binding-mismatch with `{said}`:\n{out}"
        );
    }
}

/// docs/adr/0151, D9: a variable that holds a view is written by nothing but its
/// view, so an `<assign>` to it or to a part of it is `view/assigned`, naming where
/// it stands. Red if the walk over the document's content is dropped.
#[test]
fn a_view_held_is_written_by_nothing_else() {
    let doc = changed(
        r#"      <sce:remove target="tasks" key="_event.data.key"/>"#,
        r#"      <sce:remove target="tasks" key="_event.data.key"/>
      <assign location="board.total" expr="0"/>"#,
    );
    let (ok, out, _) = run(&["check"], false, &doc);
    assert!(
        !ok && out.contains("\"code\":\"view/assigned\"")
            && out.contains("the transition of state 'open' on 'task.removed'"),
        "refused as view/assigned where it stands:\n{out}"
    );
}

/// docs/adr/0151, D9: a `<data sce:view>` is the view's value and nothing else, so an
/// initial value, a stated type or a value read from elsewhere is refused on it.
/// Red if the rule of the variable is dropped.
#[test]
fn a_view_held_states_nothing_but_its_view() {
    for written in [
        r#"<data id="board" sce:view="FirstDue" expr="0">"#,
        r#"<data id="board" sce:view="FirstDue" sce:type="uint8">"#,
        r#"<data id="board" sce:view="FirstDue" sce:direction="in">"#,
    ] {
        let doc = changed(r#"<data id="board" sce:view="FirstDue">"#, written);
        let (ok, out, _) = run(&["check"], false, &doc);
        assert!(
            !ok && out.contains("\"code\":\"scxml/static-datamodel-rule\""),
            "{written} is refused by the rule of a view held:\n{out}"
        );
    }
}

/// docs/adr/0151, D4 and D9: the Rust machine holds the view's circuit beside the
/// variable, gives it the change of each put and remove of the table, and builds it
/// again after the clear and where it is built and restored. Red if a feed, the
/// rebuild after the clear, or the rebuild on a restore is not written.
#[test]
fn the_rust_machine_keeps_the_view_by_its_circuit() {
    let (ok, out, written) = run(&["generate", "-l", "rust"], true, &board());
    assert!(ok, "the Rust machine holds the view:\n{out}");
    for said in [
        "sce_view_board: super::first_due::FirstDue,",
        "let sce_was = self.v_tasks.get(&sce_key).cloned();",
        "let _ = self.sce_view_board.tasks(&sce_key, sce_was.as_ref(), self.v_tasks.get(&sce_key));",
        "self.sce_publish_view_board();",
        "fn sce_rebuild_view_board(&mut self)",
        "let _ = self.sce_view_board.tasks(key, None, Some(value));",
        "policy.sce_rebuild_view_board();",
        "sce_built.sce_rebuild_view_board();",
    ] {
        assert!(
            written.contains(said),
            "the generated machine holds `{said}`:\n{written}"
        );
    }
    // The clear gives the circuit no entry: the statement it lowers to is followed by
    // the one that builds the view again, before the statement after it.
    let lines: Vec<&str> = written
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .collect();
    assert!(
        lines.windows(2).any(|pair| {
            pair[0] == "self.v_tasks.clear();" && pair[1] == "self.sce_rebuild_view_board();"
        }),
        "the view is built again right after the clear:\n{written}"
    );
}

/// docs/adr/0151, D9, of a table and a result that hold a composition
/// (`fixtures/view/asset_desk.scxml`, whose records carry JSON objects of no schema):
/// the map holds a record in the machine's own type, so each value the circuit is given,
/// before a write, after it and where the view is built again, crosses into the record
/// its unit declares, and a row of the view's value crosses back. Red if the machine is
/// refused, a value is given in the machine's type, or a field of a row is left out.
/// backends/rust/generator-judged/tests/judged/forge_view_json_object.rs runs the machine.
#[test]
fn the_rust_machine_gives_its_circuit_a_record_that_holds_a_composition_in_its_units_type() {
    let out = tempdir().expect("tempdir");
    let output = Command::new(sce_codegen_bin())
        .arg("--workspace-root")
        .arg(repo_root())
        .args(["generate", "-l", "rust", "-o"])
        .arg(out.path())
        .arg(repo_root().join("sce-build/tests/fixtures/view/asset_desk.scxml"))
        .output()
        .expect("invoke sce-codegen");
    assert!(
        output.status.success(),
        "the Rust machine holds the view:\n{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let mut written = String::new();
    for entry in std::fs::read_dir(out.path()).expect("read out").flatten() {
        written.push_str(&std::fs::read_to_string(entry.path()).unwrap_or_default());
    }
    for said in [
        "fn AssetDeskAssetRecordToDocument(v: &AssetDeskAssetRecord) -> \
         asset::AssetPayload::<SceStorage> {\n    asset::AssetPayload { owner: v.owner, name: \
         v.name.clone(), extra: v.extra.clone(), note: v.note.clone() }\n}",
        "let sce_was = self.v_assets.get(&sce_key).map(AssetDeskAssetRecordToDocument);",
        "let sce_now = self.v_assets.get(&sce_key).map(AssetDeskAssetRecordToDocument);",
        "self.sce_view_listed.assets(&sce_key, sce_was.as_ref(), sce_now.as_ref());",
        "self.sce_view_listed.assets(key, None, Some(&AssetDeskAssetRecordToDocument(value)));",
        "let v = row;",
        ".push(AssetDeskAssetLineRecord { asset: v.asset, name: v.name.clone(), extra: \
         v.extra.clone(), note: v.note.clone() });",
    ] {
        assert!(
            written.contains(said),
            "the generated machine holds `{said}`:\n{written}"
        );
    }
    assert_eq!(
        written
            .matches("fn AssetDeskAssetRecordToDocument(")
            .count(),
        1,
        "the crossing is declared once:\n{written}"
    );
}

/// docs/adr/0151, D11: only the Rust lane prints a view's circuit, so every other
/// lane, and the Interpreter's lowering, refuses the machine by name. Red if a lane
/// lowers the variable as a record nothing keeps.
#[test]
fn every_lane_but_rust_refuses_a_view_held_by_name() {
    let doc = board();
    for language in Language::ALL.iter().filter(|l| **l != Language::Rust) {
        let lane = HostLane::Generated(*language).wire_name();
        let (ok, out, _) = run(&["check", "-l", lane], false, &doc);
        assert!(
            !ok && out.contains("view/backend-unsupported"),
            "{lane} refuses the view by name:\n{out}"
        );
    }
    let (ok, out, _) = run(&["lower"], false, &doc);
    assert!(
        !ok && out.contains("view/backend-unsupported"),
        "the Interpreter's lowering refuses the view by name:\n{out}"
    );
}

/// The view `first_due` read by pages, and the records its page is made of; with a
/// parameter where `parameter` says so.
fn paged_first_due(parameter: bool) -> Vec<(&'static str, String)> {
    let record = |name: &str, fields: &str| {
        format!(
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="event-schema" name="{name}" sce:event-name="board.{name}">
{fields}
</scxml>"#
        )
    };
    let mut view =
        std::fs::read_to_string(fixtures().join("first_due.scxml")).expect("the view reads");
    for (from, to) in [
        (
            r#"  <sce:table name="tasks""#,
            r#"  <sce:import kind="event-schema" src="due_after.scxml" as="DueAfter"/>
  <sce:import kind="event-schema" src="due_page.scxml" as="DuePage"/>
  <sce:param name="until" type="uint32"/>
  <sce:table name="tasks""#,
        ),
        (
            r#"    <sce:select>"#,
            r#"    <sce:where cond="t.row.due &lt;= $until"/>
    <sce:select>"#,
        ),
        (
            r#"bound="top=3"/>"#,
            r#"bound="top=3"/>
  <sce:page type="record:DuePage" after="record:DueAfter"/>"#,
        ),
    ] {
        assert_eq!(
            view.matches(from).count(),
            1,
            "the view holds `{from}` once"
        );
        view = view.replace(from, to);
    }
    if !parameter {
        view = view
            .replace("  <sce:param name=\"until\" type=\"uint32\"/>\n", "")
            .replace("    <sce:where cond=\"t.row.due &lt;= $until\"/>\n", "");
    }
    vec![
        ("first_due.scxml", view),
        (
            "due_after.scxml",
            record(
                "due_after",
                r#"  <datamodel>
    <data id="due" sce:type="uint32" sce:direction="in"/>
    <data id="task" sce:type="uint64" sce:direction="in"/>
  </datamodel>"#,
            ),
        ),
        (
            "due_page.scxml",
            record(
                "due_page",
                r#"  <sce:import kind="event-schema" src="held_task_due.scxml" as="TaskDue"/>
  <sce:import kind="event-schema" src="due_after.scxml" as="DueAfter"/>
  <datamodel>
    <data id="rows" sce:type="list&lt;record:TaskDue&gt;[top=3]" sce:direction="in"/>
    <data id="total" sce:type="uint32" sce:direction="in"/>
    <data id="next" sce:type="optional&lt;record:DueAfter&gt;" sce:direction="in"/>
  </datamodel>"#,
            ),
        ),
    ]
}

/// docs/adr/0194, D4 and D6: a machine holds a view read by pages by its first page,
/// as it holds a view cut at its bound, and its observer reads any page of it. Red
/// if the variable is given no value, or a host has no page to read.
#[test]
fn a_view_held_that_is_read_by_pages_is_its_first_page_and_a_host_reads_the_others() {
    let (ok, out, written) = run_beside(
        &["generate", "-l", "rust"],
        true,
        &board(),
        &paged_first_due(false),
    );
    assert!(ok, "the Rust machine holds the first page:\n{out}");
    assert!(
        written.contains("self.sce_publish_view_board();"),
        "{written}"
    );
    assert!(written.contains("fn view_board("), "{written}");
    assert!(!written.contains("        params: &<"), "{written}");
}

/// docs/adr/0194, D1 and D6: a view that declares a parameter has a page per value of
/// it, so the machine publishes none and a host reads each by the values it names.
/// An expression that reads the variable is refused by name. Red if the parameter is
/// dropped and the machine told a page of every row.
#[test]
fn a_view_held_whose_rows_a_parameter_selects_is_read_by_a_host_alone() {
    let paged = paged_first_due(true);
    let (ok, out, _) = run_beside(&["check", "-l", "rust"], false, &board(), &paged);
    assert!(
        !ok && out.contains("generate/unsupported-feature")
            && out.contains("the view declares parameters")
            && out.contains("'seen'"),
        "the expression that reads the variable is refused by name:\n{out}"
    );

    let unread = board().replace(r#"expr="board.total""#, r#"expr="1""#);
    let (ok, out, written) = run_beside(&["generate", "-l", "rust"], true, &unread, &paged);
    assert!(ok, "the Rust machine keeps every binding's rows:\n{out}");
    assert!(written.contains("fn view_board("), "{written}");
    assert!(written.contains("        params: &<"), "{written}");
    assert!(!written.contains("sce_publish_view_board"), "{written}");
}

/// docs/adr/0151, D7 and D10: `sce-codegen model --self-composed` writes the
/// self-composition of a machine that holds a view with a viewer, and refuses it
/// beside another module's flag, since stdout holds one module. Red if the flag
/// writes another module, or is taken together with `--flat`.
#[test]
fn the_self_composition_is_written_by_its_flag() {
    let desk = repo_root().join("sce-build/tests/fixtures/formal_properties/view_desk.scxml");
    let model = |extra: &[&str]| {
        Command::new(sce_codegen_bin())
            .arg("model")
            .arg(&desk)
            .args([
                "--outside",
                "setup",
                "--queue-slots",
                "1",
                "--delayed-slots",
                "1",
            ])
            .args(extra)
            .output()
            .expect("invoke sce-codegen")
    };
    let written = model(&["--module", "ViewDesk", "--self-composed"]);
    let text = String::from_utf8_lossy(&written.stdout);
    assert!(
        written.status.success(),
        "the desk is composed:\n{}",
        String::from_utf8_lossy(&written.stderr)
    );
    assert!(
        text.starts_with("---- MODULE ViewDeskSelfComposed ----\n"),
        "the self-composed module:\n{text}"
    );
    assert!(text.contains("\nEXTENDS ViewDesk, View\n"), "{text}");
    let both = model(&["--self-composed", "--flat"]);
    assert!(
        !both.status.success(),
        "--self-composed and --flat are refused together"
    );
}

/// docs/adr/0151, D9: a view with no viewer is a field every expression reads,
/// which the model does not compute, so it refuses the variable as that construct
/// (step 4 of the ADR's order, item 28). Red if the model writes `board` as a
/// record nothing computes.
#[test]
fn the_formal_model_refuses_a_view_held() {
    let path = fixtures().join("held_board.scxml");
    let model = document_model::read_document(
        path.to_str().expect("a UTF-8 path"),
        document_model::Reading::default(),
    )
    .unwrap_or_else(|e| panic!("the machine reads: {e:?}"));
    let refused = document_model::write(&model, "held_board.scxml", Default::default())
        .expect_err("a view held has no translation")
        .to_string();
    assert!(
        refused.contains("`board` holds the value of a view with no viewer"),
        "the model names the view held:\n{refused}"
    );
}

/// docs/adr/0194, the amendment of 2026-12-27, A3: a relation that admits everyone
/// is written with the facts of everyone beside those of its principals, and one
/// that does not, without. Red if the model writes the relation's rule as one of
/// principals alone, or reads a tuple of everyone where no rule admits it.
#[test]
fn the_formal_model_holds_a_fact_of_everyone_where_a_rule_admits_it() {
    let from = repo_root().join("sce-build/tests/fixtures/formal_properties");
    let dir = tempdir().expect("tempdir");
    let modelled = |admitted: bool| {
        for name in [
            "view_desk",
            "view_desk_task",
            "view_desk_project",
            "view_desk_tuple",
            "view_desk_row",
            "view_desk_tasks",
            "view_desk_access",
        ] {
            let file = format!("{name}.scxml");
            let mut text = std::fs::read_to_string(from.join(&file)).expect("a fixture reads");
            if admitted && name == "view_desk_access" {
                let edited = text.replacen("<sce:direct", "<sce:direct everyone=\"true\"", 1);
                assert_ne!(edited, text, "the edit applies");
                text = edited;
            }
            std::fs::write(dir.path().join(&file), text).expect("a copy is written");
        }
        let desk = dir.path().join("view_desk.scxml");
        let model = document_model::read_document(
            desk.to_str().expect("a UTF-8 path"),
            document_model::Reading::default(),
        )
        .unwrap_or_else(|e| panic!("the machine reads: {e:?}"));
        let options = document_model::Options {
            events: &["setup".to_string()],
            ..Default::default()
        };
        let written = document_model::write(&model, "view_desk.scxml", options)
            .unwrap_or_else(|e| panic!("the machine is written: {e:?}"));
        self_composed::write(&written, "view_desk.scxml")
            .unwrap_or_else(|e| panic!("the machine is composed with itself: {e}"))
            .text
    };
    let points: Vec<String> = "project".bytes().map(|b| b.to_string()).collect();
    let open = format!(
        "\\cup VwOpen(ts, VwText(<< {} >>), k[2])",
        points.join(", ")
    );
    assert!(!modelled(false).contains("VwOpen("));
    let admitted = modelled(true);
    assert!(
        admitted.contains(&open),
        "the rule holds everyone's facts:\n{admitted}"
    );
}
