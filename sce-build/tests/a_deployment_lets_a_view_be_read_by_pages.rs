// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// A deployment that lists a view of a machine `readable:` (docs/adr/0194, D7): the
// machine is generated to answer the request the entry names with a page, where its
// document fits it, and is refused as `view/readable-mismatch` where it does not:
// the variable holds a view with a page and no viewer, the request's schema declares
// the view's parameters, `after` and `limit`, the answer's is the page, and no
// transition of the document takes the request.
//
// The documents are those of `sce-build/tests/fixtures/readable_view`; each case that
// is refused is those with one thing changed. What the deployment alone decides is
// tested where it is read (crate `sce-gen-emit`, `mesh::readable`), and
// backends/rust/tests/tests/a_request_is_answered_with_a_page_of_a_view.rs asks the
// generated machine.

use std::path::{Path, PathBuf};
use std::process::Command;

use tempfile::tempdir;

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("sce-build has a parent")
        .to_path_buf()
}

/// Generate the fixture's machine for `language` with its deployment, each of `changes`
/// a document, a text it holds once, and what is written in its place: whether the run
/// succeeded, what it said, and the machine it wrote.
fn generate(language: &str, changes: &[(&str, &str, &str)]) -> (bool, String, String) {
    let dir = tempdir().expect("tempdir");
    let fixture = repo_root().join("sce-build/tests/fixtures/readable_view");
    for entry in std::fs::read_dir(&fixture).expect("the fixture").flatten() {
        std::fs::copy(entry.path(), dir.path().join(entry.file_name())).expect("copy");
    }
    for (document, from, to) in changes {
        let path = dir.path().join(document);
        let text = std::fs::read_to_string(&path).expect("a document of the fixture");
        assert_eq!(
            text.matches(from).count(),
            1,
            "{document} holds `{from}` once"
        );
        std::fs::write(&path, text.replace(from, to)).expect("write the change");
    }
    let out = dir.path().join("out");
    std::fs::create_dir_all(&out).expect("out dir");
    let output = Command::new(env!("CARGO_BIN_EXE_sce-codegen"))
        .arg("--workspace-root")
        .arg(repo_root())
        .args(["--error-format=json", "orchestrate", "--scxml"])
        .arg(dir.path().join("readable_tasks.scxml"))
        .args(["--with-imports", "-l", language, "--deploy"])
        .arg(dir.path().join("deploy.yaml"))
        .arg("-o")
        .arg(&out)
        .output()
        .expect("invoke sce-codegen");
    (
        output.status.success(),
        String::from_utf8_lossy(&output.stderr).into_owned()
            + &String::from_utf8_lossy(&output.stdout),
        std::fs::read_to_string(out.join("readable_tasks_sm.rs")).unwrap_or_default(),
    )
}

/// The machine as the fixture writes it answers its request, and one whose deployment
/// lists no view has no such answer. Red if the deployment is not what gives it.
#[test]
fn a_machine_answers_the_requests_its_deployment_lists() {
    let (ok, said, machine) = generate("rust", &[]);
    assert!(ok, "{said}");
    assert!(machine.contains("fn answer_read("), "{machine}");
    assert!(machine.contains("\"service.request.list.tasks\" => Some("));
    let (ok, said, machine) = generate(
        "rust",
        &[(
            "deploy.yaml",
            "        readable:
          - value: listed
            event: service.request.list.tasks
            audience: [task_console]
",
            "",
        )],
    );
    assert!(ok, "{said}");
    assert!(
        machine.contains("fn view_listed("),
        "the view is held as before"
    );
    assert!(
        !machine.contains("fn answer_read("),
        "no deployment asks it"
    );
}

/// The key of the session and the position a read waits for are the deployment's fields of
/// a request, and may stand in its schema. Red if a schema that carries the key is refused.
#[test]
fn a_request_carries_the_key_its_deployment_reads() {
    let keyed = [
        (
            "list_tasks.scxml",
            "    <data id=\"limit\"",
            "    <data id=\"team\" sce:type=\"string[8]\" sce:direction=\"in\"/>\n    <data id=\"limit\"",
        ),
        (
            "task_put.scxml",
            "    <data id=\"title\"",
            "    <data id=\"team\" sce:type=\"string[8]\" sce:direction=\"in\"/>\n    <data id=\"title\"",
        ),
        ("deploy.yaml", "key_from: none", "key_from: data.team"),
    ];
    let (ok, said, machine) = generate("rust", &keyed);
    assert!(ok, "{said}");
    assert!(machine.contains("fn answer_read("));
}

/// Each way the documents do not fit the entry is refused by one code, saying which. Red if
/// any is taken, or told as another.
#[test]
fn a_view_its_document_does_not_fit_is_not_readable() {
    let request = "list_tasks.scxml";
    for (change, told) in [
        (
            ("deploy.yaml", "value: listed", "value: tasks"),
            "is no variable of the machine's document that holds a view",
        ),
        (
            (request, "service.request.list.tasks", "service.request.tasks"),
            "imports no event schema of 'service.request.list.tasks'",
        ),
        (
            (
                "task_page.scxml",
                "service.response.list.tasks",
                "service.response.tasks",
            ),
            "imports no event schema of 'service.response.list.tasks'",
        ),
        (
            (
                "readable_tasks.scxml",
                "src=\"task_page.scxml\"",
                "src=\"task_reply.scxml\"",
            ),
            "the answer is the page, one document",
        ),
        (
            (
                request,
                "<data id=\"state\" sce:type=\"enum:TaskState\"",
                "<data id=\"standing\" sce:type=\"enum:TaskState\"",
            ),
            "declares no field 'state', a parameter of the view",
        ),
        (
            (
                request,
                "<data id=\"project\" sce:type=\"uint8\"",
                "<data id=\"project\" sce:type=\"uint16\"",
            ),
            "declares 'project' of `uint16`, and the view's parameter is of `uint8`",
        ),
        (
            (request, "optional&lt;record:After&gt;", "record:After"),
            "a page is read after an optional value of the record 'task_after'",
        ),
        (
            (
                request,
                "<data id=\"limit\" sce:type=\"uint16\"",
                "<data id=\"limit\" sce:type=\"int16\"",
            ),
            "the most rows a page shows are an unsigned integer",
        ),
        (
            (
                request,
                "    <data id=\"limit\"",
                "    <data id=\"offset\" sce:type=\"uint16\" sce:direction=\"in\"/>\n    <data id=\"limit\"",
            ),
            "declares the field 'offset', which is no parameter of the view",
        ),
        (
            (
                "readable_tasks.scxml",
                "<transition event=\"task.put\" type=\"internal\">",
                "<transition event=\"service.request.list.tasks\" type=\"internal\"/>
    <transition event=\"task.put\" type=\"internal\">",
            ),
            "takes a transition on 'service.request.list.tasks'",
        ),
    ] {
        let (ok, said, _) = generate("rust", &[change]);
        assert!(!ok, "{told}: it is taken");
        assert!(said.contains("\"code\":\"view/readable-mismatch\""), "{told}: {said}");
        assert!(said.contains(told), "{told}: {said}");
    }
}
