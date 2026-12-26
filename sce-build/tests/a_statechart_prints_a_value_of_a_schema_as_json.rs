// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// `<sce:print>` (docs/adr/0185): a value a statechart holds printed as the JSON text
// of its schema into a text place, or why not kept as a record of the standard
// refusal document. Each rule of the statement is refused on its own code and on the
// row of the element (D4, D6), and every lane whose runtime holds no printer refuses
// the machine by name (D8).

use std::path::{Path, PathBuf};
use std::process::Command;

use sce_build::forge::standard_host::HostLane;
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

/// Run `sce-codegen <args…> probe.scxml` with JSON diagnostics, `siblings` written
/// beside the document where its imports resolve, and return `(exit_ok, output)`.
fn run(args: &[&str], doc: &str, siblings: &[(&str, String)]) -> (bool, String) {
    let dir = tempdir().expect("tempdir");
    for (name, text) in siblings {
        std::fs::write(dir.path().join(name), text).expect("write sibling");
    }
    let path = dir.path().join("probe.scxml");
    std::fs::write(&path, doc).expect("write probe");
    let out = Command::new(sce_codegen_bin())
        .arg("--workspace-root")
        .arg(repo_root())
        .arg("--error-format=json")
        .args(args)
        .arg(&path)
        .output()
        .expect("invoke sce-codegen");
    (
        out.status.success(),
        String::from_utf8_lossy(&out.stderr).into_owned() + &String::from_utf8_lossy(&out.stdout),
    )
}

/// An event schema `name`, sent as the event `name` too, of the fields `fields`
/// (`id`, `sce:type`).
fn schema(name: &str, fields: &[(&str, &str)]) -> String {
    let data: String = fields
        .iter()
        .map(|(id, ty)| {
            format!(
                r#"    <data id="{id}" sce:type="{ty}" sce:direction="in"/>
"#
            )
        })
        .collect();
    format!(
        r#"<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="event-schema" name="{name}" sce:event-name="{name}">
  <datamodel>
{data}  </datamodel>
</scxml>
"#
    )
}

/// The files every statechart below imports: `answer`, whose every value has a
/// text of a few dozen bytes and no float; `reading`, which holds a float named
/// `float_field`; and `holder`, a record with a text field to print into.
fn siblings(float_field: &str) -> Vec<(&'static str, String)> {
    vec![
        (
            "answer.scxml",
            schema("answer", &[("title", "string[16]"), ("count", "uint32")]),
        ),
        (
            "reading.scxml",
            schema("reading", &[(float_field, "float64")]),
        ),
        ("holder.scxml", schema("holder", &[("text", "string[600]")])),
    ]
}

/// A statechart whose transition on `event` holds `body`; `datamodel` its data
/// model. The `<sce:print>` a body holds stands on line 25.
fn statechart(datamodel: &str, event: &str, body: &str) -> String {
    format!(
        r#"<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" initial="s" datamodel="{datamodel}" name="probe">
  <sce:import kind="event-schema" src="answer.scxml" as="Answer"/>
  <sce:import kind="event-schema" src="reading.scxml" as="Reading"/>
  <sce:import kind="event-schema" src="holder.scxml" as="Holder"/>
  <sce:import kind="event-schema" src="sce:std/lift/refusal.scxml" as="LiftRefusal"/>
  <datamodel>
    <data id="answer" sce:type="record:Answer">
      <sce:set name="title" expr="'a'"/>
      <sce:set name="count" expr="1"/>
    </data>
    <data id="holder" sce:type="record:Holder">
      <sce:set name="text" expr="''"/>
    </data>
    <data id="reading" sce:type="optional&lt;record:Reading&gt;" expr="null"/>
    <data id="out" sce:type="string[512]" expr="''"/>
    <data id="short" sce:type="string[8]" expr="''"/>
    <data id="count" sce:type="uint32" expr="0"/>
    <data id="why" sce:type="optional&lt;record:LiftRefusal&gt;" expr="null"/>
  </datamodel>
  <state id="s">
    <transition event="{event}" type="internal">
      <!-- the statement -->
{body}
    </transition>
  </state>
</scxml>
"#
    )
}

const PRINT_LINE: u32 = 25;

/// `check` of a `sce-static` statechart whose transition on `event` holds `body`.
fn check(event: &str, body: &str) -> (bool, String) {
    run(
        &["check"],
        &statechart("sce-static", event, body),
        &siblings("value"),
    )
}

/// Assert a refusal carries `code` and is placed on `line`.
fn assert_refused_at(out: &str, code: &str, line: u32) {
    let record = out
        .lines()
        .find(|l| l.contains(&format!("\"code\":\"{code}\"")))
        .unwrap_or_else(|| panic!("expected {code}, got:\n{out}"));
    assert!(
        record.contains(&format!("\"line\":{line},"))
            || record.contains(&format!("\"line\":{line}}}")),
        "{code} must be placed on line {line}:\n{record}"
    );
}

/// A print of `expr` as `schema` into `location`, with `refusal` where it is not
/// empty, on the line [`PRINT_LINE`].
fn print(expr: &str, schema: &str, location: &str, refusal: &str) -> String {
    let refusal = if refusal.is_empty() {
        String::new()
    } else {
        format!(r#" refusal="{refusal}""#)
    };
    format!(r#"      <sce:print expr="{expr}" schema="{schema}" location="{location}"{refusal}/>"#)
}

/// Each shape D6 admits: a record variable and the payload taken whole, into a
/// text variable and into a text field of a record variable; a print the build
/// proves total with no refusal, and a print that may be refused, by its length
/// or by a float, with one. Turns red if the judge refuses any of them.
#[test]
fn a_print_that_keeps_every_rule_is_accepted() {
    for (event, body) in [
        ("answer", print("answer", "Answer", "out", "")),
        ("answer", print("_event.data", "Answer", "holder.text", "")),
        ("answer", print("answer", "Answer", "short", "why")),
        ("reading", print("_event.data", "Reading", "out", "why")),
    ] {
        let (ok, out) = check(event, &body);
        assert!(ok, "{body} keeps every rule:\n{out}");
    }
}

#[test]
fn a_schema_the_document_does_not_import_is_an_invalid_attribute() {
    let (ok, out) = check("answer", &print("answer", "Anwser", "out", ""));
    assert!(!ok);
    assert_refused_at(&out, "validation/invalid-attribute", PRINT_LINE);
    assert!(
        out.contains("Answer"),
        "the candidates name the imports:\n{out}"
    );
}

/// A number, a record of another schema, and a record that may be absent.
/// Turns red if a print reads a value that is not a present value of its schema.
#[test]
fn a_value_that_is_not_a_present_value_of_the_schema_is_a_type_mismatch() {
    for (expr, schema) in [
        ("count", "Answer"),
        ("holder", "Answer"),
        ("reading", "Reading"),
    ] {
        let (ok, out) = check("answer", &print(expr, schema, "out", "why"));
        assert!(!ok, "expr {expr}");
        assert_refused_at(&out, "expression/type-mismatch", PRINT_LINE);
    }
}

/// What a print writes is named by a path of names (docs/adr/0185, D1), so a
/// record read through an index is refused as no such path, and once; the item of
/// a `<foreach>` over the list is a name and is printed. Turns red where an index
/// passes: the read of an element can fail, and a print has no way to say so
/// (docs/adr/0086, section 7.3).
#[test]
fn a_record_read_through_an_index_is_not_printed() {
    let mut siblings = siblings("value");
    let listed = schema("listed", &[("answers", "list&lt;record:Answer&gt;[2]")]).replace(
        "  <datamodel>",
        r#"  <sce:import kind="event-schema" src="answer.scxml" as="Answer"/><datamodel>"#,
    );
    siblings.push(("listed.scxml", listed));
    let holder = r#"<sce:import kind="event-schema" src="holder.scxml" as="Holder"/>"#;
    // The import stands on the holder's line, so the statement stays on its own.
    let imports =
        format!(r#"{holder}<sce:import kind="event-schema" src="listed.scxml" as="Listed"/>"#);
    let doc = |body: &str| statechart("sce-static", "listed", body).replace(holder, &imports);
    let (ok, out) = run(
        &["check"],
        &doc(&print("_event.data.answers[0]", "Answer", "out", "")),
        &siblings,
    );
    assert!(!ok, "a read that can fail is not printed:\n{out}");
    assert_refused_at(&out, "validation/malformed-code-identifier", PRINT_LINE);
    assert!(!out.contains("scxml/static-datamodel-rule"), "{out}");
    let (ok, out) = run(
        &["check"],
        &doc(&format!(
            r#"<foreach array="_event.data.answers" item="one">{}</foreach>"#,
            print("one", "Answer", "out", "")
        )),
        &siblings,
    );
    assert!(ok, "the item of the loop is printed:\n{out}");
}

/// A number, no variable, an optional record, and a text field of the record
/// the statement prints. Turns red if a print may write any of them.
#[test]
fn a_location_that_is_not_a_text_place_outside_the_value_is_refused() {
    for location in ["count", "nothing", "why", "answer.title"] {
        let (ok, out) = check("answer", &print("answer", "Answer", location, ""));
        assert!(!ok, "location {location}");
        assert_refused_at(&out, "validation/print-location", PRINT_LINE);
        assert!(out.contains(&format!("\"actual\":\"{location}\"")), "{out}");
    }
}

/// Another variable's type, no variable at all, and the value printed. Turns
/// red if a print keeps its refusal in any of them.
#[test]
fn a_refusal_that_is_not_the_standard_refusal_record_is_refused() {
    for refusal in ["count", "nothing", "answer"] {
        let (ok, out) = check("answer", &print("answer", "Answer", "short", refusal));
        assert!(!ok, "refusal {refusal}");
        assert_refused_at(&out, "validation/print-location", PRINT_LINE);
        assert!(out.contains(&format!("\"actual\":\"{refusal}\"")), "{out}");
    }
}

/// D4: the build proves a print total exactly when every text fits its place
/// and no value holds a float. Turns red if a total print may name a refusal it
/// never writes, or a print that may be refused names none.
#[test]
fn a_refusal_is_named_exactly_where_the_print_may_be_refused() {
    let (ok, out) = check("answer", &print("answer", "Answer", "out", "why"));
    assert!(!ok, "a total print names no refusal");
    assert_refused_at(&out, "validation/print-refusal", PRINT_LINE);
    assert!(out.contains("is total"), "the refusal says why:\n{out}");
    assert!(out.contains("\"actual\":\"why\""), "{out}");
    for (event, body, why) in [
        (
            "answer",
            print("answer", "Answer", "short", ""),
            "past the 8 bytes",
        ),
        (
            "reading",
            print("_event.data", "Reading", "out", ""),
            "holds a float at `/value`",
        ),
    ] {
        let (ok, out) = check(event, &body);
        assert!(!ok, "{body} may be refused and names no refusal");
        assert_refused_at(&out, "validation/print-refusal", PRINT_LINE);
        assert!(out.contains(why), "the refusal says {why:?}:\n{out}");
    }
}

#[test]
fn a_schema_whose_longest_float_pointer_is_past_the_path_bound_is_refused() {
    // A float field named by 300 bytes makes a pointer of 301, past the 256 of
    // the refusal record's path.
    let long = "f".repeat(300);
    let (ok, out) = run(
        &["check"],
        &statechart(
            "sce-static",
            "reading",
            &print("_event.data", "Reading", "out", "why"),
        ),
        &siblings(&long),
    );
    assert!(!ok);
    assert_refused_at(&out, "validation/lift-path-bound", PRINT_LINE);
    assert!(
        out.contains("<sce:print schema="),
        "the statement is named:\n{out}"
    );
    assert!(out.contains("301 bytes"), "the length is named:\n{out}");
}

#[test]
fn a_print_under_another_data_model_is_refused() {
    let (ok, out) = run(
        &["check"],
        &statechart(
            "ecmascript",
            "answer",
            &print("answer", "Answer", "out", ""),
        ),
        &siblings("value"),
    );
    assert!(!ok);
    assert!(
        out.contains("\"code\":\"scxml/static-datamodel-rule\""),
        "a print exists only under sce-static:\n{out}"
    );
}

/// D8: every lane whose runtime holds no printer, and the Interpreter, refuses a
/// machine that prints by name, on the statement. Turns red if one writes the
/// machine, or refuses it under another code.
#[test]
fn every_lane_but_rust_refuses_a_print_by_name() {
    let doc = statechart(
        "sce-static",
        "answer",
        &print("answer", "Answer", "out", ""),
    );
    let siblings = siblings("value");
    let (ok, out) = run(&["check"], &doc, &siblings);
    assert!(ok, "the document keeps every rule:\n{out}");
    for &language in Language::ALL.iter().filter(|l| **l != Language::Rust) {
        let lane = HostLane::Generated(language).wire_name();
        let (ok, out) = run(&["check", "-l", language.canonical_name()], &doc, &siblings);
        assert!(!ok, "{lane} holds no printer:\n{out}");
        assert_refused_at(&out, "codegen/text-codec-not-served", PRINT_LINE);
        assert!(
            out.contains(&format!(
                "which the {lane} lane does not serve: it is served on rust"
            )),
            "the refusal names the lane and the lanes that serve it:\n{out}"
        );
    }
    let (ok, out) = run(&["lower"], &doc, &siblings);
    assert!(!ok, "the Interpreter holds no printer:\n{out}");
    assert_refused_at(&out, "codegen/text-codec-not-served", PRINT_LINE);
    assert!(
        out.contains("which the interpreter lane does not serve"),
        "the Interpreter refuses it by its own name:\n{out}"
    );
}

/// `generate -l rust` of the `sce-static` statechart whose transition on `event`
/// holds `body`: whether it passed, what it said, and every Rust file it wrote,
/// joined.
fn generate_rust(event: &str, body: &str) -> (bool, String, String) {
    let out_dir = tempdir().expect("an output directory");
    let out = out_dir.path().to_str().expect("a utf-8 path").to_string();
    let (ok, said) = run(
        &["generate", "-l", "rust", "-o", out.as_str()],
        &statechart("sce-static", event, body),
        &siblings("value"),
    );
    let mut written = String::new();
    for entry in std::fs::read_dir(out_dir.path()).expect("read the output") {
        let path = entry.expect("an output file").path();
        if path.extension().is_some_and(|ext| ext == "rs") {
            written.push_str(&std::fs::read_to_string(&path).expect("read a generated file"));
        }
    }
    (ok, said, written)
}

/// The printer's module in the runtime the Rust machine calls.
const JSON: &str = "::sce_forge_runtime::grammar::json";

/// D7: Rust writes a print the build proves total as the total print, with no
/// way to a refusal, through the plan of the schema's binding and the record's
/// presenter. Turns red if the lowering writes the print that may refuse for a
/// total one, or names another plan or presenter.
#[test]
fn rust_writes_a_total_print_with_no_way_to_a_refusal() {
    let (ok, said, written) = generate_rust("answer", &print("answer", "Answer", "out", ""));
    assert!(ok, "Rust serves a print:\n{said}");
    for needle in [
        format!("static SCE_JSON_PLAN_ANSWER: {JSON}::Plan = {JSON}::Plan {{ root: "),
        format!("{JSON}::print_total(&SCE_JSON_PLAN_ANSWER, {JSON}::Show::show(&"),
        format!("impl {JSON}::Present for ProbeAnswerRecord {{"),
        format!("impl {JSON}::Show for ProbeAnswerRecord {{"),
    ] {
        assert!(
            written.contains(&needle),
            "expected `{needle}` in:\n{written}"
        );
    }
    assert!(
        !written.contains(&format!("{JSON}::print_into(")),
        "a total print has no way to a refusal:\n{written}"
    );
}

/// D4 and D7: a print that may be refused is written as the print into its
/// place, its refusal kept as a record of the standard refusal document by both
/// codes; and `_event.data` taken whole is shown by the payload's own presenter,
/// its parts, not by a record the machine may not declare. Turns red if either
/// code has no arm, or the payload is shown by another type.
#[test]
fn rust_writes_a_print_that_may_refuse_with_its_refusal_kept() {
    let (ok, said, written) = generate_rust("answer", &print("answer", "Answer", "short", "why"));
    assert!(ok, "Rust serves a print:\n{said}");
    for needle in [
        format!("{JSON}::print_into(&SCE_JSON_PLAN_ANSWER, {JSON}::Show::show(&"),
        format!("{JSON}::PrintCode::NotInLanguage => "),
        format!("{JSON}::PrintCode::TooLong => "),
        "sce_refusal.bound().and_then(|bound| u32::try_from(bound).ok())".to_string(),
    ] {
        assert!(
            written.contains(&needle),
            "expected `{needle}` in:\n{written}"
        );
    }
    assert!(
        !written.contains(&format!("{JSON}::print_total(")),
        "a print that may be refused is not written as a total one:\n{written}"
    );

    let (ok, said, written) =
        generate_rust("reading", &print("_event.data", "Reading", "out", "why"));
    assert!(ok, "Rust serves a print of a payload:\n{said}");
    for needle in [
        format!("static SCE_JSON_PLAN_READING: {JSON}::Plan"),
        format!("impl {JSON}::Present for ProbeReadingRef {{"),
        format!("{JSON}::print_into(&SCE_JSON_PLAN_READING, "),
    ] {
        assert!(
            written.contains(&needle),
            "expected `{needle}` in:\n{written}"
        );
    }
}
