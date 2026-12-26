// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! A record that may be absent, `optional<record:X>` (docs/adr/0055, step 9): a
//! `sce-static` statechart's variable starts at `null`, takes a whole record from a
//! payload, a record variable, a list's element or an algorithm's answer, is read as
//! `r.value.f` only where a test proves it present, and has a field written as
//! `r.value.f = e` only there. An algorithm holds one in a parameter, a return and a
//! local under the same rule. The Interpreter's lowering spells all of it (a record is
//! a plain object, absent is `null`), and so does C11's (a flag and the whole record,
//! `sce_optional_record_<type>_t`); each other generated backend refuses a document
//! that holds one by name, `generate/unsupported-feature` ("an optional record has no
//! <language> lowering yet"), until its own step.
//!
//! The scenario `static_optional_record.json` replays the fixture machine on the
//! engines that lower it; this file holds what the build answers before anything runs.
//!
//! # What was wrong
//!
//! Measured in the code on 2026-10-28: a variable of `optional<record:X>` was
//! declared and refused by every backend, `.value` of one was refused for every
//! document, and no assignment, algorithm slot or field write could name one.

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
    repo_root().join("sce-build/tests/fixtures/static_datamodel")
}

/// The documents of the fixture directory a probe imports, copied beside it: the
/// record `Item`, the algorithm that answers an optional one, a second record
/// (`Day`) and an enum.
const SIBLINGS: [&str; 5] = [
    "schema_item_pick.scxml",
    "algorithm_item_pick_first.scxml",
    "schema_day.scxml",
    "enum_item_status.scxml",
    "static_optional_record.scxml",
];

/// `sce-codegen <args…> <file>` in a directory holding the siblings and
/// `documents`, `file` being one of them or a sibling. Returns `(exit_ok, stderr +
/// stdout, the text of every file written)`.
fn run(args: &[&str], documents: &[(&str, &str)], file: &str) -> (bool, String, String) {
    let dir = tempdir().expect("tempdir");
    for name in SIBLINGS {
        std::fs::copy(fixtures().join(name), dir.path().join(name)).expect("copy a sibling");
    }
    for (name, text) in documents {
        std::fs::write(dir.path().join(name), text).expect("write a document");
    }
    let out_dir = tempdir().expect("tempdir");
    let mut command = Command::new(sce_codegen_bin());
    command
        .arg("--workspace-root")
        .arg(repo_root())
        .arg("--error-format=json")
        .args(args)
        .arg(dir.path().join(file));
    if matches!(args.first(), Some(&"generate") | Some(&"lower")) {
        command.arg("-o").arg(out_dir.path());
    }
    let out = command.output().expect("invoke sce-codegen");
    let mut written = String::new();
    for entry in std::fs::read_dir(out_dir.path()).expect("the output directory") {
        let path = entry.expect("an entry").path();
        if path.is_file() {
            written.push_str(&std::fs::read_to_string(&path).unwrap_or_default());
            written.push('\n');
        }
    }
    (
        out.status.success(),
        String::from_utf8_lossy(&out.stderr).into_owned() + &String::from_utf8_lossy(&out.stdout),
        written,
    )
}

/// The `generate` arguments of each backend that emits a statechart's machine.
fn every_backend() -> Vec<Vec<&'static str>> {
    sce_build::forge::codegen_matrix::emitting(sce_build::forge::model::ForgeKind::Statechart)
        .map(|language| {
            let mut args = vec!["generate", "-l", language.canonical_name()];
            if language == sce_build::generator::Language::Go {
                args.extend(["--go-module-prefix", "example.test/generated"]);
            }
            args
        })
        .collect()
}

/// A `sce-static` statechart that imports `Item` and `Day`, declares `data` beside
/// `pick`, an optional record of `Item`, a record `draft`, a list `items`, a number
/// `count`, a text `title`, a record `day` of the other schema and a list `days` of
/// it, and whose one state, `idle`, has `transitions`.
fn statechart(data: &str, transitions: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" initial="idle" datamodel="sce-static" name="optional_record_probe">
  <sce:import kind="event-schema" src="schema_item_pick.scxml" as="Item"/>
  <sce:import kind="event-schema" src="schema_day.scxml" as="Day"/>
  <datamodel>
    <data id="pick" sce:type="optional&lt;record:Item&gt;" expr="null"/>
    <data id="other" sce:type="optional&lt;record:Item&gt;" expr="null"/>
    <data id="draft" sce:type="record:Item">
      <sce:set name="id" expr="0"/>
      <sce:set name="title" expr="'draft'"/>
      <sce:set name="count" expr="0"/>
    </data>
    <data id="items" sce:type="list&lt;record:Item&gt;" sce:capacity="3"/>
    <data id="day" sce:type="record:Day">
      <sce:set name="year" expr="2026"/>
      <sce:set name="month" expr="9"/>
      <sce:set name="dayOfMonth" expr="24"/>
    </data>
    <data id="days" sce:type="list&lt;record:Day&gt;" sce:capacity="3"/>
    <data id="count" sce:type="int32" expr="0"/>
    <data id="title" sce:type="string" sce:capacity="16" expr="''"/>
    <data id="same" sce:type="bool" expr="false"/>
    {data}
  </datamodel>
  <state id="idle">
    {transitions}
  </state>
</scxml>
"#
    )
}

/// [`statechart`] with `body` the content of its transition on `go`.
fn on_go(body: &str) -> String {
    statechart(
        "",
        &format!(r#"<transition event="go">{body}</transition>"#),
    )
}

/// `text` importing the algorithm `FirstAtLeast`, which a document that calls it
/// declares: an imported algorithm nothing calls is refused.
fn calling_first_at_least(text: &str) -> String {
    text.replace(
        "  <datamodel>",
        "  <sce:import kind=\"algorithm\" src=\"algorithm_item_pick_first.scxml\" as=\"FirstAtLeast\"/>\n  <datamodel>",
    )
}

/// `text` is refused by `check -l rust` with `code`, and the refusal holds `needle`.
fn refused(text: &str, code: &str, needle: &str) {
    let (ok, out, _) = run(
        &["check", "-l", "rust"],
        &[("probe.scxml", text)],
        "probe.scxml",
    );
    assert!(!ok, "expected a refusal with {code}:\n{out}");
    assert!(out.contains(code), "expected the code {code} in:\n{out}");
    assert!(out.contains(needle), "expected `{needle}` in:\n{out}");
}

/// `text` is judged fit and lowered for the Interpreter: `Ok` is the lowered text.
fn lowered(text: &str) -> String {
    let (ok, out, written) = run(&["lower"], &[("probe.scxml", text)], "probe.scxml");
    assert!(ok, "the Interpreter's lowering lowers the document:\n{out}");
    written
}

// ── The machine of the scenario ──────────────────────────────────────────

/// The fixture machine of `static_optional_record.json` is lowered for the
/// Interpreter: an optional record taken whole from a payload, a record variable, a
/// list's element and an algorithm's answer, read through `pick.value.<field>` and
/// written the same way, each as the plain object it is.
#[test]
fn the_interpreter_lowers_the_optional_record_scenario_machine() {
    let (ok, out, written) = run(&["lower"], &[], "static_optional_record.scxml");
    assert!(ok, "the ecmascript lowering lowers the machine:\n{out}");
    for needle in [
        // A field of the present record is the object's member.
        "pick.title",
        "pick.count",
        // A field written is the object, written again with that field changed.
        "$SceStatic.set(pick, &apos;count&apos;,",
        "$SceStatic.set(pick, &apos;title&apos;,",
        // A list's element, read whole by the library.
        "$SceStatic.at(items, 1)",
        // The algorithm's answer, taken whole.
        "$SceStatic.algorithms.item_pick_first(items, 5)",
    ] {
        assert!(
            written.contains(needle),
            "the lowered document holds `{needle}`:\n{written}"
        );
    }
}

/// The `generate` arguments of Go, which the machine of the scenario needs the module
/// prefix of: it calls an algorithm.
fn go_args() -> Vec<&'static str> {
    vec![
        "generate",
        "-l",
        "go",
        "--go-module-prefix",
        "example.test/generated",
    ]
}

/// Go lowers the machine of the scenario: the variable is `optional.Of` over the
/// machine's own record struct and starts at its absent value, a field is read
/// through the proven read of the variable, a field is written into a copy of the
/// present record that is put back, a list's element is read whole through the
/// runtime's `At`, and a call hands an algorithm the present record and takes its
/// answer back, absent or present, through the adapter.
#[test]
fn go_lowers_the_optional_record_scenario_machine() {
    let (ok, out, written) = run(&go_args(), &[], "static_optional_record.scxml");
    assert!(ok, "Go lowers the machine:\n{out}");
    for needle in [
        // The variable and its start.
        "optional.Of[StaticOptionalRecordItemRecord]",
        "optional.None[StaticOptionalRecordItemRecord]()",
        // A test of presence and a proven read of a field, in a condition and in a
        // value.
        "p.vPick.IsPresent()",
        "p.vPick.Proven().title",
        "p.vPick.Proven().count",
        // A field written into a copy, and the copy put back as the present record.
        "sceRecord := p.vPick.Proven(); sceRecord.count =",
        "sceRecord := p.vPick.Proven(); sceRecord.title =",
        "p.vPick = optional.Some(sceRecord)",
        // A list's element, whole, by the runtime's read of an element.
        "scealgorithm.At(&sceFailure, p.vItems[:], int64(1))",
        // The adapter takes the algorithm's answer into the machine's own record.
        "var out optional.Of[StaticOptionalRecordItemRecord]",
        "out = optional.Some(StaticOptionalRecordItemRecord{",
        // A saved state holds `null` or the record.
        "optional.Wire(p.vPick, func(v StaticOptionalRecordItemRecord) any { return v.ToSaved() })",
    ] {
        assert!(
            written.contains(needle),
            "the Go machine holds `{needle}`:\n{written}"
        );
    }
}

/// Go lowers the algorithm of the scenario: its answer is an optional record, its
/// local starts absent, a record is put into the local whole and the local is
/// tested before it is answered.
#[test]
fn go_lowers_an_algorithm_that_answers_an_optional_record() {
    let (ok, out, written) = run(&go_args(), &[], "algorithm_item_pick_first.scxml");
    assert!(ok, "Go lowers the algorithm:\n{out}");
    for needle in [
        ") optional.Of[",
        "var found optional.Of[",
        "= optional.None[",
        "found = optional.Some(it)",
        "return found",
    ] {
        assert!(
            written.contains(needle),
            "the Go algorithm holds `{needle}`:\n{written}"
        );
    }
}

/// A field of the present value of an optional record an algorithm holds is read
/// through the proven read of its local, by the identifier the payload struct has,
/// and written into a copy of the record that is put back as the present value.
#[test]
fn go_reads_and_writes_a_field_of_an_algorithms_optional_record() {
    let body = r#"<sce:foreach item="it" in="items">
      <sce:if cond="held === null">
        <sce:assign target="held" expr="it"/>
      </sce:if>
    </sce:foreach>
    <sce:if cond="x !== null">
      <sce:return expr="x.value.count"/>
    </sce:if>
    <sce:if cond="held !== null">
      <sce:assign target="held.value.count" expr="7"/>
      <sce:return expr="held.value.count"/>
    </sce:if>
    <sce:return expr="-1"/>"#;
    let (ok, out, written) = run(
        &go_args(),
        &[("algorithm_pick_count.scxml", &algorithm(body))],
        "algorithm_pick_count.scxml",
    );
    assert!(ok, "Go lowers the algorithm:\n{out}");
    for needle in [
        "x optional.Of[",
        "x.IsPresent()",
        "return x.Proven().Count",
        "sceRecord := held.Proven(); sceRecord.Count = 7; held = optional.Some(sceRecord)",
        "return held.Proven().Count",
    ] {
        assert!(
            written.contains(needle),
            "the Go algorithm holds `{needle}`:\n{written}"
        );
    }
}

/// An event schema whose record holds a field that may be absent, a count of days, and
/// one that may be absent and is a bounded text.
const SCHEMA_TASK: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="event-schema" name="schema_task" sce:event-name="task.set">
  <datamodel>
    <data id="id" sce:type="uint32" sce:direction="in"/>
    <data id="due" sce:type="optional&lt;int64&gt;" sce:direction="in"/>
    <data id="note" sce:type="optional&lt;string&gt;" sce:max-size="8" sce:direction="in"/>
  </datamodel>
</scxml>
"#;

/// An algorithm that puts a parameter that may be absent into a local, writes the two
/// optional fields of the present record where a test proves it present, and gives
/// `null` whole to the local.
const ALGORITHM_TASK_TOUCH: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="algorithm" name="task_touch" version="1.0">
  <sce:import kind="event-schema" src="schema_task.scxml" as="Task"/>
  <sce:signature>
    <sce:param name="x" type="optional&lt;record:Task&gt;"/>
    <sce:return type="int32"/>
  </sce:signature>
  <sce:body>
    <sce:var name="held" type="optional&lt;record:Task&gt;" init="null"/>
    <sce:assign target="held" expr="x"/>
    <sce:if cond="held !== null">
      <sce:assign target="held.value.due" expr="3"/>
      <sce:assign target="held.value.note" expr="'ok'"/>
      <sce:assign target="held.value.due" expr="null"/>
    </sce:if>
    <sce:assign target="held" expr="null"/>
    <sce:return expr="-1"/>
  </sce:body>
</scxml>
"#;

/// A field of the present record that may be absent is written as the optional value
/// it is — lifted from a value of its type, a text held to the bound the schema
/// declares, or `null` — and `null` given whole to a local of an optional record is
/// the absent value of the record's type, which an expression cannot name.
#[test]
fn go_writes_the_optional_fields_of_an_algorithms_optional_record() {
    let (ok, out, written) = run(
        &go_args(),
        &[
            ("schema_task.scxml", SCHEMA_TASK),
            ("algorithm_task_touch.scxml", ALGORITHM_TASK_TOUCH),
        ],
        "algorithm_task_touch.scxml",
    );
    assert!(ok, "Go lowers the algorithm:\n{out}");
    for needle in [
        "sceRecord.Due = optional.Some[int64](3)",
        "sceRecord.Note = optional.Some(\"ok\")",
        "sceRecord.Due = optional.None[int64]()",
        "held = optional.None[",
    ] {
        assert!(
            written.contains(needle),
            "the Go algorithm holds `{needle}`:\n{written}"
        );
    }
}

/// Every generated backend lowers the machine of the scenario (docs/adr/0055, step
/// 9): a backend that refused an optional record by name would be found here, and
/// each backend's own spellings are held by its own test.
#[test]
fn every_generated_backend_lowers_the_optional_record_scenario_machine() {
    for args in every_backend() {
        let (ok, out, _) = run(&args, &[], "static_optional_record.scxml");
        assert!(ok, "{args:?} lowers the machine:\n{out}");
    }
}

// ── Where it is read and written ─────────────────────────────────────────

/// A field of the present record is read where a test proves it present, under
/// every construct that proves one: an `<if>` with its `<elseif>` and `<else>`, the
/// right operand of `&&` and `||`, and the branches of a conditional.
#[test]
fn a_field_is_read_where_a_test_proves_the_record_present() {
    lowered(&on_go(
        r#"<if cond="pick !== null">
             <assign location="count" expr="pick.value.count"/>
           </if>
           <if cond="pick === null">
             <assign location="count" expr="0"/>
           <elseif cond="pick.value.count &gt; 1"/>
             <assign location="title" expr="pick.value.title"/>
           <else/>
             <assign location="title" expr="'low'"/>
           </if>
           <assign location="same" expr="pick !== null &amp;&amp; pick.value.count &gt; 1"/>
           <assign location="same" expr="pick === null || pick.value.count &gt; 1"/>
           <assign location="count" expr="pick !== null ? pick.value.count : 0"/>
           <assign location="count" expr="!(pick === null) ? pick.value.count : 0"/>"#,
    ));
}

/// A read nothing proves is `expression/optional-read-unproven`, placed at the read
/// and naming the record and the test that makes it present.
#[test]
fn a_field_is_not_read_where_nothing_proves_the_record_present() {
    let text = on_go(r#"<assign location="title" expr="pick.value.title"/>"#);
    refused(
        &text,
        "expression/optional-read-unproven",
        "pick.value.title",
    );
    let (_, out, _) = run(
        &["check", "-l", "rust"],
        &[("probe.scxml", &text)],
        "probe.scxml",
    );
    assert!(
        out.contains("`pick !== null`"),
        "naming the test that proves it:\n{out}"
    );
    // A record has no `??`, so no default is named for it: the test is the repair.
    assert!(
        out.contains("a record has no default to read it with"),
        "saying a record is read only where the test holds:\n{out}"
    );
    assert!(
        !out.contains("pick ?? <value>"),
        "naming no default for a record:\n{out}"
    );
    // The test of the wrong sense proves nothing where it is true.
    refused(
        &on_go(
            r#"<if cond="pick === null"><assign location="count" expr="pick.value.count"/></if>"#,
        ),
        "expression/optional-read-unproven",
        "pick.value.count",
    );
    // A test in a transition's `cond` proves a variable nowhere in its content: the
    // exit actions and the other transitions of the microstep run between the two.
    refused(
        &statechart(
            "",
            r#"<transition event="go" cond="pick !== null">
                 <assign location="count" expr="pick.value.count"/>
               </transition>"#,
        ),
        "expression/optional-read-unproven",
        "pick.value.count",
    );
}

/// A field is written where a test proves the record present, and two fields one
/// after the other: a write of a field changes the record and not whether it is
/// present.
#[test]
fn a_field_is_written_where_a_test_proves_the_record_present() {
    let written = lowered(&on_go(
        r#"<if cond="pick !== null">
             <assign location="pick.value.count" expr="pick.value.count + 1"/>
             <assign location="pick.value.title" expr="'bumped'"/>
             <assign location="count" expr="1"/>
             <assign location="pick.value.count" expr="2"/>
           </if>"#,
    ));
    // Each write is the object `pick` holds, written again with the field changed.
    assert!(
        written.contains("$SceStatic.set(pick, &apos;title&apos;,")
            && written.contains("$SceStatic.set(pick, &apos;count&apos;,"),
        "each field is written through the library:\n{written}"
    );
}

/// A write nothing proves is refused at the write, naming the record and the
/// test; so is one after the statement that ends the proof.
#[test]
fn a_field_is_not_written_where_nothing_proves_the_record_present() {
    refused(
        &on_go(r#"<assign location="pick.value.count" expr="1"/>"#),
        "expression/unsupported-construct",
        "where no test proves `pick` present",
    );
    // An assignment to the record ends the proof: what it writes may be `null`.
    refused(
        &on_go(
            r#"<if cond="pick !== null">
                 <assign location="pick" expr="null"/>
                 <assign location="pick.value.count" expr="1"/>
               </if>"#,
        ),
        "expression/unsupported-construct",
        "where no test proves `pick` present",
    );
    // So does a write of a record taken whole into it, whatever it is.
    refused(
        &on_go(
            r#"<if cond="pick !== null">
                 <assign location="pick" expr="draft"/>
                 <assign location="count" expr="pick.value.count"/>
               </if>"#,
        ),
        "expression/optional-read-unproven",
        "pick.value.count",
    );
}

/// A field the schema does not declare is no member of the present record.
#[test]
fn the_present_record_has_only_the_fields_of_its_schema() {
    refused(
        &on_go(
            r#"<if cond="pick !== null"><assign location="count" expr="pick.value.nope"/></if>"#,
        ),
        "expression/unknown-member",
        "nope",
    );
}

/// The present record is read through its fields: taken whole as `pick.value` it is
/// no expression (a record is no operand), and no default can be given for an
/// absent one.
#[test]
fn the_present_record_is_no_expression_and_an_absent_one_has_no_default() {
    // Nothing in an expression makes a record, so a whole record is taken by name,
    // and `pick.value` is no name.
    refused(
        &on_go(r#"<if cond="pick !== null"><assign location="draft" expr="pick.value"/></if>"#),
        "scxml/static-datamodel-rule",
        "is taken by name",
    );
    refused(
        &on_go(r#"<if cond="pick !== null"><assign location="count" expr="pick.value"/></if>"#),
        "expression/unsupported-construct",
        "taken whole",
    );
    refused(
        &on_go(r#"<assign location="count" expr="pick ?? 0"/>"#),
        "expression/unsupported-construct",
        "with a default",
    );
    // An assignment to `pick.value` is no assignment: a record is put into `pick`.
    refused(
        &on_go(r#"<assign location="pick.value" expr="draft"/>"#),
        "expression/unsupported-construct",
        "assigned whole",
    );
}

/// Two optional records are not compared: a record is no operand. A test against
/// `null` is the one comparison of a whole record.
#[test]
fn an_optional_record_is_tested_against_null_and_compared_with_nothing_else() {
    refused(
        &on_go(r#"<assign location="same" expr="pick === other"/>"#),
        "expression/unsupported-construct",
        "other than `null`",
    );
    lowered(&on_go(
        r#"<assign location="same" expr="pick === null"/>
           <assign location="same" expr="null !== other"/>"#,
    ));
}

// ── What is put into it ──────────────────────────────────────────────────

/// `null` makes it absent, and a whole record is put into it by the rule a record
/// variable takes one by: a record variable, a payload, a list's element, what an
/// imported algorithm answers, and another optional record.
#[test]
fn a_whole_record_is_put_into_it_as_a_record_variable_takes_one() {
    let text = statechart(
        "",
        r#"<transition event="item.picked">
             <assign location="pick" expr="_event.data"/>
             <assign location="other" expr="pick"/>
           </transition>
           <transition event="go">
             <assign location="pick" expr="draft"/>
             <assign location="pick" expr="items[0]"/>
             <assign location="pick" expr="FirstAtLeast(items, 5)"/>
             <assign location="pick" expr="null"/>
           </transition>"#,
    );
    lowered(&calling_first_at_least(&text));
}

/// A record of another schema is no value of it, and a value that is no record's
/// name is refused, saying which names are taken.
#[test]
fn only_a_record_of_its_schema_is_put_into_it() {
    refused(
        &on_go(r#"<assign location="pick" expr="day"/>"#),
        "scxml/static-datamodel-rule",
        "a whole record of the schema Item is taken by name",
    );
    refused(
        &on_go(r#"<assign location="pick" expr="days[0]"/>"#),
        "scxml/static-datamodel-rule",
        "is a record of the schema Day",
    );
    refused(
        &on_go(r#"<assign location="pick" expr="3"/>"#),
        "scxml/static-datamodel-rule",
        "taken by name",
    );
}

// ── A record a field holds ───────────────────────────────────────────────

/// The payload of `holder.sent`: a record that holds an `Item`, named `Picked` by
/// this document's own import, an `Item` that may be absent, and a `Day`. The shape
/// of the completion of a verification that names a record by `sce:payload`
/// (`static_host_cose.scxml`), whose `payload` is an `optional<record:Note>`.
const SCHEMA_HOLDER: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="event-schema" name="schema_holder" sce:event-name="holder.sent">
  <sce:import kind="event-schema" src="schema_item_pick.scxml" as="Picked"/>
  <sce:import kind="event-schema" src="schema_day.scxml" as="Day"/>
  <datamodel>
    <data id="kept" sce:type="record:Picked" sce:direction="in"/>
    <data id="maybe" sce:type="optional&lt;record:Picked&gt;" sce:direction="in"/>
    <data id="day" sce:type="record:Day" sce:direction="in"/>
  </datamodel>
</scxml>
"#;

/// [`statechart`] importing [`SCHEMA_HOLDER`] as `Holder`, with `body` the content of
/// its transition on `holder.sent`.
fn on_holder(body: &str) -> String {
    statechart(
        "",
        &format!(r#"<transition event="holder.sent">{body}</transition>"#),
    )
    .replace(
        "  <datamodel>",
        "  <sce:import kind=\"event-schema\" src=\"schema_holder.scxml\" as=\"Holder\"/>\n  <datamodel>",
    )
}

/// `sce-codegen <args…>` of [`on_holder`]'s `body`, beside [`SCHEMA_HOLDER`].
fn run_holding(args: &[&str], body: &str) -> (bool, String, String) {
    run(
        args,
        &[
            ("probe.scxml", &on_holder(body)),
            ("schema_holder.scxml", SCHEMA_HOLDER),
        ],
        "probe.scxml",
    )
}

/// A field of a record that holds a record of its schema is taken whole, as a list
/// a place holds is: an optional record into an optional record variable, as it is,
/// and a present record into a record variable and into an optional one, lifted.
/// The field's own document names the record `Picked`, the statechart `Item`: one
/// record document is one record whichever alias names it. Pinned by
/// `Judge::record_field_copy` (`sce-build/src/forge/static_datamodel.rs`) and the
/// lowering's `record_field_copy` (`sce-build/src/forge/static_lowering.rs`).
#[test]
fn a_record_a_field_holds_is_taken_whole() {
    let body = r#"<assign location="pick" expr="_event.data.maybe"/>
           <assign location="other" expr="_event.data.kept"/>
           <assign location="draft" expr="_event.data.kept"/>"#;
    for args in [
        &["lower"][..],
        &["generate", "-l", "rust"],
        &["generate", "-l", "cpp"],
    ] {
        let (ok, out, _) = run_holding(args, body);
        assert!(ok, "{args:?} takes a record a field holds whole:\n{out}");
    }
    // Rust copies the optional record as it is and lifts the present one; no
    // optional record is lifted a second time.
    let (_, out, written) = run_holding(&["generate", "-l", "rust"], body);
    for needle in ["ev.maybe.clone()", "Some(ev.kept.clone())"] {
        assert!(
            written.contains(needle),
            "expected `{needle}` in the Rust machine:\n{out}\n{written}"
        );
    }
    assert!(
        !written.contains("Some(ev.maybe"),
        "the optional record is lifted into a present value:\n{written}"
    );
}

/// A field that holds a record of another schema is refused naming both schemas,
/// and a field that holds an optional record goes only into an optional record: a
/// record variable always holds one.
#[test]
fn a_record_a_field_holds_goes_only_where_its_schema_and_its_absence_fit() {
    for (body, needle) in [
        (
            r#"<assign location="draft" expr="_event.data.maybe"/>"#,
            "which may be absent",
        ),
        (
            r#"<assign location="pick" expr="_event.data.day"/>"#,
            "holds a record of the schema Day, and `pick` holds one of the schema Item",
        ),
        (
            r#"<assign location="draft" expr="_event.data.day"/>"#,
            "holds a record of the schema Day, and `draft` holds one of the schema Item",
        ),
        (
            r#"<assign location="day" expr="_event.data.kept"/>"#,
            "holds a record of the schema Item, and `day` holds one of the schema Day",
        ),
    ] {
        let (ok, out, _) = run_holding(&["check", "-l", "rust"], body);
        assert!(!ok, "expected a refusal of {body}:\n{out}");
        assert!(
            out.contains("scxml/static-datamodel-rule"),
            "expected the code scxml/static-datamodel-rule in:\n{out}"
        );
        assert!(out.contains(needle), "expected `{needle}` in:\n{out}");
    }
}

/// It starts absent: a record is built whole from `<sce:set>` children, which a
/// variable that may hold none has no use for.
#[test]
fn an_optional_record_starts_absent() {
    refused(
        &statechart(
            r#"<data id="late" sce:type="optional&lt;record:Item&gt;" expr="draft"/>"#,
            "",
        ),
        "scxml/static-datamodel-rule",
        "starts absent",
    );
}

/// An optional record is no optional of an optional, and no field of an event
/// schema: the nested form is refused on the `sce:type`, naming what may stand
/// inside.
#[test]
fn an_optional_of_an_optional_record_is_refused() {
    refused(
        &statechart(
            r#"<data id="late" sce:type="optional&lt;optional&lt;record:Item&gt;&gt;" expr="null"/>"#,
            "",
        ),
        "validation/invalid-attribute",
        "optional<record:Item>",
    );
}

// ── An algorithm holds one ───────────────────────────────────────────────

/// An algorithm that takes an optional record `x` and a list of records, keeps one
/// of them in a local `held` that starts absent, and answers the count of `x` where
/// it is present, or of the local, or -1. `body` is what it runs.
fn algorithm(body: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="algorithm" name="pick_count" version="1.0">
  <sce:import kind="event-schema" src="schema_item_pick.scxml" as="Item"/>
  <sce:signature>
    <sce:param name="x" type="optional&lt;record:Item&gt;"/>
    <sce:param name="items" type="list&lt;record:Item&gt;[64]"/>
    <sce:return type="int32"/>
  </sce:signature>
  <sce:body>
    <sce:var name="held" type="optional&lt;record:Item&gt;" init="null"/>
    {body}
  </sce:body>
</scxml>
"#
    )
}

/// The algorithm of [`algorithm`] that keeps the first record of its list in a
/// local that may be absent, reads its parameter and the local where a test proves
/// them present, and writes a field of the local, and the statechart that calls it
/// with a variable that may be absent, with `null` and with a record (which is
/// lifted): `(the algorithm's text, the statechart's text)`.
fn pick_count_documents() -> (String, String) {
    let body = r#"<sce:foreach item="it" in="items">
      <sce:if cond="held === null">
        <sce:assign target="held" expr="it"/>
      </sce:if>
    </sce:foreach>
    <sce:if cond="x !== null">
      <sce:return expr="x.value.count"/>
    </sce:if>
    <sce:if cond="held !== null">
      <sce:assign target="held.value.count" expr="7"/>
      <sce:return expr="held.value.count"/>
    </sce:if>
    <sce:return expr="-1"/>"#;
    let caller = statechart(
        r#"<data id="seen" sce:type="int32" expr="0"/>"#,
        r#"<transition event="go">
             <assign location="seen" expr="PickCount(pick, items)"/>
             <assign location="seen" expr="PickCount(null, items)"/>
             <assign location="seen" expr="PickCount(draft, items)"/>
           </transition>"#,
    )
    .replace(
        "  <datamodel>",
        "  <sce:import kind=\"algorithm\" src=\"algorithm_pick_count.scxml\" as=\"PickCount\"/>\n  <datamodel>",
    );
    (algorithm(body), caller)
}

/// The algorithm of [`algorithm`] is called from a statechart with a variable that
/// may be absent, with `null` and with a record, which is lifted: each argument is
/// held by name, and the Interpreter's lowering hands the function the value the
/// variable holds.
#[test]
fn an_algorithm_takes_an_optional_record_by_name_and_reads_it_where_proven() {
    let (algorithm_text, caller) = pick_count_documents();
    let (ok, out, written) = run(
        &["lower"],
        &[
            ("algorithm_pick_count.scxml", &algorithm_text),
            ("probe.scxml", &caller),
        ],
        "probe.scxml",
    );
    assert!(ok, "the ecmascript lowering lowers the machine:\n{out}");
    // `x.value.count` is the member of the object `x` is, and the field written is
    // the object, written again with that field changed.
    for needle in [
        "x.count",
        "held = $SceStatic.set(held, &apos;count&apos;, 7);",
    ] {
        assert!(
            written.contains(needle),
            "the lowered document holds `{needle}`:\n{written}"
        );
    }
}

/// The body of an algorithm is held to the same rule: a read nothing proves is
/// `expression/optional-read-unproven`, and a write of a field where nothing does is
/// refused at the write.
#[test]
fn an_algorithms_optional_record_is_read_and_written_only_where_proven() {
    let (ok, out, _) = run(
        &["check", "-l", "rust"],
        &[(
            "algorithm_pick_count.scxml",
            &algorithm(r#"<sce:return expr="x.value.count"/>"#),
        )],
        "algorithm_pick_count.scxml",
    );
    assert!(!ok, "an unproven read is refused:\n{out}");
    assert!(
        out.contains("expression/optional-read-unproven") && out.contains("x.value.count"),
        "refused at the read:\n{out}"
    );
    let (ok, out, _) = run(
        &["check", "-l", "rust"],
        &[(
            "algorithm_pick_count.scxml",
            &algorithm(
                r#"<sce:assign target="held.value.count" expr="7"/>
    <sce:return expr="-1"/>"#,
            ),
        )],
        "algorithm_pick_count.scxml",
    );
    assert!(!ok, "an unproven write is refused:\n{out}");
    assert!(
        out.contains("where no test proves `held` present"),
        "refused at the write:\n{out}"
    );
}

/// A record put into an optional record is of its schema: one of another is refused
/// at the statement that puts it.
#[test]
fn an_algorithm_puts_into_an_optional_record_a_record_of_its_schema() {
    let text = algorithm(
        r#"<sce:foreach item="it" in="items">
      <sce:assign target="held" expr="it"/>
    </sce:foreach>
    <sce:return expr="-1"/>"#,
    )
    .replace(
        "  <sce:signature>",
        "  <sce:import kind=\"event-schema\" src=\"schema_day.scxml\" as=\"Day\"/>\n  <sce:signature>",
    )
    .replace("list&lt;record:Item&gt;", "list&lt;record:Day&gt;");
    let (ok, out, _) = run(
        &["check", "-l", "rust"],
        &[("algorithm_pick_count.scxml", &text)],
        "algorithm_pick_count.scxml",
    );
    assert!(!ok, "a record of another schema is refused:\n{out}");
    assert!(
        out.contains("a record of `Day`") && out.contains("optional record of `Item`"),
        "refused naming both schemas:\n{out}"
    );
}

/// An algorithm that holds an optional record is generated by every backend, in its
/// slot and its return (docs/adr/0055, step 9).
#[test]
fn every_generated_backend_generates_an_algorithm_that_holds_an_optional_record() {
    let text = algorithm(r#"<sce:return expr="-1"/>"#);
    for args in every_backend() {
        let (ok, out, _) = run(
            &args,
            &[("algorithm_pick_count.scxml", &text)],
            "algorithm_pick_count.scxml",
        );
        assert!(ok, "{args:?} generates the algorithm:\n{out}");
    }
}

// ── Rust spells it ───────────────────────────────────────────────────────

/// The machine of the scenario is generated for Rust. The variable is an `Option`
/// of the record's own type, started absent; a record is put into it whole as a
/// copy (a clone, the record owning text) from a record variable and from a
/// list's element read by reference; a field of the present record is read through
/// the runtime's `proven_ref` and written in place through `proven_mut`, where a
/// test proves it present; and the optional record an algorithm answers is taken
/// whole, its record copied from the algorithm's into the machine's.
#[test]
fn rust_spells_the_optional_record_scenario_machine() {
    let (ok, out, written) = run(
        &["generate", "-l", "rust"],
        &[],
        "static_optional_record.scxml",
    );
    assert!(ok, "Rust generates the machine:\n{out}");
    for needle in [
        // Held as an `Option` of the record's own type.
        "v_pick: Option<StaticOptionalRecordItemRecord>,",
        "v_found: Option<StaticOptionalRecordItemRecord>,",
        // A record taken whole: from a record variable, from a list's element, and
        // `null`.
        "self.v_pick = Some(self.v_draft.clone());",
        "self.v_pick = Some(sce_forge_runtime::algorithm::at_ref(&self.v_items, 1)?.clone());",
        "self.v_pick = None;",
        // The test, and the read of a field where it proves the record present.
        "self.v_pick.is_some()",
        "self.v_pick.is_none()",
        "sce_forge_runtime::optional::proven_ref(&self.v_pick).count",
        // The write of a field in place, a text held to its bound where the
        // field stands (docs/adr/0175, amendment of 2026-12-09).
        "sce_forge_runtime::optional::proven_mut(&mut self.v_pick).count = ",
        "sce_forge_runtime::optional::proven_mut(&mut self.v_pick).title.assign_within::<6>(\
         &\"bumped\");",
        // The call of the algorithm that answers an optional record.
        "self.v_found = call_FirstAtLeast__v(&self.v_items, 5);",
        "fn call_FirstAtLeast__v(p0: &[StaticOptionalRecordItemRecord], p1: i32) -> \
         Option<StaticOptionalRecordItemRecord>",
        "r.map(|sce_present| StaticOptionalRecordItemRecord { id: sce_present.id, title: \
         sce_present.title.clone(), count: sce_present.count })",
    ] {
        assert!(
            written.contains(needle),
            "the Rust machine holds `{needle}`:\n{written}"
        );
    }
}

/// An algorithm answers an optional record: the return and the local that may be
/// absent are an `Option` of the schema's own struct, started absent, taken whole
/// from a list's element by a copy (the record owns text), and returned as it is.
#[test]
fn rust_holds_an_optional_record_in_an_algorithms_return_and_local() {
    let (ok, out, written) = run(
        &["generate", "-l", "rust"],
        &[],
        "algorithm_item_pick_first.scxml",
    );
    assert!(ok, "Rust generates the algorithm:\n{out}");
    for needle in [
        // The schema's struct holds a text, so the algorithm is generic over the
        // storage it keeps it in (docs/adr/0086, section 16.3).
        "pub fn item_pick_first<SceStorage: ::sce_forge_runtime::portable::ListStorage>(",
        " -> Option<schema_item_pick::SchemaItemPickPayload::<SceStorage>> {",
        "let mut found: Option<schema_item_pick::SchemaItemPickPayload::<SceStorage>> = None;",
        "if found.is_none() && it.count >= least {",
        "found = Some(it.clone());",
        "return found;",
    ] {
        assert!(
            written.contains(needle),
            "the Rust algorithm holds `{needle}`:\n{written}"
        );
    }
}

/// An optional record an algorithm takes is read through a borrow of the optional,
/// and a field of the one it holds is written in place through a mutable one, each
/// where a test proves the record present.
#[test]
fn rust_reads_and_writes_the_present_record_of_an_algorithms_optional_in_place() {
    let (algorithm_text, _) = pick_count_documents();
    let (ok, out, written) = run(
        &["generate", "-l", "rust"],
        &[("algorithm_pick_count.scxml", &algorithm_text)],
        "algorithm_pick_count.scxml",
    );
    assert!(ok, "Rust generates the algorithm:\n{out}");
    for needle in [
        "x: Option<schema_item_pick::SchemaItemPickPayload::<SceStorage>>",
        "if x.is_some() {",
        "return sce_forge_runtime::optional::proven_ref(&x).count;",
        "held = Some(it.clone());",
        "sce_forge_runtime::optional::proven_mut(&mut held).count = 7;",
        "return sce_forge_runtime::optional::proven_ref(&held).count;",
    ] {
        assert!(
            written.contains(needle),
            "the Rust algorithm holds `{needle}`:\n{written}"
        );
    }
}

/// A call hands an algorithm an optional record by the variable that holds one,
/// by `null` and by a record, which is lifted: each way is one adapter, whose
/// parameter is the type the argument is held in, so an optional record variable
/// and a record variable are two adapters and not one that takes either.
#[test]
fn rust_hands_an_algorithm_an_optional_record_by_its_variable_by_null_and_by_a_record() {
    let (algorithm_text, caller) = pick_count_documents();
    let (ok, out, written) = run(
        &["generate", "-l", "rust"],
        &[
            ("algorithm_pick_count.scxml", &algorithm_text),
            ("probe.scxml", &caller),
        ],
        "probe.scxml",
    );
    assert!(ok, "Rust generates the machine:\n{out}");
    for needle in [
        // An optional record variable, lent as the optional it is, its record copied
        // into the algorithm's where it is present.
        "fn call_PickCount__ov(p0: &Option<",
        "call_PickCount__ov(&self.v_pick, &self.v_items)",
        "p0.as_ref().map(|r| schema_item_pick::SchemaItemPickPayload {",
        // The literal `null`, lent as the absent value of the record's own type.
        "fn call_PickCount__nv(p0: &Option<",
        "call_PickCount__nv(&None::<",
        // A record variable, lifted into the present value of the optional.
        "call_PickCount__vv(&self.v_draft, &self.v_items)",
        "Some(schema_item_pick::SchemaItemPickPayload {",
    ] {
        assert!(
            written.contains(needle),
            "the Rust machine holds `{needle}`:\n{written}"
        );
    }
    assert!(
        !written.contains("fn call_PickCount__vv(p0: &Option<"),
        "a record variable is lent as the record it is:\n{written}"
    );
}

/// The text of the fixture `name`.
fn fixture_text(name: &str) -> String {
    std::fs::read_to_string(fixtures().join(name)).expect("a fixture")
}

/// A value that may be absent of a text crosses an algorithm's slots on Rust: a
/// parameter borrows it as an `Option<&str>`, the local and the return own it as an
/// `Option<String>`, and a value taken from one is copied, as a text is.
#[test]
fn rust_holds_an_optional_text_in_an_algorithms_slots() {
    let text = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="algorithm" name="label_of" version="1.0">
  <sce:signature>
    <sce:param name="label" type="optional&lt;string[16]&gt;"/>
    <sce:return type="optional&lt;string[16]&gt;"/>
  </sce:signature>
  <sce:body>
    <sce:var name="kept" type="optional&lt;string[16]&gt;" init="null"/>
    <sce:if cond="label !== null">
      <sce:assign target="kept" expr="label"/>
    </sce:if>
    <sce:return expr="kept"/>
  </sce:body>
</scxml>
"#;
    let (ok, out, written) = run(
        &["generate", "-l", "rust"],
        &[("algorithm_label_of.scxml", text)],
        "algorithm_label_of.scxml",
    );
    assert!(ok, "Rust generates the algorithm:\n{out}");
    for needle in [
        "pub fn label_of(label: Option<&str>) -> Option<String> {",
        "let mut kept: Option<String> = None;",
        "if label.as_deref().is_some() {",
        "kept = label.as_deref().map(str::to_string);",
        "return kept.as_deref().map(str::to_string);",
    ] {
        assert!(
            written.contains(needle),
            "the Rust algorithm holds `{needle}`:\n{written}"
        );
    }
}

/// An algorithm's record whose schema has a field that may be absent — a text, a
/// value of an enum — holds each in the type a present one is held in, under an
/// `Option`: the bounded text the schema declares, and the enum's own type.
#[test]
fn rust_holds_a_record_whose_text_and_enum_fields_may_be_absent() {
    let schema = fixture_text("schema_due.scxml");
    let (ok, out, written) = run(
        &["generate", "-l", "rust"],
        &[("schema_due.scxml", &schema)],
        "schema_due.scxml",
    );
    assert!(ok, "Rust generates the schema's unit:\n{out}");
    for needle in [
        "pub due: Option<i64>,",
        "pub title: Option<::sce_forge_runtime::portable::SceString<16, SceStorage>>,",
        "pub status: Option<",
    ] {
        assert!(
            written.contains(needle),
            "the Rust unit of the schema holds `{needle}`:\n{written}"
        );
    }
}

/// A call hands an algorithm a list of records whose text and enum fields may be
/// absent, and takes an optional text back: an adapter copies a text where it is
/// present into the bounded text the algorithm's record holds, and a value of the
/// enum by the declared name of its variant, and the optional text the algorithm
/// answers is held to the bound of the variable that takes it.
#[test]
fn rust_crosses_an_adapter_with_an_optional_text_and_an_optional_enum_field() {
    let algorithm_text = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="algorithm" name="first_title" version="1.0">
  <sce:import kind="event-schema" src="schema_due.scxml" as="Due"/>
  <sce:import kind="enum" src="enum_item_status.scxml" as="Status"/>
  <sce:signature>
    <sce:param name="items" type="list&lt;record:Due&gt;[64]"/>
    <sce:return type="optional&lt;string[16]&gt;"/>
  </sce:signature>
  <sce:body>
    <sce:var name="found" type="optional&lt;string[16]&gt;" init="null"/>
    <sce:foreach item="d" in="items">
      <sce:if cond="found === null &amp;&amp; d.title !== null">
        <sce:assign target="found" expr="d.title"/>
      </sce:if>
    </sce:foreach>
    <sce:return expr="found"/>
  </sce:body>
</scxml>
"#;
    let caller = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" initial="idle" datamodel="sce-static" name="title_probe">
  <sce:import kind="enum" src="enum_item_status.scxml" as="Status"/>
  <sce:import kind="event-schema" src="schema_due.scxml" as="Due"/>
  <sce:import kind="algorithm" src="algorithm_first_title.scxml" as="FirstTitle"/>
  <datamodel>
    <data id="items" sce:type="list&lt;record:Due&gt;" sce:capacity="3"/>
    <data id="title" sce:type="optional&lt;string&gt;" sce:capacity="16" expr="null"/>
  </datamodel>
  <state id="idle">
    <transition event="go">
      <assign location="title" expr="FirstTitle(items)"/>
    </transition>
  </state>
</scxml>
"#;
    let schema = fixture_text("schema_due.scxml");
    let (ok, out, written) = run(
        &["generate", "-l", "rust"],
        &[
            ("schema_due.scxml", &schema),
            ("algorithm_first_title.scxml", algorithm_text),
            ("probe.scxml", caller),
        ],
        "probe.scxml",
    );
    assert!(ok, "Rust generates the machine:\n{out}");
    for needle in [
        "fn call_FirstTitle__v(p0: &[",
        "-> Option<String> {",
        // The machine's record and the algorithm's hold the text in one type,
        // so the algorithm takes a copy of it as it is (docs/adr/0086, 7.4).
        "title: r.title.clone()",
        "status: match r.status { Some(sce_present) => Some(match sce_present {",
        "Some(::sce_rust_runtime::portable::SceString::<16, SceStorage>::from_text(&sce_present)?)",
    ] {
        assert!(
            written.contains(needle),
            "the Rust machine holds `{needle}`:\n{written}"
        );
    }
    // The algorithm itself reads the optional text of its record as the `&str` it
    // derefs to, and answers the owned copy.
    let (ok, out, written) = run(
        &["generate", "-l", "rust"],
        &[
            ("schema_due.scxml", &schema),
            ("algorithm_first_title.scxml", algorithm_text),
        ],
        "algorithm_first_title.scxml",
    );
    assert!(ok, "Rust generates the algorithm:\n{out}");
    for needle in [
        " -> Option<String> {",
        "d.title.as_deref().is_some()",
        "found = d.title.as_deref().map(str::to_string);",
    ] {
        assert!(
            written.contains(needle),
            "the Rust algorithm holds `{needle}`:\n{written}"
        );
    }
}

/// A byte string that may be absent has no bound in an algorithm's slot, and stays
/// refused by name on Rust, as does a call whose slot is one.
#[test]
fn rust_refuses_an_optional_byte_string_in_an_algorithms_slot_by_name() {
    let text = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="algorithm" name="frame_of" version="1.0">
  <sce:signature>
    <sce:param name="frame" type="optional&lt;bytes[256]&gt;"/>
    <sce:return type="uint8"/>
  </sce:signature>
  <sce:body>
    <sce:return expr="0"/>
  </sce:body>
</scxml>
"#;
    let (ok, out, _) = run(
        &["generate", "-l", "rust"],
        &[("algorithm_frame_of.scxml", text)],
        "algorithm_frame_of.scxml",
    );
    assert!(!ok, "an optional byte string is refused:\n{out}");
    assert!(
        out.contains("generate/unsupported-feature")
            && out.contains("an optional value has no")
            && out.contains("lowering yet"),
        "refused by name:\n{out}"
    );
}

// ── C11 ──────────────────────────────────────────────────────────────────

/// `needles` are each in `written`, the text of what `generate -l c11` wrote.
fn c11_writes(written: &str, needles: &[&str]) {
    for needle in needles {
        assert!(
            written.contains(needle),
            "the generated C holds `{needle}`:\n{written}"
        );
    }
}

/// C11 holds an optional record in the struct `sce/c/forge/optional.h` declares over
/// the machine's own record type, declared beside it, and spells each way the
/// scenario's machine puts a record into it and reads and writes one through it:
/// the starting `null`, a payload, a record variable and a list's element taken
/// whole, a field read and written through `.value` where a test proves it present,
/// and what an algorithm answers (docs/adr/0055, step 9).
#[test]
fn c11_holds_the_optional_record_of_the_scenario_machine_in_the_runtime_struct() {
    let (ok, out, written) = run(
        &["generate", "-l", "c11"],
        &[],
        "static_optional_record.scxml",
    );
    assert!(ok, "C11 lowers the machine:\n{out}");
    c11_writes(
        &written,
        &[
            // The type beside the record it wraps, and the variables of it.
            "SCE_OPTIONAL_DECLARE_RECORD(record_static_optional_record_record_item, \
             static_optional_record_record_item_t)",
            "sce_optional_record_static_optional_record_record_item_t v_pick;",
            "sce_optional_record_static_optional_record_record_item_t v_found;",
            // It starts absent, and a record taken whole is lifted into it, each
            // written where the variable stands (docs/adr/0175, D11): zeroed,
            // and a present one's record written into its value and its flag
            // set.
            "{ memset(&(sm->policy.v_pick), 0, sizeof(sm->policy.v_pick)); }",
            "(sm->policy.v_pick).value = sm->policy.v_draft; (sm->policy.v_pick).present = true; }",
            // A list's element, whole, as a checked index read, tested against
            // the extent of the array the list is held in beside its length.
            "sce_forge_checked_held_index_from_i(&sce_failure_, (int64_t)(",
            // A field is read where a test proves the record present, and its text
            // through the buffer that holds it.
            "sm->policy.v_pick.present",
            "sm->policy.v_pick.value.count",
            "sm->policy.v_pick.value.title.data",
            // ... and written the same way, the flag untouched.
            "sm->policy.v_pick.value.count = ",
            "sce_text_move(sm->policy.v_pick.value.title.data, ",
            // What the algorithm answers: its own optional record, written into
            // the call's storage the machine holds (docs/adr/0175, D11), never a
            // local of the adapter, and copied field by field
            // into the machine's, the one the flag chooses written where the
            // machine holds the adapter's answer, which it reads through the
            // address the adapter answers.
            "call_FirstAtLeast__v(",
            "    sce_optional_record_SchemaItemPickPayload_t r;\n} \
             static_optional_record_call_FirstAtLeast__v_storage_t;",
            "if (s->r.present) { ",
            "(*call_FirstAtLeast__v(",
            "&sm->scratch.answered.call_FirstAtLeast__v",
        ],
    );
    // docs/adr/0175, D11: no constructor hands an optional record through the
    // frame to the place that holds it.
    assert!(
        !written.contains("sce_optional_record_static_optional_record_record_item_none(")
            && !written.contains("sce_optional_record_static_optional_record_record_item_some("),
        "an optional record is written where it stands:\n{written}"
    );
}

/// C11 declares the optional value of an algorithm's own record beside the schema's
/// struct it includes, under a guard every unit that holds one shares, and holds an
/// optional local that starts absent, takes a record by name, is tested and is
/// returned in it (docs/adr/0055, step 9), built where its caller's place stands
/// (docs/adr/0175, D11, `c11_returned_in_place`).
#[test]
fn c11_spells_an_algorithms_optional_record_local_and_return() {
    let (ok, out, written) = run(
        &["generate", "-l", "c11"],
        &[],
        "algorithm_item_pick_first.scxml",
    );
    assert!(ok, "C11 generates the algorithm:\n{out}");
    c11_writes(
        &written,
        &[
            "#ifndef SCE_OPTIONAL_RECORD_SCHEMAITEMPICKPAYLOAD\n\
             #define SCE_OPTIONAL_RECORD_SCHEMAITEMPICKPAYLOAD\n",
            "SCE_OPTIONAL_DECLARE_RECORD(record_SchemaItemPickPayload, SchemaItemPickPayload_t)",
            // docs/adr/0175, D11: the local the algorithm returns is built
            // where its caller's place stands, from its declaration on.
            "{ memset(&((*sce_out_)), 0, sizeof((*sce_out_))); }",
            "!(*sce_out_).present",
            // The record by name is lifted into the place that names the type,
            // its value and its flag written there.
            "((*sce_out_)).value = it; ((*sce_out_)).present = true;",
            "    return;\n}",
        ],
    );
    assert!(
        !written.contains("SchemaItemPickPayload_t found") && !written.contains("= found;"),
        "the local is declared nowhere and returned by no copy:\n{written}"
    );
    assert!(
        !written.contains("= sce_optional_record_SchemaItemPickPayload_none()")
            && !written.contains("= sce_optional_record_SchemaItemPickPayload_some("),
        "no optional record handed back by its constructor:\n{written}"
    );
}

/// An algorithm of C11 that takes an optional record reads a field of it where a
/// test proves it present, writes a number and a text through the present record of
/// a local, and puts a record into the local by name.
#[test]
fn c11_reads_and_writes_the_fields_of_an_algorithms_optional_record() {
    let text = algorithm(
        r#"<sce:foreach item="it" in="items">
      <sce:if cond="held === null">
        <sce:assign target="held" expr="it"/>
      </sce:if>
    </sce:foreach>
    <sce:if cond="x !== null">
      <sce:return expr="x.value.count"/>
    </sce:if>
    <sce:if cond="held !== null">
      <sce:assign target="held.value.count" expr="7"/>
      <sce:assign target="held.value.title" expr="'seven'"/>
      <sce:return expr="held.value.count"/>
    </sce:if>
    <sce:return expr="-1"/>"#,
    );
    let (ok, out, written) = run(
        &["generate", "-l", "c11"],
        &[("algorithm_pick_count.scxml", &text)],
        "algorithm_pick_count.scxml",
    );
    assert!(ok, "C11 generates the algorithm:\n{out}");
    c11_writes(
        &written,
        &[
            // docs/adr/0175, D11: the optional record is lent, and read through
            // the pointer.
            "const sce_optional_record_SchemaItemPickPayload_t *x",
            "return (*x).value.count;",
            "(held).value = it; (held).present = true;",
            "held.value.count = ",
            // A text is filled where the buffer of its bound stands, as a
            // record's field is (docs/adr/0175, D11).
            "(held.value.title).data[sce_at_] = sce_text_[sce_at_];",
        ],
    );
    assert!(
        !written.contains("= sce_static_string_16_of("),
        "no buffer handed back by its fill function:\n{written}"
    );
}

/// A call that hands an algorithm an optional record hands it the optional value of
/// the machine's record whatever holds it: the variable that may be absent as it
/// is, `null` as the absent value, and a record variable lifted — a record variable
/// and an optional one are both `v` in the call's name, so the one adapter serves
/// them, told apart by what the name holds.
#[test]
fn c11_hands_an_algorithm_an_optional_record_whatever_holds_it() {
    let body = r#"<sce:foreach item="it" in="items">
      <sce:if cond="held === null">
        <sce:assign target="held" expr="it"/>
      </sce:if>
    </sce:foreach>
    <sce:if cond="x !== null">
      <sce:return expr="x.value.count"/>
    </sce:if>
    <sce:return expr="-1"/>"#;
    let caller = statechart(
        r#"<data id="seen" sce:type="int32" expr="0"/>"#,
        r#"<transition event="go">
             <assign location="seen" expr="PickCount(pick, items)"/>
             <assign location="seen" expr="PickCount(null, items)"/>
             <assign location="seen" expr="PickCount(draft, items)"/>
           </transition>"#,
    )
    .replace(
        "  <datamodel>",
        "  <sce:import kind=\"algorithm\" src=\"algorithm_pick_count.scxml\" as=\"PickCount\"/>\n  <datamodel>",
    );
    let (ok, out, written) = run(
        &["generate", "-l", "c11"],
        &[
            ("algorithm_pick_count.scxml", &algorithm(body)),
            ("probe.scxml", &caller),
        ],
        "probe.scxml",
    );
    assert!(ok, "C11 lowers the machine:\n{out}");
    c11_writes(
        &written,
        &[
            // One adapter for the optional record variable, one for the record
            // variable and one for `null`.
            "call_PickCount__ov(",
            "call_PickCount__vv(",
            "call_PickCount__nv(",
            // `null` is the absent value, handed as no address; a record
            // variable is lent by its address and lifted by its adapter, and
            // an optional record variable is lent as it is (docs/adr/0175,
            // D11).
            "call_PickCount__nv(NULL,",
            "call_PickCount__vv(&(sm->policy.v_draft),",
            "call_PickCount__ov(&(sm->policy.v_pick),",
        ],
    );
    assert!(
        !written.contains("some(sm->policy.v_pick)"),
        "a variable that may be absent is handed as it is, not lifted:\n{written}"
    );
}

/// A field of a record that may be absent is read as the optional value it is, and
/// its text, once proven present, through the struct that holds it: never as the
/// buffer of a text that is always present (`.title.data`), which the optional
/// value of it is not (docs/adr/0055).
#[test]
fn c11_reads_a_records_optional_text_field_as_an_optional_value() {
    let read = |name: &str| std::fs::read_to_string(fixtures().join(name)).expect(name);
    let machine = read("static_optional.scxml").replacen(
        "<state id=\"tracking\">",
        r#"<state id="tracking">
    <transition event="title.read" type="internal">
      <assign location="same" expr="item.title !== null"/>
      <if cond="item.title !== null">
        <assign location="label" expr="item.title.value"/>
      </if>
      <foreach array="items" item="row">
        <if cond="row.title !== null">
          <assign location="label" expr="row.title.value"/>
        </if>
      </foreach>
    </transition>"#,
        1,
    );
    let (ok, out, written) = run(
        &["generate", "-l", "c11"],
        &[
            ("static_optional.scxml", &machine),
            ("schema_due.scxml", &read("schema_due.scxml")),
            ("schema_due_sent.scxml", &read("schema_due_sent.scxml")),
            ("enum_item_status.scxml", &read("enum_item_status.scxml")),
        ],
        "static_optional.scxml",
    );
    assert!(ok, "C11 lowers the machine:\n{out}");
    c11_writes(
        &written,
        &[
            "sm->policy.v_item.title.present",
            "sm->policy.v_item.title.value.data",
            "row.title.present",
            "row.title.value.data",
        ],
    );
    for wrong in ["v_item.title.data", "row.title.data"] {
        assert!(
            !written.contains(wrong),
            "an optional text is not the buffer of a plain one (`{wrong}`):\n{written}"
        );
    }
}
