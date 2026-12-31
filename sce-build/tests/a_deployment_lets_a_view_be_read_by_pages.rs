// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// A deployment that lists a view of a machine `readable:` (docs/adr/0194, D7): the
// machine is generated to answer the request the entry names with a page, where its
// document fits it, and is refused as `view/readable-mismatch` where it does not:
// the variable holds a view with a page, whose viewer the entry says who it is of if
// it has one, the request's schema declares the view's parameters, `after` and
// `limit`, the answer's is the page, and no transition of the document takes the
// request.
//
// The documents are those of `sce-build/tests/fixtures/readable_view`, and of
// `readable_by_person` beside it for a view with a viewer; each case that is refused is
// those with one thing changed. What the deployment alone decides is tested where it is
// read (crate `sce-gen-emit`, `mesh::readable`), and
// backends/rust/tests/tests/a_request_is_answered_with_a_page_of_a_view.rs and
// a_page_is_answered_for_the_person_who_asks.rs beside it ask the generated machines.

use std::path::{Path, PathBuf};
use std::process::Command;

use tempfile::tempdir;

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("sce-build has a parent")
        .to_path_buf()
}

/// A fixture: the directory of its documents, its machine and its deployment.
type Fixture = (&'static str, &'static str, &'static str);

/// The machine whose view shows everyone the same page.
const EVERYONE: Fixture = ("readable_view", "readable_tasks", "deploy.yaml");

/// The machine whose view shows each person the rows that person may read.
const BY_PERSON: Fixture = ("readable_by_person", "seen_tasks", "deploy.yaml");

/// The machine whose view shows each user and each license the rows it may read.
const BY_KIND: Fixture = ("readable_by_person", "kind_tasks", "kind_deploy.yaml");

/// [`generate_from`] the machine whose view has no viewer.
fn generate(language: &str, changes: &[(&str, &str, &str)]) -> (bool, String, String) {
    generate_from(EVERYONE, language, changes)
}

/// Generate the machine of the fixture for `language` with its deployment, each of
/// `changes` a document, a text it holds once, and what is written in its place: whether
/// the run succeeded, what it said, and the machine it wrote, with its peer table behind it.
fn generate_from(
    (documents, source, deployment): Fixture,
    language: &str,
    changes: &[(&str, &str, &str)],
) -> (bool, String, String) {
    let dir = tempdir().expect("tempdir");
    let fixture = repo_root().join("sce-build/tests/fixtures").join(documents);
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
        .arg(dir.path().join(format!("{source}.scxml")))
        .args(["--with-imports", "-l", language, "--deploy"])
        .arg(dir.path().join(deployment))
        .arg("-o")
        .arg(&out)
        .output()
        .expect("invoke sce-codegen");
    (
        output.status.success(),
        String::from_utf8_lossy(&output.stderr).into_owned()
            + &String::from_utf8_lossy(&output.stdout),
        ["sm", "mesh_peers"]
            .map(|part| {
                std::fs::read_to_string(out.join(format!("{source}_{part}.rs"))).unwrap_or_default()
            })
            .concat(),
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

/// The machine whose deployment lets persons read a view is generated to hold them, as many
/// and as long as the entry says, with no limit given to the build, and its peer table says
/// who a viewer is. Red if the deployment's number is not the one the machine keeps.
#[test]
fn a_machine_holds_the_viewers_its_deployment_lets_read() {
    let (ok, said, machine) = generate_from(BY_PERSON, "rust", &[]);
    assert!(ok, "{said}");
    for written in [
        "fn hold_reader(",
        "fn let_readers_go(",
        "view_maintenance::Viewers::new(2)",
        "view_maintenance::ReadHolds::new(1000)",
    ] {
        assert!(machine.contains(written), "{written}: {machine}");
    }
    let more = [("deploy.yaml", "max_viewers: 2", "max_viewers: 7")];
    let (ok, said, machine) = generate_from(BY_PERSON, "rust", &more);
    assert!(ok, "{said}");
    assert!(machine.contains("view_maintenance::Viewers::new(7)"));
}

/// Whose page an entry says a read is fits the view: one with a viewer is listed for each
/// viewer, one without for the machines whose instances may ask, and a viewer is one the
/// deployment proves to the machine. Red if any is taken, or told as another.
#[test]
fn whose_page_is_read_is_what_the_view_says() {
    let people = "audience: viewer
            viewer: principal
            max_viewers: 2
            read_hold_ms: 1000";
    for (fixture, changes, told) in [
        (
            BY_PERSON,
            vec![("deploy.yaml", people, "audience: [seen_console]")],
            "which shows each viewer the rows it may see, and the entry says of none who that is",
        ),
        (
            EVERYONE,
            vec![("deploy.yaml", "audience: [task_console]", people)],
            "which has no viewer, and the entry says whose word a viewer is taken from",
        ),
        (
            BY_PERSON,
            vec![(
                "deploy.yaml",
                ", receipt: durable }
  desk:",
                " }
  desk:",
            )],
            "no person an instance acts for is proved to the machine",
        ),
        (
            BY_PERSON,
            vec![
                // The ids a tuple relates are of one type, so the projects are numbered as well.
                (
                    "mine_tuple.scxml",
                    "id=\"subject_id\" sce:type=\"string[8]\"",
                    "id=\"subject_id\" sce:type=\"int32\"",
                ),
                (
                    "mine_tuple.scxml",
                    "id=\"object_id\" sce:type=\"string[8]\"",
                    "id=\"object_id\" sce:type=\"int32\"",
                ),
                (
                    "mine_task.scxml",
                    "id=\"project\" sce:type=\"string[8]\"",
                    "id=\"project\" sce:type=\"int32\"",
                ),
                (
                    "mine_task_put.scxml",
                    "id=\"project\" sce:type=\"string[8]\"",
                    "id=\"project\" sce:type=\"int32\"",
                ),
                (
                    "mine_granted.scxml",
                    "id=\"project\" sce:type=\"string[8]\"",
                    "id=\"project\" sce:type=\"int32\"",
                ),
                (
                    "mine_granted.scxml",
                    "id=\"person\" sce:type=\"string[8]\"",
                    "id=\"person\" sce:type=\"int32\"",
                ),
                (
                    "seen_tasks.scxml",
                    "name=\"subject_id\" expr=\"''\"",
                    "name=\"subject_id\" expr=\"0\"",
                ),
                (
                    "seen_tasks.scxml",
                    "name=\"object_id\" expr=\"''\"",
                    "name=\"object_id\" expr=\"0\"",
                ),
                (
                    "seen_tasks.scxml",
                    "name=\"project\" expr=\"''\"",
                    "name=\"project\" expr=\"0\"",
                ),
            ],
            "whose viewers are named by `int32`, and who asks is told the host as a text",
        ),
    ] {
        let (ok, said, _) = generate_from(fixture, "rust", &changes);
        assert!(!ok, "{told}: it is taken");
        assert!(
            said.contains("\"code\":\"view/readable-mismatch\""),
            "{told}: {said}"
        );
        assert!(said.contains(told), "{told}: {said}");
    }
}

/// docs/adr/0194, the amendment of 2026-12-27, A2: a view whose viewers are of several kinds is
/// listed with the issuer of each kind it names and of no other, and its machine reads who asks as a
/// kind and a subject. Red if a kind the view names is left without an issuer, or one it does not
/// name is taken.
#[test]
fn each_kind_the_view_names_is_given_its_issuer() {
    let (ok, said, machine) = generate_from(BY_KIND, "rust", &[]);
    assert!(ok, "{said}");
    assert!(
        machine.contains("viewer_of_subject(asks.kind, asks.subject)"),
        "{machine}"
    );
    let both = "kinds: { user: \"https://id.example\", license: \"https://licenses.example\" }";
    let person = "read_hold_ms: 1000";
    for (fixture, change, told) in [
        (
            BY_KIND,
            (
                "kind_deploy.yaml",
                both,
                "kinds: { user: \"https://id.example\" }",
            ),
            "whose viewer is a principal of the kinds license user, and the entry gives the kind \
             'license' no issuer",
        ),
        (
            BY_KIND,
            ("kind_deploy.yaml", both, ""),
            "the entry gives the kind 'license' no issuer",
        ),
        (
            BY_KIND,
            ("kind_view.scxml", "user license", "user"),
            "the entry gives the kind 'license' an issuer, which the view does not name",
        ),
        (
            BY_PERSON,
            (
                "deploy.yaml",
                person,
                "read_hold_ms: 1000
            kinds: { person: \"https://id.example\" }",
            ),
            "whose viewer is `person`, one kind, and the entry gives the kind 'person' an issuer",
        ),
    ] {
        let (ok, said, _) = generate_from(fixture, "rust", &[change]);
        assert!(!ok, "{told}: it is taken");
        assert!(
            said.contains("\"code\":\"view/readable-mismatch\""),
            "{told}: {said}"
        );
        assert!(said.contains(told), "{told}: {said}");
    }
}

/// docs/adr/0194, the amendment of 2026-12-27, A1 and A2: a view is listed for those a machine
/// quotes, whose binding signs and need prove no person, and the peer table names the machine and
/// who vouches for each kind. Persons are one kind, whose issuer is written, and are never one
/// alone. Red if the table lets another machine quote, or reads `single` as an issuer.
#[test]
fn a_view_is_read_for_whom_a_machine_quotes() {
    let word = "viewer: principal";
    let both = "kinds: { user: \"https://id.example\", license: \"https://licenses.example\" }";
    let persons = "viewer: quoted
            by: [seen_console]
            kinds: { person: \"https://id.example\" }";
    let received_once = (
        "deploy.yaml",
        ", receipt: durable }
  desk:",
        " }
  desk:",
    );
    for (fixture, changes, written) in [
        (
            BY_PERSON,
            vec![("deploy.yaml", word, persons), received_once],
            vec![
                "audience: &[\"seen_console\"]",
                "peers::ReadAs::Quoted(sce_rust_mesh::peers::QuotedAs::Person { issuer: \
                 \"https://id.example\" })",
            ],
        ),
        (
            BY_KIND,
            vec![
                (
                    "kind_deploy.yaml",
                    word,
                    "viewer: quoted
            by: [kind_console]",
                ),
                (
                    "kind_deploy.yaml",
                    both,
                    "kinds: { user: \"https://id.example\", license: single }",
                ),
            ],
            vec![
                "audience: &[\"kind_console\"]",
                "peers::ReadAs::Quoted(sce_rust_mesh::peers::QuotedAs::Principal(&[",
                "QuotedKind { kind: \"user\", issuer: Some(\"https://id.example\") }",
                "QuotedKind { kind: \"license\", issuer: None }",
            ],
        ),
    ] {
        let (ok, said, machine) = generate_from(fixture, "rust", &changes);
        assert!(ok, "{said}");
        for text in written {
            assert!(machine.contains(text), "{text}: {machine}");
        }
    }
    for (kinds, told) in [
        (
            "",
            "whose viewer is a person, and the entry gives the kind 'person' no issuer",
        ),
        (
            "
            kinds: { person: single }",
            "whose viewer is `person`, one of many",
        ),
    ] {
        let quoted = persons.replace(
            "
            kinds: { person: \"https://id.example\" }",
            kinds,
        );
        let (ok, said, _) = generate_from(BY_PERSON, "rust", &[("deploy.yaml", word, &quoted)]);
        assert!(!ok, "{told}: it is taken");
        assert!(
            said.contains("\"code\":\"view/readable-mismatch\""),
            "{told}: {said}"
        );
        assert!(said.contains(told), "{told}: {said}");
    }
}
