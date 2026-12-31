// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// docs/adr/0194, D6: a statement of a statechart takes a page of a view the
// machine holds whole, `<assign location="page" expr="listed.page(…, after,
// limit)"/>`, its arguments held to the types the view declares and its place to
// the view's page record. Every other read of a view without one value, and of a
// page, is refused by name where it is written (`view/read-mismatch`).
//
// The machine is `sce-build/tests/fixtures/readable_view/paging_tasks.scxml`; each
// case below is that document, one of `view_machine/` or the one of
// `readable_by_members/`, with one thing changed.
// What the generated machine reads is backends/rust/scenarios/src/pages.rs's to say.

use std::path::{Path, PathBuf};
use std::process::Command;

use tempfile::tempdir;

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures")
}

/// The document `fixture` with `from`, which it holds once, written `to`, beside
/// the documents it names, judged for Rust: whether it is accepted, and what was
/// said.
fn checked(fixture: &str, from: &str, to: &str) -> (bool, String) {
    let dir = tempdir().expect("tempdir");
    let (documents, source) = fixture.split_once('/').expect("a directory and a name");
    for beside in [documents, "formal_properties"] {
        let copied = dir.path().join(beside);
        std::fs::create_dir_all(&copied).expect("a directory");
        for entry in std::fs::read_dir(fixtures().join(beside))
            .expect("the fixtures")
            .flatten()
        {
            if entry.path().is_file() {
                std::fs::copy(entry.path(), copied.join(entry.file_name())).expect("copy");
            }
        }
    }
    let path = dir.path().join(documents).join(source);
    let text = std::fs::read_to_string(&path).expect("the fixture reads");
    assert_eq!(
        text.matches(from).count(),
        1,
        "{fixture} holds `{from}` once"
    );
    std::fs::write(&path, text.replace(from, to)).expect("write the change");
    let output = Command::new(env!("CARGO_BIN_EXE_sce-codegen"))
        .args(["--error-format=json", "check", "-l", "rust"])
        .arg(&path)
        .output()
        .expect("invoke sce-codegen");
    (
        output.status.success(),
        String::from_utf8_lossy(&output.stderr).into_owned()
            + &String::from_utf8_lossy(&output.stdout),
    )
}

const PAGING: &str = "readable_view/paging_tasks.scxml";

/// The page the machine reads of the tasks of a title, which each case below
/// writes another way.
const TITLED: &str = r#"<assign location="page" expr="titled.page(_event.data.title, null, 2)"/>"#;

/// The machine as it is written is accepted, and so are the other values an
/// argument may be: a variant of an enum, a computation, a field of a record. Red
/// if a value a variable of the parameter's type takes is refused of it.
#[test]
fn a_page_is_read_by_values_of_the_parameters_types() {
    for read in [
        "titled.page(_event.data.title, null, 2)",
        "titled.page(draft.title, page.next, reads)",
        "listed.page(1 + 1, TaskState.done, mark, 2)",
        "listed.page(draft.project, draft.state, mark, reads + 1)",
    ] {
        let (ok, said) = checked(
            PAGING,
            TITLED,
            &format!(r#"<assign location="page" expr="{read}"/>"#),
        );
        assert!(ok, "`{read}` is accepted:\n{said}");
    }
}

/// A read a document cannot make of a view is refused by the code of one, naming
/// why. Red if any of them is judged as an expression of no view, or accepted.
#[test]
fn every_other_read_of_a_view_is_refused_by_name() {
    let paging = |to: &'static str| (PAGING, TITLED, to);
    for ((fixture, from, to), why) in [
        (
            paging(r#"<assign location="reads" expr="listed.total"/>"#),
            "the view declares parameters",
        ),
        (
            paging(r#"<assign location="reads" expr="titled.page('a', null, 2).total"/>"#),
            "a page is taken whole",
        ),
        (
            paging(r#"<if cond="titled.page('a', null, 2) === null"/>"#),
            "a page is taken whole",
        ),
        (
            paging(r#"<assign location="reads" expr="titled.page('a', null, 2)"/>"#),
            "`reads` is no variable of",
        ),
        (
            paging(r#"<assign location="mark" expr="titled.page('a', null, 2)"/>"#),
            "its page is a record of 'task_page'",
        ),
        (
            paging(r#"<assign location="page" expr="titled.page('a', draft, 2)"/>"#),
            "the view's seek key",
        ),
        (
            paging(r#"<assign location="page" expr="titled.page('a', reads, 2)"/>"#),
            "the view's seek key",
        ),
        (
            (
                "view_machine/held_board.scxml",
                r#"<sce:put target="tasks" key="_event.data.key" expr="draft"/>"#,
                r#"<assign location="seen" expr="board.page(null, 2)"/>"#,
            ),
            "the view declares no <sce:page>",
        ),
        (
            (
                "view_machine/held_pages.scxml",
                r#"<sce:put target="tuples" key="grant"/>"#,
                r#"<assign location="draft.due" expr="own.page(1, null, 2)"/>"#,
            ),
            "whose pages a host reads for the one who asks",
        ),
        (
            (
                "view_machine/held_pages.scxml",
                r#"<sce:put target="tuples" key="grant"/>"#,
                r#"<assign location="draft.due" expr="own.total"/>"#,
            ),
            "the view has a viewer",
        ),
    ] {
        let (ok, said) = checked(fixture, from, to);
        assert!(
            !ok && said.contains("view/read-mismatch") && said.contains(why),
            "`{to}` is refused, naming `{why}`:\n{said}"
        );
    }
}

/// The arguments are judged where each is written: their count, and the type of
/// each as a value assigned to a variable of its parameter's type. Red if the call
/// is judged by the name of the view alone.
#[test]
fn an_argument_is_held_to_its_parameters_type() {
    for (read, code) in [
        ("titled.page(null, 2)", "expression/argument-count-mismatch"),
        (
            "titled.page('a', 'b', null, 2)",
            "expression/argument-count-mismatch",
        ),
        ("titled.page(reads, null, 2)", "expression/type-mismatch"),
        // What a variable of an enum is told of any value that is none of its variants.
        (
            "listed.page(1, reads, null, 2)",
            "expression/unsupported-construct",
        ),
        ("titled.page('a', null, 'b')", "expression/type-mismatch"),
        (
            "titled.page(untold, null, 2)",
            "expression/unknown-identifier",
        ),
    ] {
        let (ok, said) = checked(
            PAGING,
            TITLED,
            &format!(r#"<assign location="page" expr="{read}"/>"#),
        );
        assert!(
            !ok && said.contains(code),
            "`{read}` is refused as {code}:\n{said}"
        );
    }
}

/// The machine whose view is searched by the members of a JSON object of no schema, which reads
/// its pages by one (docs/adr/0194, the amendment of 2026-12-31).
const LABELLED: &str = "readable_by_members/labelled_notes.scxml";

/// The page it reads by the object a variable keeps, which each case below writes another way.
const KEPT: &str = "labelled.page(board, asked.value, page.next, 2)";

/// A parameter that is a JSON object of no schema is given the one a place holds, whose bounds are
/// no larger, since nothing in a document writes one (docs/adr/0163, "Amendment (2026-12-25)", A1):
/// no text, none that may be absent unless a test proves it there, none of larger bounds, and none
/// read through an index, which the call would copy though the read may fail. Red if one the judge
/// takes is no value of the parameter.
#[test]
fn a_page_is_sought_by_the_object_a_place_holds() {
    for (from, to) in [
        (KEPT, "labelled.page(1, asked.value, null, looks)"),
        (
            r#"key="_event.data.id" expr="_event.data"/>"#,
            r#"key="_event.data.id" expr="_event.data"/>
      <assign location="page" expr="labelled.page(1, _event.data.labels, null, 1)"/>"#,
        ),
    ] {
        let (ok, said) = checked(LABELLED, from, to);
        assert!(ok, "`{to}` is accepted:\n{said}");
    }
    let mismatch = "expression/type-mismatch";
    for (from, to, code, why) in [
        (
            KEPT,
            "labelled.page(board, '{}', page.next, 2)",
            mismatch,
            "json_object[128, depth 3, members 8]",
        ),
        (
            KEPT,
            "labelled.page(board, asked, page.next, 2)",
            mismatch,
            "optional<json_object[64, depth 2, members 4]>",
        ),
        (
            r#"id="asked" sce:type="optional&lt;json_object[64,"#,
            r#"id="asked" sce:type="optional&lt;json_object[129,"#,
            mismatch,
            "json_object[129, depth 2, members 4]",
        ),
        (
            KEPT,
            "labelled.page(board, page.rows[0].labels, page.next, 2)",
            "view/read-mismatch",
            "read through an index",
        ),
    ] {
        let (ok, said) = checked(LABELLED, from, to);
        assert!(
            !ok && said.contains(code) && said.contains(why),
            "`{to}` is refused as {code}, naming `{why}`:\n{said}"
        );
    }
}

/// The formal model reads no page a statement takes, and says so of the statement.
/// Red if it is judged as an assignment of a value the model computes.
#[test]
fn the_formal_model_refuses_a_page_a_statement_reads() {
    use sce_build::formal::document_model;
    let path = fixtures().join(PAGING);
    let model = document_model::read_document(
        path.to_str().expect("a UTF-8 path"),
        document_model::Reading::default(),
    )
    .unwrap_or_else(|e| panic!("the machine reads: {e:?}"));
    let refused = document_model::write(&model, "paging_tasks.scxml", Default::default())
        .expect_err("a page a statement reads has no translation")
        .to_string();
    assert!(
        refused.contains("reads a page of the view `listed`"),
        "the model names the read:\n{refused}"
    );
}
