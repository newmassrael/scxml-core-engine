// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// What leaves a machine is certified not to depend on a filtered table
// (docs/adr/0151, D10, step 7 of its order): a variable bound to a table a view
// with a viewer reads through `<sce:visible>` reaches nothing that leaves the
// machine, explicitly or through a guard, a branch, a loop, a state's activity,
// a raised event, an algorithm's return, a put's outcome or an event's data kept
// in it, and is bound to no table a view declares public. A machine that breaks
// it is refused where it is written (`view/filtered-table-flows-out`), naming
// where the value leaves, the table and the chain of flows.
//
// The machine is `sce-build/tests/fixtures/view_flows/flows_desk.scxml`, which
// is certified; each case that is refused is that machine with one thing
// changed, beside the desk's documents of
// `sce-build/tests/fixtures/formal_properties`. A certified machine goes on to
// what its lane says of a view with a viewer: the Rust lane keeps it for at
// most `max_viewers` viewers, a bound the build gives (`--limit`), and refuses
// it by that name where the build gives none; every other lane refuses it as a
// view it does not keep. An expression that reads the value of a view with a
// viewer is refused on every lane: the value is one per viewer, read through a
// hold.

use std::path::{Path, PathBuf};
use std::process::Command;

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
    repo_root().join("sce-build/tests/fixtures")
}

/// The documents the machine and its cases import, by the directory each is
/// in, written beside each case.
const IMPORTED: [(&str, &str); 9] = [
    ("formal_properties", "view_desk_task.scxml"),
    ("formal_properties", "view_desk_project.scxml"),
    ("formal_properties", "view_desk_tuple.scxml"),
    ("formal_properties", "view_desk_row.scxml"),
    ("formal_properties", "view_desk_tasks.scxml"),
    ("formal_properties", "view_desk_access.scxml"),
    ("view_flows", "flows_title.scxml"),
    ("view_flows", "flows_titles.scxml"),
    ("view_flows", "flows_any_project.scxml"),
];

/// The machine as the fixture writes it.
fn desk() -> String {
    std::fs::read_to_string(fixtures().join("view_flows/flows_desk.scxml"))
        .expect("the fixture reads")
}

/// The machine with each `from` written `to`, each of which it holds once.
fn changed(changes: &[(&str, &str)]) -> String {
    let mut text = desk();
    for (from, to) in changes {
        assert_eq!(
            text.matches(from).count(),
            1,
            "the fixture holds `{from}` once"
        );
        text = text.replace(from, to);
    }
    text
}

/// The transitions of state `open` as the fixture writes them, after which a
/// case adds one of its own.
const COUNT: &str = r#"    <transition event="count" type="internal">
      <assign location="seen" expr="seen + 1"/>
    </transition>
"#;

/// The machine with `transitions` added to state `open`, after its own.
fn with_transitions(transitions: &str) -> String {
    let added = format!("{COUNT}{transitions}");
    changed(&[(COUNT, added.as_str())])
}

/// Run `sce-codegen <args...> flows_desk.scxml` with JSON diagnostics, `doc`
/// written beside the documents it imports, and return whether it succeeded and
/// what it printed.
fn run(args: &[&str], doc: &str) -> (bool, String) {
    let dir = tempdir().expect("tempdir");
    for (from, name) in IMPORTED {
        std::fs::copy(fixtures().join(from).join(name), dir.path().join(name))
            .expect("copy an import");
    }
    let path = dir.path().join("flows_desk.scxml");
    std::fs::write(&path, doc).expect("write the machine");
    let output = Command::new(sce_codegen_bin())
        .arg("--workspace-root")
        .arg(repo_root())
        .arg("--error-format=json")
        .args(args)
        .arg(&path)
        .output()
        .expect("invoke sce-codegen");
    (
        output.status.success(),
        String::from_utf8_lossy(&output.stderr).into_owned()
            + &String::from_utf8_lossy(&output.stdout),
    )
}

/// `doc` is refused on the Rust lane as `view/filtered-table-flows-out`, naming
/// `leaves` and the projects, with a chain that holds `through`.
fn refused(case: &str, doc: &str, leaves: &str, through: &str) {
    let (ok, out) = run(&["check", "-l", "rust"], doc);
    assert!(
        !ok && out.contains("\"code\":\"view/filtered-table-flows-out\""),
        "{case}: refused as view/filtered-table-flows-out:\n{out}"
    );
    for said in [leaves, "depends on the filtered table 'projects'", through] {
        assert!(
            out.contains(said),
            "{case}: the refusal says `{said}`:\n{out}"
        );
    }
}

/// D10: a machine whose filtered table is read only by its view with a viewer,
/// and whose event data kept in it is read nowhere else, is certified. The Rust
/// lane keeps it where the build gives `max_viewers` and refuses it by that
/// name where it gives none (D8); the Interpreter's lane refuses it as a view it
/// does not keep. Red if the certification reads a flow the machine does not
/// have.
#[test]
fn a_machine_whose_filtered_tables_are_read_only_by_its_views_is_certified() {
    let (ok, out) = run(
        &["check", "-l", "rust", "--limit", "max_viewers=4"],
        &desk(),
    );
    assert!(
        ok && !out.contains("view/filtered-table-flows-out"),
        "certified, and kept on the Rust lane for four viewers:\n{out}"
    );
    let (ok, out) = run(&["check", "-l", "rust"], &desk());
    assert!(
        !ok && !out.contains("view/filtered-table-flows-out")
            && out.contains("has a viewer")
            && out.contains("max_viewers"),
        "certified, and refused on the Rust lane for the bound it is not given:\n{out}"
    );
    let (ok, out) = run(&["lower"], &desk());
    assert!(
        !ok && !out.contains("view/filtered-table-flows-out")
            && out.contains("\"code\":\"view/backend-unsupported\""),
        "certified, and refused on the Interpreter's lane as a view it does not keep:\n{out}"
    );
}

/// D9 (docs/adr/0194, D6): an expression that reads the value of a view with a
/// viewer is refused where it stands, and so is a name a `<send>` lists, on every
/// lane and before the lane says whether it keeps the view. Red if the judge gives
/// the value a type.
#[test]
fn a_read_of_the_value_of_a_view_with_a_viewer_is_refused() {
    let read = r#"      <assign location="seen" expr="desk.total"/>"#;
    let listed = r#"      <send event="told" namelist="desk"/>"#;
    for (statement, at) in [(read, "\"col\":37"), (listed, "\"col\":36")] {
        let doc = with_transitions(&format!(
            "    <transition event=\"peek\" type=\"internal\">\n{statement}\n    </transition>\n"
        ));
        for args in [
            &["check", "-l", "rust", "--limit", "max_viewers=4"][..],
            &["lower"][..],
        ] {
            let (ok, out) = run(args, &doc);
            assert!(
                !ok && out.contains("\"code\":\"view/read-mismatch\"")
                    && out.contains("reads 'desk', which holds the view 'Desk'")
                    && out.contains("read through a hold")
                    && out.contains(at),
                "{args:?}, {statement}: refused as a read of the view with a viewer:\n{out}"
            );
        }
    }
}

/// D10: a value computed from a filtered table and published is refused, with
/// the statement that computes it. Red without the certification: the machine
/// is refused only as a view with a viewer.
#[test]
fn a_value_computed_from_a_filtered_table_is_refused() {
    let doc = with_transitions(
        r#"    <transition event="ask" type="internal">
      <assign location="known" expr="has(projects, 1)"/>
    </transition>
"#,
    );
    refused(
        "explicit",
        &doc,
        "the variable 'known'",
        "'projects' -> 'known' (explicit: the <assign> to 'known' in the transition of state \
         'open' on 'ask')",
    );
    // The Interpreter's lowering certifies the machine too.
    let (ok, out) = run(&["lower"], &doc);
    assert!(
        !ok && out.contains("view/filtered-table-flows-out"),
        "the Interpreter's lowering refuses it:\n{out}"
    );
}

/// D10: a value written under a guard, an `<if>` or a `<foreach>` that read a
/// filtered table depends on it implicitly. Red if the label of a guard, a
/// condition or an array is not the label of what runs under it.
#[test]
fn a_value_written_under_a_read_of_a_filtered_table_is_refused() {
    let cases = [
        (
            "guard",
            r#"    <transition event="ask" cond="has(projects, 1)" type="internal">
      <assign location="known" expr="true"/>
    </transition>
"#,
            "the variable 'known'",
            "explicit: the guard of the transition of state 'open' on 'ask' reads it",
        ),
        (
            "if",
            r#"    <transition event="ask" type="internal">
      <if cond="has(projects, 1)">
        <assign location="known" expr="true"/>
      </if>
    </transition>
"#,
            "the variable 'known'",
            "under a condition of the <if> in the transition of state 'open' on 'ask'",
        ),
        (
            "foreach",
            r#"    <transition event="ask" type="internal">
      <foreach array="projects" item="each" sce:key="at">
        <assign location="seen" expr="seen + 1"/>
      </foreach>
    </transition>
"#,
            "the variable 'seen'",
            "under the array of the <foreach> over 'projects'",
        ),
    ];
    for (case, transitions, leaves, through) in cases {
        refused(case, &with_transitions(transitions), leaves, through);
    }
}

/// D10: a state's activity is labelled with the transitions that enter it, and
/// `In()` reads it. Red if a transition's label does not reach the states it
/// enters, or `In()` reads nothing.
#[test]
fn a_state_entered_under_a_filtered_table_is_read_by_in() {
    let doc = changed(&[
        (
            r#"    <state id="idle"/>"#,
            r#"    <state id="idle">
      <transition event="knock" cond="has(projects, 1)" target="ajar"/>
    </state>
    <state id="ajar"/>"#,
        ),
        (
            r#"      <assign location="seen" expr="seen + 1"/>"#,
            r#"      <if cond="In('ajar')">
        <assign location="known" expr="true"/>
      </if>"#,
        ),
    ]);
    refused(
        "In()",
        &doc,
        "the variable 'known'",
        "the activity of state 'ajar'",
    );
}

/// D10: an internal event raised under a filtered table carries its label to
/// the transitions it enables. Red if a raise writes nothing.
#[test]
fn an_event_raised_under_a_filtered_table_is_refused() {
    let doc = with_transitions(
        r#"    <transition event="ask" cond="has(projects, 1)" type="internal">
      <raise event="found"/>
    </transition>
    <transition event="found" type="internal">
      <assign location="known" expr="true"/>
    </transition>
"#,
    );
    refused(
        "raised event",
        &doc,
        "the variable 'known'",
        "the internal event 'found'",
    );
}

/// D10: what an algorithm returns depends on the arguments it is given. Red if
/// a call's arguments are not read.
#[test]
fn an_algorithm_given_a_filtered_table_returns_its_label() {
    let added = format!(
        "{COUNT}{}",
        r#"    <transition event="ask" type="internal">
      <assign location="known" expr="AnyProject(projects)"/>
    </transition>
"#
    );
    let doc = changed(&[
        (
            r#"  <sce:import kind="view" src="view_desk_tasks.scxml" as="Desk"/>"#,
            r#"  <sce:import kind="view" src="view_desk_tasks.scxml" as="Desk"/>
  <sce:import kind="algorithm" src="flows_any_project.scxml" as="AnyProject"/>"#,
        ),
        (COUNT, added.as_str()),
    ]);
    refused(
        "algorithm",
        &doc,
        "the variable 'known'",
        "'projects' -> 'known'",
    );
}

/// D10 and ADR 0108 D4: the outcome of a put says whether the table was full,
/// so it is labelled with the table. Red if the outcome takes only the key and
/// the value.
#[test]
fn the_outcome_of_a_put_into_a_filtered_table_is_refused() {
    let added = format!(
        "{COUNT}{}",
        r#"    <transition event="ask" type="internal">
      <sce:put target="projects" key="2" expr="project" outcome="putResult"/>
      <assign location="known" expr="putResult === PutOutcome.full"/>
    </transition>
"#
    );
    let doc = changed(&[
        (
            r#"  <sce:import kind="view" src="view_desk_tasks.scxml" as="Desk"/>"#,
            r#"  <sce:import kind="view" src="view_desk_tasks.scxml" as="Desk"/>
  <sce:import kind="enum" src="sce:std/collection/put_outcome.scxml" as="PutOutcome"/>"#,
        ),
        (
            r#"    <data id="known" sce:type="bool" expr="false" sce:direction="out"/>"#,
            r#"    <data id="known" sce:type="bool" expr="false" sce:direction="out"/>
    <data id="putResult" sce:type="enum:PutOutcome" expr="PutOutcome.inserted"/>"#,
        ),
        (COUNT, added.as_str()),
    ]);
    refused(
        "put outcome",
        &doc,
        "the variable 'known'",
        "'projects' -> 'putResult'",
    );
}

/// D10: a field of an event's data that is kept in a filtered table is as
/// secret wherever the event is read. Red if a field is not labelled with the
/// table its content flows into.
#[test]
fn an_event_field_kept_in_a_filtered_table_is_refused_where_it_is_read() {
    let doc = changed(&[(
        r#"    <state id="idle"/>"#,
        r#"    <state id="idle">
      <transition event="desk.project" type="internal">
        <assign location="known" expr="_event.data.title === 'p'"/>
      </transition>
    </state>"#,
    )]);
    refused(
        "event data",
        &doc,
        "the variable 'known'",
        "_event.data.title of the event 'desk.project'",
    );
}

/// D10: a variable bound as a public table shows every viewer every row, so a
/// filtered table bound there leaves the machine whole. Red if a public binding
/// is no point where a value leaves.
#[test]
fn a_filtered_table_bound_as_a_public_one_is_refused() {
    let doc = changed(&[
        (
            r#"  <sce:import kind="view" src="view_desk_tasks.scxml" as="Desk"/>"#,
            r#"  <sce:import kind="view" src="view_desk_tasks.scxml" as="Desk"/>
  <sce:import kind="event-schema" src="flows_title.scxml" as="Title"/>
  <sce:import kind="view" src="flows_titles.scxml" as="Titles"/>"#,
        ),
        (
            "  </datamodel>",
            r#"    <data id="titles" sce:view="Titles">
      <sce:bind table="projects" expr="projects"/>
    </data>
  </datamodel>"#,
        ),
    ]);
    refused(
        "public binding",
        &doc,
        "the variable 'projects', bound to the table 'projects' the view 'Titles' declares public",
        "'projects' -> the variable 'projects', bound to the table 'projects' the view 'Titles' \
         declares public (explicit: every viewer is shown its rows)",
    );
}
