// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// `datamodel="sce-static"` — SCE's platform-defined, statically typed data
// model (docs/SCE_ACCEPTED_SUBSET.md §2.15).
//
// A variable under it is a native field of the generated machine, so every
// rule here is one a field needs: a declared type, an initial value that
// is a typed expression, an id generated code can spell. Each refusal is
// asserted on its wire code AND on the row it is placed on, because a
// refusal on the wrong line sends the author to the wrong element.
//
// The last cases pin the other half of the model's first step: until a
// backend's templates lower it, generation refuses it for that backend
// rather than handing forge-language expressions to a script engine.

use crate::common;
use crate::common::static_fixtures;

use std::cell::Cell;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::OnceLock;

use sce_build::forge::codegen_matrix::{emitting, emitting_in_part};
use sce_build::forge::model::{ForgeKind, SceType};
use sce_build::forge::value_type::{
    TypeOf, WrittenType, DECIMAL_LANDING, INDUCTIVE_LANDING, JSON_OBJECT_LANDING, MAP_LANDING,
};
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

/// Run `sce-codegen <args…> <doc>` with JSON diagnostics and return
/// `(exit_ok, stdout + stderr)`. `check` with no `--language` fails only
/// on the document axis; `check -l X` fails on X's backend axis too.
fn run(args: &[&str], doc: &str) -> (bool, String) {
    run_beside(args, doc, &[])
}

/// [`run`], with `siblings` — `(file name, text)` — written beside the
/// document, where its `<sce:import src>`s resolve.
fn run_beside(args: &[&str], doc: &str, siblings: &[(&str, &str)]) -> (bool, String) {
    let dir = tempdir().expect("tempdir");
    for (name, text) in siblings {
        std::fs::write(dir.path().join(name), text).expect("write sibling");
    }
    let path = dir.path().join("probe.scxml");
    std::fs::write(&path, doc).expect("write probe");
    run_at(args, &path)
}

thread_local! {
    /// How many times this thread started the generator ([`run_at`]).
    static STARTS: Cell<usize> = const { Cell::new(0) };
}

/// [`run`] of the document at `path`, which is read where it lies: a file, or the
/// `sce:std/...` name of a document of the standard library.
fn run_at(args: &[&str], path: &Path) -> (bool, String) {
    STARTS.set(STARTS.get() + 1);
    let out = Command::new(sce_codegen_bin())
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

/// The text of every C source `generate -l c` wrote into `dir`, joined.
fn generated_c(dir: &std::path::Path) -> String {
    generated_with(dir, "c")
}

/// Every generated header in `dir`, concatenated.
fn generated_h(dir: &std::path::Path) -> String {
    generated_with(dir, "h")
}

/// Every generated file in `dir` whose extension is `extension`, concatenated.
fn generated_with(dir: &std::path::Path, extension: &str) -> String {
    let mut text = String::new();
    for entry in std::fs::read_dir(dir).expect("the output directory") {
        let path = entry.expect("an entry").path();
        if path.extension().is_some_and(|e| e == extension) {
            text.push_str(&std::fs::read_to_string(&path).expect("a generated file"));
        }
    }
    text
}

/// Whether `source` writes a join of `capacity` bytes whose first part is
/// `first` into the buffer the machine holds for joins, at the offset its
/// statement gave it, and writes no join into a buffer on the stack
/// (docs/adr/0175, D11).
fn joins_into_the_machine(source: &str, capacity: usize, first: &str) -> bool {
    let head = "SCE_FORGE_CONCAT(&sm->scratch.joined[";
    let written = source.match_indices(head).any(|(at, _)| {
        let rest = &source[at + head.len()..];
        let digits = rest.chars().take_while(char::is_ascii_digit).count();
        digits > 0 && rest[digits..].starts_with(&format!("], {capacity}, {first}"))
    });
    written && !source.contains("SCE_FORGE_CONCAT((char[")
}

/// A statechart with the given `datamodel` value and `<datamodel>` body.
/// The `<datamodel>` opens on line 4, so its first child is on line 5.
fn doc(datamodel: &str, data: &str) -> String {
    format!(
        r##"<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" initial="s" datamodel="{datamodel}">
  <datamodel>
    {data}
  </datamodel>
  <state id="s"><transition event="go" target="done"/></state>
  <final id="done"/>
</scxml>
"##
    )
}

/// Assert a refusal carries `code` and is placed on `line`.
fn assert_refused_at(out: &str, code: &str, line: u32) {
    let record = out
        .lines()
        .find(|l| l.contains(&format!("\"code\":\"{code}\"")))
        .unwrap_or_else(|| panic!("expected {code}, got:\n{out}"));
    // A refusal placed on a row alone (an import) carries no column.
    assert!(
        record.contains(&format!("\"line\":{line},"))
            || record.contains(&format!("\"line\":{line}}}")),
        "{code} must be placed on line {line}:\n{record}"
    );
}

#[test]
fn a_typed_variable_is_accepted_under_the_static_data_model() {
    let (ok, out) = run(
        &["check"],
        &doc(
            "sce-static",
            r#"<data id="count" sce:type="uint32" expr="0"/>"#,
        ),
    );
    assert!(ok, "a typed <data> is what sce-static asks for:\n{out}");
}

#[test]
fn an_untyped_variable_is_refused_on_its_own_line() {
    let (ok, out) = run(
        &["check"],
        &doc("sce-static", r#"<data id="count" expr="0"/>"#),
    );
    assert!(!ok, "a <data> with no sce:type must be refused:\n{out}");
    assert_refused_at(&out, "scxml/static-datamodel-rule", 5);
}

#[test]
fn a_variable_read_from_src_is_refused() {
    let (ok, out) = run(
        &["check"],
        &doc(
            "sce-static",
            r#"<data id="count" sce:type="uint32" src="count.json"/>"#,
        ),
    );
    assert!(!ok, "src has no type to give a field:\n{out}");
    assert_refused_at(&out, "scxml/static-datamodel-rule", 5);
    assert!(
        out.contains("count.json"),
        "`actual` is the src as written:\n{out}"
    );
}

#[test]
fn a_variable_with_in_line_content_is_refused() {
    let (ok, out) = run(
        &["check"],
        &doc(
            "sce-static",
            r#"<data id="count" sce:type="uint32">7</data>"#,
        ),
    );
    assert!(!ok, "in-line content has no type to give a field:\n{out}");
    assert_refused_at(&out, "scxml/static-datamodel-rule", 5);
}

#[test]
fn script_text_is_refused_under_the_static_data_model() {
    let (ok, out) = run(
        &["check"],
        r##"<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="s"
       datamodel="sce-static">
  <state id="s">
    <onentry><script>x = 1</script></onentry>
    <transition event="go" target="done"/>
  </state>
  <final id="done"/>
</scxml>
"##,
    );
    assert!(!ok, "script text needs a scripting language:\n{out}");
    assert_refused_at(&out, "scxml/static-datamodel-rule", 5);
}

#[test]
fn a_declared_type_under_ecmascript_is_the_authoring_io_declaration() {
    // Under `ecmascript`, `sce:type` with `sce:direction` is the typed
    // input/output declaration the authoring tool drives a statechart
    // through. The first cut of this model refused it as unread, and the
    // authoring suite's run-driven cases went red in CI: the attribute was
    // read, only not by the generator.
    let (ok, out) = run(
        &["check"],
        &doc(
            "ecmascript",
            r#"<data id="count" sce:type="int32" sce:direction="out" expr="0"/>"#,
        ),
    );
    assert!(ok, "the authoring I/O declaration is admitted:\n{out}");
}

#[test]
fn a_misspelled_type_is_refused_on_its_line() {
    // The XSD admits any word of the type alphabet in `sce:type`
    // (docs/adr/0086, section 1), so whether or not the build loads the XSD
    // the one type grammar's reader answers: refused, on the attribute's
    // line, naming what was written, with the types it could have named.
    let (ok, out) = run(
        &["check"],
        &doc(
            "sce-static",
            r#"<data id="count" sce:type="uint33" expr="0"/>"#,
        ),
    );
    assert!(!ok, "uint33 is no type:\n{out}");
    let record = out
        .lines()
        .find(|l| l.contains("\"code\":\"validation/invalid-attribute\""))
        .unwrap_or_else(|| panic!("expected a type refusal, got:\n{out}"));
    assert!(
        record.contains("\"line\":5") && record.contains("uint33"),
        "the refusal names `uint33` on line 5:\n{record}"
    );
}

#[test]
fn a_variable_id_is_held_to_the_code_identifier_grammar() {
    // `raw-value` is a valid xs:ID and so a valid statechart <data id>;
    // under sce-static it names a field, and `-` is an operator in every
    // target language.
    let (ok, out) = run(
        &["check"],
        &doc(
            "sce-static",
            r#"<data id="raw-value" sce:type="uint32" expr="0"/>"#,
        ),
    );
    assert!(!ok, "a field cannot be spelled `raw-value`:\n{out}");
    assert!(
        out.contains("validation/malformed-code-identifier"),
        "expected the code-identifier refusal, got:\n{out}"
    );
}

#[test]
fn the_same_id_is_admitted_under_ecmascript() {
    // The grammar is widened only where the id reaches generated code.
    let (ok, out) = run(
        &["check"],
        &doc("ecmascript", r#"<data id="raw-value" expr="0"/>"#),
    );
    assert!(ok, "an ecmascript <data id> stays an xs:ID:\n{out}");
}

#[test]
fn cpp_names_each_construct_it_does_not_lower_yet() {
    // C++ lowers scalar, enum, record and list variables, guards, `<assign>`,
    // `<if>`, `<foreach>`, `<log>`, `In()`, host actions, an event's typed
    // payload, a call of an imported algorithm, a final's `<donedata>` and an
    // `<invoke type="scxml">`. What is past that is refused by name where the
    // document is read, not left as an undefined name in the generated code.
    // A byte string is refused by name for each language that does not hold it
    // yet by `a_language_holds_a_byte_string_or_refuses_it_by_name`, which a
    // language leaves by changing its row, so it is not asked here.
    let host_invoke = machine(
        r#"<state id="s">
    <invoke type="x-sce-host" id="h"><param name="k" expr="count"/></invoke>
    <transition event="done.invoke.h" target="done"/>
  </state>"#,
    );
    let cases = [("a host-run <invoke>", host_invoke, "a host-run <invoke>")];
    // C++, Go and Python start a scxml child and refuse the rest by name.
    for (lang, name) in [("cpp", "C++"), ("go", "Go"), ("python", "Python")] {
        for (what, document, names) in &cases {
            let (ok, out) = run(
                &["check", "-l", lang, "--go-module-prefix", "x/y"],
                document,
            );
            assert!(
                !ok,
                "{lang}, {what}: {name} has no lowering for it yet:\n{out}"
            );
            assert!(
                out.contains("generate/unsupported-feature")
                    && out.contains(&format!("no {name} lowering yet")),
                "{lang}, {what}: expected the unsupported-feature refusal naming {name}:\n{out}"
            );
            assert!(
                out.contains(names),
                "{lang}, {what}: it names the construct:\n{out}"
            );
        }
    }
}

#[test]
fn c11_names_each_construct_it_does_not_lower_yet() {
    // C lowers integer, bool, enum, bounded string and 64-bit real variables,
    // records of numbers, bools and enums, lists of integers, bools and such records with
    // `<sce:append>`, `<sce:clear>` and `<foreach>`, guards, `<assign>`,
    // `<if>`, `<log>`, `<raise>`, `In()`, `<cancel>`, an event's typed payload of
    // numbers, bools, strings and enums, a call of an imported algorithm, a host action
    // whose arguments are typed expressions of them, the `<param>`s of a final's
    // `<donedata>` (and its inline `<content>`) and of a `<send>` to the machine's
    // own processor or to one the host is declared to serve (and the literal
    // `<content>` of one), an `<invoke type="scxml">` handing numbers,
    // bools and strings, and an `<invoke>` the host is declared to serve. A 32-bit
    // real, alone or in a list, is a `float` the wire writes as the double it
    // widens to. What is
    // past that — a record with a string field or a 32-bit real field, a
    // `<send>` to a processor no host is
    // declared to serve, an `<invoke>` of a type none is, a `<param>` name that
    // repeats — is refused by
    // name where the document is read, not left as an undefined name in the
    // generated code. A byte string, in a variable, a record or a payload, is
    // refused for every language until each holds it, which
    // `a_language_holds_a_byte_string_or_refuses_it_by_name` judges from one table.
    let cases = [
        (
            "a host-run <invoke>",
            machine(
                r#"<state id="s">
    <invoke type="x-sce-host" id="h"><param name="k" expr="count"/></invoke>
    <transition event="done.invoke.h" target="done"/>
  </state>"#,
            ),
            "a host-run <invoke>",
        ),
        (
            "a <send> to a processor no host is declared to serve",
            machine(
                r#"<state id="s"><onentry><send type="x-sce-host" event="x"><param name="k" expr="count"/></send></onentry></state>"#,
            ),
            "a <send> of type `x-sce-host`",
        ),
    ];
    for (what, document, names) in &cases {
        let (ok, out) = run(&["check", "-l", "c11"], document);
        assert!(!ok, "{what}: C has no lowering for it yet:\n{out}");
        assert!(
            out.contains("generate/unsupported-feature") && out.contains("no C11 lowering yet"),
            "{what}: expected the unsupported-feature refusal naming C11:\n{out}"
        );
        // The refusal quotes the construct inside a JSON string.
        let quoted = names.replace('"', "\\\"");
        assert!(
            out.contains(&quoted) || out.contains(names),
            "{what}: it names the construct `{names}`:\n{out}"
        );
    }
}

/// The languages that lower a `sce-static` document, each of which holds a record's
/// `string` field within the bound its schema declares (docs/adr/0005, decision 1).
/// Go is checked with a module prefix, which it needs to write its imports.
fn record_string_field() -> impl Iterator<Item = &'static str> {
    emitting(ForgeKind::Statechart).map(|language| language.canonical_name())
}

/// `check -l <lang>` of `document`, with what that language needs to read it.
fn check_in(lang: &str, document: &str, siblings: &[(&str, &str)]) -> (bool, String) {
    run_beside(&check_args(lang), document, siblings)
}

/// A document that holds `data` (a `<data>` element of a record or a list of
/// records of `schema_label.scxml`) and does nothing else.
fn holding_label(data: &str) -> String {
    format!(
        r##"<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" initial="idle" datamodel="sce-static">
  <sce:import kind="event-schema" src="schema_label.scxml" as="Label"/>
  <datamodel>
    {data}
  </datamodel>
  <state id="idle"/>
</scxml>
"##
    )
}

/// The schema of `holding_label`: a small integer and a string, whose bound is
/// `max_size` (`sce:max-size="8"`), or none when that is empty.
fn label_schema(max_size: &str) -> String {
    format!(
        r##"<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="event-schema" name="schema_label" sce:event-name="label.taken">
  <datamodel>
    <data id="sensor" sce:type="uint8" sce:direction="in"/>
    <data id="label" sce:type="string" {max_size} sce:direction="in"/>
  </datamodel>
</scxml>
"##
    )
}

/// The two ways a record is declared: a variable built whole, and a list.
fn labelled_documents() -> [(&'static str, String); 2] {
    [
        (
            "a record variable",
            holding_label(
                r#"<data id="last" sce:type="record:Label" sce:direction="out">
      <sce:set name="sensor" expr="1"/>
      <sce:set name="label" expr="'a'"/>
    </data>"#,
            ),
        ),
        (
            "a list of records",
            holding_label(
                r#"<data id="labels" sce:type="list&lt;record:Label&gt;" sce:capacity="4" sce:direction="out"/>"#,
            ),
        ),
    ]
}

#[test]
fn every_language_holds_a_record_string_field() {
    // Measured 2026-10-06, before any language held the field: `check` answered
    // ok for Rust, Kotlin, Go, C++ and Python, and Rust wrote
    // `#[derive(Clone, Copy)]` over a `String` field, which does not compile
    // (E0204); only C11 refused. The six now lower it, each as the value its
    // language holds a string in: `static_record_string` is replayed on all.
    let schema = label_schema(r#"sce:max-size="8""#);
    let siblings = [("schema_label.scxml", schema.as_str())];
    for (held, document) in &labelled_documents() {
        for lang in record_string_field() {
            let (ok, out) = check_in(lang, document, &siblings);
            assert!(ok, "{lang}, {held}: it lowers the field:\n{out}");
        }
    }
}

#[test]
fn a_record_string_field_the_schema_does_not_bound_is_refused_by_every_language() {
    // No default stands in for a bound the author did not write: the machine
    // would fail a value at run time for a limit nobody declared. A text that
    // states no bound is no type of the language (docs/adr/0086, section 1.4), so
    // the schema is refused where it is read, at the type, the same wherever the
    // record would be held.
    let schema = label_schema("");
    let siblings = [("schema_label.scxml", schema.as_str())];
    for (held, document) in &labelled_documents() {
        for lang in record_string_field() {
            let (ok, out) = check_in(lang, document, &siblings);
            assert!(!ok, "{lang}, {held}: the field has no bound:\n{out}");
            assert!(
                out.contains("validation/attribute-rule-violated")
                    && out.contains("`string` has no bound"),
                "{lang}, {held}: expected the refusal at the field's type:\n{out}"
            );
        }
    }
}

#[test]
fn a_record_string_field_starts_at_a_literal_that_fits_its_bound() {
    // The machine is built with no error to raise, as for a string variable:
    // the field starts at a literal of at most the bound's UTF-8 bytes.
    let schema = label_schema(r#"sce:max-size="8""#);
    let siblings = [("schema_label.scxml", schema.as_str())];
    for (what, label, expected) in [
        ("nine bytes", "'123456789'", "past the sce:max-size of 8"),
        // Counted in bytes: four characters, nine bytes (2 + 3 + 2 + 2).
        (
            "nine bytes in four characters",
            "'é€éé'",
            "past the sce:max-size of 8",
        ),
        (
            "a value computed",
            "'a' + 'b'",
            "starts at a string literal",
        ),
    ] {
        let document = holding_label(&format!(
            r#"<data id="last" sce:type="record:Label" sce:direction="out">
      <sce:set name="sensor" expr="1"/>
      <sce:set name="label" expr="{label}"/>
    </data>"#
        ));
        for lang in record_string_field() {
            let (ok, out) = check_in(lang, &document, &siblings);
            assert!(
                !ok,
                "{lang}, {what}: the field starts past its bound:\n{out}"
            );
            assert!(
                out.contains("scxml/static-datamodel-rule") && out.contains(expected),
                "{lang}, {what}: expected `{expected}`:\n{out}"
            );
        }
    }
    // Eight bytes in three characters (2 + 3 + 3) fit: the bound counts bytes.
    let fits = holding_label(
        r#"<data id="last" sce:type="record:Label" sce:direction="out">
      <sce:set name="sensor" expr="1"/>
      <sce:set name="label" expr="'é€€'"/>
    </data>"#,
    );
    for lang in record_string_field() {
        let (ok, out) = check_in(lang, &fits, &siblings);
        assert!(ok, "{lang}: eight bytes fit a bound of eight:\n{out}");
    }
}

/// The generated languages, as `check_in` names them. Every one holds a byte string
/// in every place a `sce-static` document can put one (docs/adr/0005, decision 2):
/// a variable, a record's field, a typed payload's field and a `<param>`. The
/// staging that said which language held which place — a refusal by name, lifted
/// by the commit that lowered the place — was removed when the last of them did.
fn bytes_languages() -> impl Iterator<Item = &'static str> {
    emitting(ForgeKind::Statechart).map(|language| language.canonical_name())
}

/// The schema of a record with a byte-string field, bounded by `max_size`
/// (`sce:max-size="8"`), or by none when that is empty.
fn frame_schema(max_size: &str) -> String {
    format!(
        r##"<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="event-schema" name="schema_frame" sce:event-name="frame.taken">
  <datamodel>
    <data id="sensor" sce:type="uint8" sce:direction="in"/>
    <data id="frame" sce:type="bytes" {max_size} sce:direction="in"/>
  </datamodel>
</scxml>
"##
    )
}

/// A document that holds `data` of `schema_frame.scxml` and does nothing else.
fn holding_frame(data: &str) -> String {
    format!(
        r##"<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" initial="idle" datamodel="sce-static">
  <sce:import kind="event-schema" src="schema_frame.scxml" as="Frame"/>
  <datamodel>
    {data}
  </datamodel>
  <state id="idle"/>
</scxml>
"##
    )
}

/// A document that holds a byte string in one place.
struct ByteDocument {
    what: &'static str,
    document: String,
}

#[test]
fn every_language_holds_a_byte_string_in_every_place() {
    // Measured 2026-10-06, before any language held one: a bytes variable with
    // no capacity was accepted by Rust and Kotlin, and a record with a bytes
    // field by Rust, Kotlin, Go, C++ and Python, while Rust wrote
    // `#[derive(Clone, Copy)]` over a `Vec<u8>` (E0204). Each language was then
    // refused by name at each place it had not lowered, until it did; this is
    // what is left when none is.
    let schema = frame_schema(r#"sce:max-size="8""#);
    let siblings = [("schema_frame.scxml", schema.as_str())];
    let payload = r##"<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" initial="idle" datamodel="sce-static">
  <sce:import kind="event-schema" src="schema_frame.scxml" as="Frame"/>
  <datamodel><data id="count" sce:type="uint32" expr="0"/></datamodel>
  <state id="idle"><transition event="frame.taken" cond="_event.data.sensor &gt; 1" target="done"/></state>
  <final id="done"/>
</scxml>
"##;
    let wired = r##"<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" initial="idle" datamodel="sce-static">
  <datamodel><data id="held" sce:type="bytes" sce:capacity="8" expr="'ab'"/></datamodel>
  <state id="idle">
    <transition event="go" type="internal"><send event="sent"><param name="frame" expr="held"/></send></transition>
  </state>
</scxml>
"##;
    let documents = [
        ByteDocument {
            what: "a bytes variable",
            document: holding_frame(
                r#"<data id="frame" sce:type="bytes" sce:capacity="8" expr="'ab'"/>"#,
            ),
        },
        ByteDocument {
            what: "a record with a bytes field",
            document: holding_frame(
                r#"<data id="last" sce:type="record:Frame" sce:direction="out">
      <sce:set name="sensor" expr="1"/>
      <sce:set name="frame" expr="'ab'"/>
    </data>"#,
            ),
        },
        ByteDocument {
            what: "a transition on an event whose payload carries bytes",
            document: payload.to_string(),
        },
        ByteDocument {
            what: "a bytes variable as a <param>",
            document: wired.to_string(),
        },
    ];
    for ByteDocument { what, document } in &documents {
        for lang in bytes_languages() {
            let (ok, out) = check_in(lang, document, &siblings);
            assert!(ok, "{lang}, {what}: it lowers the value:\n{out}");
        }
    }
}

#[test]
fn a_byte_string_with_no_bound_is_refused_by_every_language() {
    // No default stands in for a bound the author did not write, as for a string
    // (docs/adr/0005, decision 2). A variable's is the data model's refusal; a
    // schema's byte string that states no bound is no type of the language
    // (docs/adr/0086, section 1.4), refused where the schema is read, so the same
    // wherever the value would be held.
    let unbounded_schema = frame_schema("");
    let siblings = [("schema_frame.scxml", unbounded_schema.as_str())];
    let bounded_schema = frame_schema(r#"sce:max-size="8""#);
    let bounded_siblings = [("schema_frame.scxml", bounded_schema.as_str())];
    let documents = [
        (
            "a bytes variable",
            holding_frame(r#"<data id="frame" sce:type="bytes" expr="'ab'"/>"#),
            &bounded_siblings,
            "a bytes variable declares the most bytes it holds in its type",
        ),
        (
            "a record with a bytes field",
            holding_frame(
                r#"<data id="last" sce:type="record:Frame" sce:direction="out">
      <sce:set name="sensor" expr="1"/>
      <sce:set name="frame" expr="'ab'"/>
    </data>"#,
            ),
            &siblings,
            "`bytes` has no bound",
        ),
    ];
    for (held, document, beside, expected) in &documents {
        for lang in bytes_languages() {
            let (ok, out) = check_in(lang, document, *beside);
            assert!(!ok, "{lang}, {held}: the value has no bound:\n{out}");
            assert!(
                out.contains(expected),
                "{lang}, {held}: expected `{expected}`:\n{out}"
            );
        }
    }
}

#[test]
fn a_byte_string_starts_at_printable_ascii_that_fits_its_bound() {
    // The machine is built with no error to raise, so a byte string starts at a
    // literal of at most its bound, and of the printable ASCII whose bytes every
    // engine spells alike.
    let schema = frame_schema(r#"sce:max-size="4""#);
    let siblings = [("schema_frame.scxml", schema.as_str())];
    for (what, literal, expected) in [
        ("five bytes", "'abcde'", "past the sce:capacity of 4"),
        ("a character past ASCII", "'é'", "printable ASCII"),
        (
            "a value computed",
            "'a' + 'b'",
            "starts at a string literal",
        ),
    ] {
        let document = holding_frame(&format!(
            r#"<data id="frame" sce:type="bytes" sce:capacity="4" expr="{literal}"/>"#
        ));
        for lang in bytes_languages() {
            let (ok, out) = check_in(lang, &document, &siblings);
            assert!(
                !ok,
                "{lang}, {what}: the value starts past its bound:\n{out}"
            );
            assert!(
                out.contains("scxml/static-datamodel-rule") && out.contains(expected),
                "{lang}, {what}: expected `{expected}`:\n{out}"
            );
        }
    }
}

#[test]
fn a_text_stands_for_bytes_as_its_utf8_in_every_language() {
    // A text stands where bytes are declared, as the bytes of its UTF-8
    // (SCE_FORGE.md §3.4, "Typing convention"): a literal of printable ASCII as
    // the constant of its bytes, and a variable's text, a join, a literal past
    // ASCII and either arm of a conditional as the bytes the language's text
    // holds, which every language writes into the byte string's place.
    let assigning = |value: &str| {
        format!(
            r##"<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" initial="s" datamodel="sce-static">
  <datamodel>
    <data id="frame" sce:type="bytes" sce:capacity="8" expr="'ab'"/>
    <data id="tail" sce:type="bytes" sce:capacity="8" expr="'cd'"/>
    <data id="title" sce:type="string" sce:capacity="8" expr="'ef'"/>
    <data id="flag" sce:type="bool" expr="false"/>
  </datamodel>
  <state id="s">
    <transition event="go" type="internal"><assign location="frame" expr="{value}"/></transition>
  </state>
</scxml>
"##
        )
    };
    for lang in bytes_languages() {
        for value in [
            "'xy'",
            "tail",
            "flag ? 'xy' : 'zw'",
            "flag ? 'xy' : tail",
            "title",
            "'x' + 'y'",
            "title + 'z'",
            "'é'",
            "flag ? 'xy' : title",
        ] {
            let (ok, out) = check_in(lang, &assigning(value), &[]);
            assert!(ok, "{lang}, `{value}` stands for bytes:\n{out}");
        }
    }
}

#[test]
fn a_payload_enum_field_the_document_does_not_import_is_held_by_its_document_in_every_language() {
    // Measured 2026-10-04: Rust, Go, Kotlin, Python and C++ stopped with a panic
    // (exit 101, "SceType::Enum(alias='ViewMode') reached a context built by
    // LangCtx::primitive") on a transition that reads `_event.data.zoom` of an
    // event whose schema also declares `layout`, an enum. The typed channel
    // holds every field its schema declares, in the machine's own type for the
    // enum; the document was then made to import the enum under the alias the
    // schema writes, and refused by name where it did not. Measured 2026-10-21,
    // that refusal stopped a document that names no variant of the enum, for an
    // alias it never wrote.
    //
    // The field holds the enum document the schema imports (docs/adr/0054), so
    // the machine declares its type for that document whether or not the
    // document imports it, named from the document's own name (`view_mode`):
    // every language generates the machine, and holds the field in that type.
    let fixtures = repo_root().join("sce-build/tests/fixtures/static_datamodel");
    let siblings: Vec<(String, String)> = ["schema_view.scxml", "enum_view_mode.scxml"]
        .iter()
        .map(|name| {
            (
                (*name).to_string(),
                std::fs::read_to_string(fixtures.join(name)).expect("a fixture"),
            )
        })
        .collect();
    let siblings: Vec<(&str, &str)> = siblings
        .iter()
        .map(|(name, text)| (name.as_str(), text.as_str()))
        .collect();
    let document = r##"<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" initial="s" datamodel="sce-static">
  <sce:import kind="event-schema" src="schema_view.scxml" as="View"/>
  <datamodel><data id="zoom" sce:type="uint8" expr="0" sce:direction="out"/></datamodel>
  <state id="s">
    <transition event="view.shown" type="internal">
      <assign location="zoom" expr="_event.data.zoom"/>
    </transition>
  </state>
</scxml>
"##;
    for language in emitting(ForgeKind::Statechart) {
        let name = language.canonical_name();
        let out_dir = tempdir().expect("tempdir");
        let (ok, out) = run_beside(
            &[
                "generate",
                "-l",
                name,
                "--go-module-prefix",
                "x/y",
                "-o",
                out_dir.path().to_str().expect("a path"),
            ],
            document,
            &siblings,
        );
        assert!(ok, "{name}: the machine generates:\n{out}");
        assert!(
            !out.contains("panicked"),
            "{name}: the field reached a builder with its type:\n{out}"
        );
        // The machine's own type for the enum document: C's is the document's,
        // every other backend's the machine's, named from the document.
        let held = match language {
            Language::C11 => "view_mode_enum_t",
            Language::Rust
            | Language::Cpp
            | Language::Kotlin
            | Language::Go
            | Language::Python
            | Language::Swift => "ViewModeEnum",
        };
        let mut generated = String::new();
        for entry in std::fs::read_dir(out_dir.path()).expect("the output directory") {
            let path = entry.expect("an entry").path();
            if let Ok(text) = std::fs::read_to_string(&path) {
                generated.push_str(&text);
            }
        }
        assert!(
            generated.contains(held),
            "{name}: the field is held in `{held}`:\n{generated}"
        );
    }
}

#[test]
fn a_payload_enum_field_is_held_in_the_machines_own_enum_on_every_backend_that_lowers_it() {
    // Every backend that carries the typed channel holds the field in the type
    // the machine declares for the enum (here named by a payload alone: no
    // variable of the machine holds it), lift it from the variant's declared
    // name and refuse a name the enum does not declare; the scenario
    // `static_payload_enum` runs the machines. What is read is the generated
    // text, since a machine that did not hold the enum would stop on it.
    let fixtures = repo_root().join("sce-build/tests/fixtures/static_datamodel");
    let siblings: Vec<(String, String)> = ["schema_view.scxml", "enum_view_mode.scxml"]
        .iter()
        .map(|name| {
            (
                (*name).to_string(),
                std::fs::read_to_string(fixtures.join(name)).expect("a fixture"),
            )
        })
        .collect();
    let siblings: Vec<(&str, &str)> = siblings
        .iter()
        .map(|(name, text)| (name.as_str(), text.as_str()))
        .collect();
    let document = r##"<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" initial="s" datamodel="sce-static">
  <sce:import kind="event-schema" src="schema_view.scxml" as="View"/>
  <sce:import kind="enum" src="enum_view_mode.scxml" as="ViewMode"/>
  <datamodel><data id="zoom" sce:type="uint8" expr="0" sce:direction="out"/></datamodel>
  <state id="s">
    <transition event="view.shown" type="internal">
      <assign location="zoom" expr="_event.data.zoom"/>
    </transition>
  </state>
</scxml>
"##;
    for (language, extension, held) in [
        ("kotlin", "kt", "declaredName == name"),
        // A name no variant declares is refused with its code and pointer
        // beside the sentence (docs/adr/0087, section 2.5).
        (
            "rust",
            "rs",
            "unknown_variant(\"layout\", other, \"ViewMode\")",
        ),
        // The policy's members, the lift among them, are in the header.
        ("cpp", "h", "is not a variant of ViewMode"),
        (
            "go",
            "go",
            "PayloadUnknownVariant(\"layout\", name, \"ViewMode\")",
        ),
        ("python", "py", "ViewModeEnum), (\"zoom\", int, 0, 255)"),
        // The lift is in the machine's own file, beside the header that declares
        // the enum before the channel names it.
        ("c", "c", "is not a variant of ViewMode"),
    ] {
        let out_dir = tempdir().expect("tempdir");
        let (ok, out) = run_beside(
            &[
                "generate",
                "-l",
                language,
                "--go-module-prefix",
                "x/y",
                "-o",
                out_dir.path().to_str().expect("a path"),
            ],
            document,
            &siblings,
        );
        assert!(ok, "{language}: the machine generates:\n{out}");
        assert!(
            out.contains("\"needs_script_engine\":false"),
            "{language}: an enum payload field needs no engine:\n{out}"
        );
        let generated: Vec<_> = std::fs::read_dir(out_dir.path())
            .expect("the output directory")
            .map(|entry| entry.expect("an entry").path())
            .filter(|path| path.extension().is_some_and(|e| e == extension))
            // A C11 or C++ machine's saved state is a unit of its own beside
            // it (docs/adr/0110, D2; docs/adr/0236, D3), not a second machine.
            .filter(|path| {
                !path
                    .file_stem()
                    .is_some_and(|s| s.to_string_lossy().ends_with("_saved"))
            })
            .collect();
        assert_eq!(generated.len(), 1, "{language}: one machine: {generated:?}");
        let source = std::fs::read_to_string(&generated[0]).expect("a generated machine");
        assert!(
            source.contains(held),
            "{language}: the payload field is lifted into the machine's enum"
        );
    }
}

#[test]
fn a_host_run_invoke_is_lowered_where_its_params_are_read_from_the_fields() {
    // An `<invoke>` the host serves (`--host-invoker`) carries `<param>`s that
    // are typed expressions of the machine's own fields, which every backend reads
    // there when the invocation starts. An invoke of a type the build was not told
    // the host serves is another matter: nothing starts it, and each backend
    // refuses it by name (`cpp_names_each_construct_it_does_not_lower_yet`,
    // `c11_names_each_construct_it_does_not_lower_yet`).
    let document = std::fs::read_to_string(
        repo_root()
            .join("sce-build/tests/fixtures/host_processor/statechart_static_host_invoke.scxml"),
    )
    .expect("the host invoke fixture");
    for lang in emitting(ForgeKind::Statechart).map(|language| language.canonical_name()) {
        let (ok, out) = run(
            &[
                "check",
                "-l",
                lang,
                "--go-module-prefix",
                "x/y",
                "--host-invoker",
                "x-sce-host",
            ],
            &document,
        );
        assert!(ok, "{lang}: starts an invoke the host serves:\n{out}");
    }
}

#[test]
fn every_backend_lowers_the_model_with_no_script_engine() {
    // Each holds the variables as fields and lowers every expression
    // natively, so the machine it generates carries no engine — the manifest
    // says so, and each integration suite (StaticDatamodelTest.kt,
    // backends/rust/tests/tests/static_datamodel.rs,
    // tests/integration/static_scenarios,
    // backends/go/tests/integration/static_datamodel,
    // backends/python/tests/integration/static_datamodel,
    // backends/c/tests/integration/test_static_scalars.c) drives the machines.
    //
    // A backend that did not lower it would have to refuse instead — a
    // document evaluated by a script engine in a language it never declared is
    // what `datamodel` exists to prevent — and one added to the language list
    // with neither fails here, not for a user.
    for lang in emitting(ForgeKind::Statechart).map(|language| language.canonical_name()) {
        let (ok, out) = run(
            &["check", "-l", lang],
            &machine(
                r#"<state id="s">
    <transition event="tick" cond="count &lt; 10 &amp;&amp; In('s')" type="internal">
      <assign location="count" expr="count + 1"/>
    </transition>
  </state>"#,
            ),
        );
        assert!(ok, "--lang {lang} lowers sce-static:\n{out}");
        assert!(
            out.contains("\"needs_script_engine\":false"),
            "--lang {lang}: a sce-static machine needs no script engine:\n{out}"
        );
    }
}

#[test]
fn a_32_bit_real_is_held_by_every_backend_alone_in_a_list_and_as_a_record_field() {
    // `static_real32` holds one alone and in a list, `static_record_real32` as a
    // field of a record its payload carries. Every backend lowers both: a
    // backend that refused one would leave the single the one real width some
    // engine cannot hold.
    let fixtures = repo_root().join("sce-build/tests/fixtures/static_datamodel");
    let read = |name: &str| std::fs::read_to_string(fixtures.join(name)).expect("a fixture");
    let alone = read("static_real32.scxml");
    let record = read("static_record_real32.scxml");
    let schema = read("schema_reading32.scxml");
    for lang in emitting(ForgeKind::Statechart).map(|language| language.canonical_name()) {
        let (ok, out) = run(&["check", "-l", lang], &alone);
        assert!(
            ok,
            "--lang {lang} lowers a float32 variable and a list of them:\n{out}"
        );
        let (ok, out) = run_beside(
            &["check", "-l", lang],
            &record,
            &[("schema_reading32.scxml", &schema)],
        );
        assert!(
            ok,
            "--lang {lang} lowers a record with a float32 field:\n{out}"
        );
    }
}

// ── Every expression judged against the typed scope ─────────────────────

/// A `sce-static` machine with two variables — `count: uint32` on line 5,
/// `ready: bool` on line 6 — and `states`, which open on line 8.
fn machine(states: &str) -> String {
    machine_holding(
        r#"<data id="count" sce:type="uint32" expr="0"/>
    <data id="ready" sce:type="bool" expr="false"/>"#,
        states,
    )
}

/// [`machine`], holding `data` in place of its two variables: `data` starts on
/// line 5, and `states` on the line after the last line of `data` and the
/// `</datamodel>` that closes it.
fn machine_holding(data: &str, states: &str) -> String {
    format!(
        r##"<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" initial="s" datamodel="sce-static">
  <datamodel>
    {data}
  </datamodel>
  {states}
  <final id="done"/>
</scxml>
"##
    )
}

/// A `<send>` on line 10 of [`machine`] whose one `<param>`, on line 11, is
/// read from `location`.
fn sending_from(location: &str) -> String {
    machine(&format!(
        r#"<state id="s">
    <transition event="go">
      <send event="ping">
        <param name="n" location="{location}"/>
      </send>
    </transition>
  </state>"#
    ))
}

/// Every place of `sce-static` is declared and typed, so a `<param>` whose
/// `location` is empty, or names no declared variable, is known at build time
/// to name no value: the build refuses it on its own line, and nothing is left
/// for a run to leave out (docs/adr/0167, "Decided while building"). Red when
/// the build passes an empty `location` through to the generated machine.
#[test]
fn a_param_whose_location_names_no_variable_is_refused_by_the_build() {
    let (ok, out) = run(&["check"], &sending_from(""));
    assert!(!ok, "an empty location names no value:\n{out}");
    assert_refused_at(&out, "expression/empty", 11);

    let (ok, out) = run(&["check"], &sending_from("missing"));
    assert!(
        !ok,
        "a location naming no declared variable names no value:\n{out}"
    );
    assert_refused_at(&out, "expression/unknown-identifier", 11);

    let (ok, out) = run(&["check"], &sending_from("count"));
    assert!(
        ok,
        "a location naming a declared variable is a value:\n{out}"
    );
}

#[test]
fn a_machine_whose_every_expression_is_typed_is_accepted() {
    let (ok, out) = run(
        &["check"],
        &machine(
            r#"<state id="s">
    <onentry><log label="n" expr="count"/></onentry>
    <transition event="tick" cond="count &lt; 10 &amp;&amp; In('s')" target="s">
      <assign location="count" expr="count + 1"/>
      <if cond="count === 5"><assign location="ready" expr="true"/></if>
    </transition>
    <transition event="go" cond="ready" target="done"/>
  </state>"#,
        ),
    );
    assert!(ok, "every expression here is typed:\n{out}");
}

#[test]
fn a_variable_initialised_with_a_value_of_another_kind_is_refused() {
    let (ok, out) = run(
        &["check"],
        &doc(
            "sce-static",
            r#"<data id="ready" sce:type="bool" expr="1"/>"#,
        ),
    );
    assert!(
        !ok,
        "an integer does not stand where a bool is declared:\n{out}"
    );
    assert_refused_at(&out, "expression/type-mismatch", 5);
}

#[test]
fn a_variable_with_no_initial_value_is_refused() {
    let (ok, out) = run(
        &["check"],
        &doc("sce-static", r#"<data id="count" sce:type="uint32"/>"#),
    );
    assert!(
        !ok,
        "a field's initial value is written, not implied:\n{out}"
    );
    assert_refused_at(&out, "scxml/static-datamodel-rule", 5);
}

#[test]
fn a_condition_that_is_not_a_bool_is_refused_on_its_line() {
    let (ok, out) = run(
        &["check"],
        &machine(
            r#"<state id="s"><transition event="go" cond="count + 1" target="done"/></state>"#,
        ),
    );
    assert!(!ok, "a condition is a bool:\n{out}");
    assert_refused_at(&out, "expression/type-mismatch", 8);
}

#[test]
fn a_name_nothing_declares_is_refused() {
    // The scope is closed: there is no script engine behind it to supply
    // a name the document does not declare.
    let (ok, out) = run(
        &["check"],
        &machine(
            r#"<state id="s"><transition event="go" cond="cuont &gt; 1" target="done"/></state>"#,
        ),
    );
    assert!(!ok, "`cuont` is declared nowhere:\n{out}");
    assert!(
        out.contains("cuont"),
        "the refusal names what was written:\n{out}"
    );
}

#[test]
fn an_assignment_of_another_kind_is_refused() {
    let (ok, out) = run(
        &["check"],
        &machine(
            r#"<state id="s"><onentry><assign location="count" expr="true"/></onentry></state>"#,
        ),
    );
    assert!(!ok, "a bool does not stand in a uint32:\n{out}");
    assert_refused_at(&out, "expression/type-mismatch", 8);
}

#[test]
fn a_computed_type_that_declares_nothing_is_refused_naming_the_attribute() {
    // No engine learns the processors at run time, so the ones the expression can
    // name are written down: an expression with no declared set is refused where it
    // is written, and the refusal names the attribute that would say which.
    let (ok, out) = run(
        &["check"],
        &machine(
            r#"<state id="s"><onentry><send event="go" typeexpr="'http://www.w3.org/TR/scxml/#SCXMLEventProcessor'"/></onentry></state>"#,
        ),
    );
    assert!(!ok, "no engine learns the processors at run time:\n{out}");
    assert_refused_at(&out, "scxml/static-datamodel-rule", 8);
    assert!(
        out.contains("add `sce:types`"),
        "the refusal names the attribute to add:\n{out}"
    );
}

// ── A computed target is chosen among the routes the document declares ──

/// `machine`, with a string variable `route` for a `targetexpr` to read, and
/// `send` made as the state's entry. The extra variable puts the state on line 9.
fn routing(send: &str) -> String {
    machine(&format!(
        r#"<state id="s"><onentry>{send}</onentry></state>"#
    ))
    .replace(
        r#"<data id="ready" sce:type="bool" expr="false"/>"#,
        r#"<data id="ready" sce:type="bool" expr="false"/>
    <data id="route" sce:type="string" sce:capacity="24" expr="'#_internal'"/>"#,
    )
}

/// The generated languages, as `check` names them. Every one lowers a `<send
/// targetexpr>`: it compares the value with the declared routes and sends by the one
/// that matches (docs/adr/0005, decision 3). Each was refused by name until it did,
/// and the refusal was removed from the shared walk when the last of them did. The
/// Interpreter is read through `lower`.
fn computed_target_languages() -> impl Iterator<Item = &'static str> {
    emitting(ForgeKind::Statechart).map(|language| language.canonical_name())
}

#[test]
fn a_computed_target_that_declares_its_routes_is_accepted_by_the_document() {
    // The routes the expression can take are written down, so the machine has
    // no engine to ask: the document stands, and the Interpreter's lowering
    // holds the value to them.
    let document =
        routing(r##"<send event="go" targetexpr="route" sce:targets="#_internal #_parent"/>"##);
    let (ok, out) = run(&["check"], &document);
    assert!(
        ok,
        "a declared set of routes makes the target finite:\n{out}"
    );
    let (ok, out) = run(&["lower"], &document);
    assert!(ok, "the Interpreter lowers a computed target:\n{out}");
    // The attribute is an XML one, so the entries' quotes are written as entities.
    assert!(
        out.contains("$SceStatic.route(route, [&quot;#_internal&quot;, &quot;#_parent&quot;])"),
        "the lowered attribute holds the value to the declared routes:\n{out}"
    );
}

#[test]
fn a_computed_target_that_declares_nothing_is_refused_naming_the_attribute() {
    let (ok, out) = run(
        &["check"],
        &routing(r##"<send event="go" targetexpr="route"/>"##),
    );
    assert!(!ok, "no engine learns the routes at run time:\n{out}");
    assert_refused_at(&out, "scxml/static-datamodel-rule", 9);
    assert!(
        out.contains("add `sce:targets`"),
        "the refusal names the attribute to add:\n{out}"
    );
}

#[test]
fn a_target_written_beside_a_computed_one_is_refused() {
    let (ok, out) = run(
        &["check"],
        &routing(
            r##"<send event="go" target="#_parent" targetexpr="route" sce:targets="#_parent"/>"##,
        ),
    );
    assert!(!ok, "a send takes one target:\n{out}");
    assert!(
        out.contains("never as both"),
        "the refusal says why:\n{out}"
    );
}

#[test]
fn the_routes_a_computed_target_declares_are_held_to_what_a_machine_sends_by() {
    // Each is refused where the attribute is written, as `sce:candidates` is.
    for (declared, fragment) in [
        ("bogus", "is not a route this machine sends by"),
        ("!invalid", "is not a route this machine sends by"),
        (
            "http://example.org/x",
            "is not a route this machine sends by",
        ),
        (
            "#peer",
            "a Mesh peer is not lowered for a computed target yet",
        ),
        ("#_parent #_parent", "names '#_parent' twice"),
        ("#_internal #_parent #_internal", "names '#_internal' twice"),
    ] {
        let (ok, out) = run(
            &["check"],
            &routing(&format!(
                r##"<send event="go" targetexpr="route" sce:targets="{declared}"/>"##
            )),
        );
        assert!(!ok, "sce:targets=\"{declared}\" is refused:\n{out}");
        assert!(
            out.contains(fragment),
            "sce:targets=\"{declared}\": expected `{fragment}`:\n{out}"
        );
    }
    let (ok, out) = run(
        &["check"],
        &routing(r##"<send event="go" targetexpr="route" sce:targets="  "/>"##),
    );
    assert!(
        !ok,
        "an attribute written and left blank declares nothing:\n{out}"
    );
    assert!(
        out.contains("sce:targets"),
        "the refusal names the attribute:\n{out}"
    );
}

#[test]
fn sce_targets_belongs_to_a_send_that_computes_its_target_of_the_scxml_processor() {
    for (send, fragment) in [
        (
            r##"<send event="go" target="#_parent" sce:targets="#_parent"/>"##,
            "belongs only on a send that has one",
        ),
        (
            r##"<send event="go" type="http://www.w3.org/TR/scxml/#BasicHTTPEventProcessor" targetexpr="route" sce:targets="#_parent"/>"##,
            "lists targets of the SCXML Event I/O Processor",
        ),
    ] {
        let (ok, out) = run(&["check"], &routing(send));
        assert!(!ok, "{send} is refused:\n{out}");
        assert!(
            out.contains(fragment),
            "{send}: expected `{fragment}`:\n{out}"
        );
    }
}

#[test]
fn sce_targets_under_a_script_data_model_is_read_and_not_held_to() {
    // Under a script data model the engine evaluates the expression and routes
    // whatever it computes, as it does a hybrid `<invoke>`'s `sce:candidates`. The
    // declaration is read all the same, so the document an Interpreter lowering
    // writes, which keeps it, is the document it was: lowering it again is
    // refused by nothing, and an entry that is no route is refused here as there.
    let document = r##"<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" initial="s" datamodel="ecmascript">
  <state id="s">
    <onentry><send event="go" targetexpr="'#_internal'" sce:targets="#_internal"/></onentry>
  </state>
</scxml>
"##;
    let (ok, out) = run(&["check"], document);
    assert!(
        ok,
        "a declaration under a script data model is read:\n{out}"
    );
    let (ok, out) = run(
        &["check"],
        &document.replace("sce:targets=\"#_internal\"", "sce:targets=\"bogus\""),
    );
    assert!(
        !ok,
        "an entry that is no route is refused there too:\n{out}"
    );
    assert!(
        out.contains("is not a route this machine sends by"),
        "the refusal says why:\n{out}"
    );
}

#[test]
fn every_generated_language_accepts_a_computed_target_that_declares_its_routes() {
    let document =
        routing(r##"<send event="go" targetexpr="route" sce:targets="#_internal #_parent"/>"##);
    for lang in computed_target_languages() {
        let (ok, out) = run(&check_args(lang), &document);
        assert!(
            ok,
            "{lang} compares a computed target with the routes it declares:\n{out}"
        );
    }
}

#[test]
fn a_computed_target_has_no_no_std_lowering_yet() {
    // `Engine::send_to_target`, which routes a value read at run time, is not in the
    // no_std runtime, so a machine that declares one is refused by name there.
    let document =
        routing(r##"<send event="go" targetexpr="route" sce:targets="#_internal #_parent"/>"##);
    let (ok, out) = run(&["check", "-l", "rust", "--no-std"], &document);
    assert!(!ok, "no_std has no routing of a computed target:\n{out}");
    assert!(
        out.contains("a <send> with a targetexpr has no Rust no_std lowering yet"),
        "the refusal names the construct:\n{out}"
    );
}

// ── A computed type is chosen among the processors the document declares ─

/// The SCXML Event I/O Processor and BasicHTTP, as a document spells them.
const SCXML_PROCESSOR: &str = "http://www.w3.org/TR/scxml/#SCXMLEventProcessor";
const HTTP_PROCESSOR: &str = "http://www.w3.org/TR/scxml/#BasicHTTPEventProcessor";

/// `machine`, with a string variable `kind` for a `typeexpr` to read, and `send`
/// made as the state's entry. The extra variable puts the state on line 9.
fn typing(send: &str) -> String {
    machine(&format!(
        r#"<state id="s"><onentry>{send}</onentry></state>"#
    ))
    .replace(
        r#"<data id="ready" sce:type="bool" expr="false"/>"#,
        &format!(
            r#"<data id="ready" sce:type="bool" expr="false"/>
    <data id="kind" sce:type="string" sce:capacity="64" expr="'{SCXML_PROCESSOR}'"/>"#
        ),
    )
}

#[test]
fn a_computed_type_that_declares_its_processors_is_accepted_by_the_document() {
    let document = typing(&format!(
        r##"<send event="go" typeexpr="kind" sce:types="{SCXML_PROCESSOR} {HTTP_PROCESSOR}"/>"##
    ));
    let (ok, out) = run(&["check"], &document);
    assert!(
        ok,
        "a declared set of processors makes the type finite:\n{out}"
    );
    let (ok, out) = run(&["lower"], &document);
    assert!(ok, "the Interpreter lowers a computed type:\n{out}");
    // The attribute is an XML one, so the entries' quotes are written as entities.
    assert!(
        out.contains(&format!(
            "$SceStatic.processor(kind, [&quot;{SCXML_PROCESSOR}&quot;, &quot;{HTTP_PROCESSOR}&quot;])"
        )),
        "the lowered attribute holds the value to the declared types:\n{out}"
    );
}

#[test]
fn a_type_written_beside_a_computed_one_is_refused() {
    let (ok, out) = run(
        &["check"],
        &typing(&format!(
            r##"<send event="go" type="{SCXML_PROCESSOR}" typeexpr="kind" sce:types="{SCXML_PROCESSOR}"/>"##
        )),
    );
    assert!(!ok, "a send takes one type:\n{out}");
    assert!(
        out.contains("never as both"),
        "the refusal says why:\n{out}"
    );
}

#[test]
fn a_computed_type_beside_a_computed_target_is_refused() {
    let (ok, out) = run(
        &["check"],
        &typing(&format!(
            r##"<send event="go" typeexpr="kind" sce:types="{SCXML_PROCESSOR}" targetexpr="kind" sce:targets="#_internal"/>"##
        )),
    );
    assert!(!ok, "a send computes its type or its target:\n{out}");
    assert!(
        out.contains("computes its type or its target, not both"),
        "the refusal says why:\n{out}"
    );
}

#[test]
fn a_computed_type_is_judged_as_the_string_it_is_compared_as() {
    // The value is compared with the declared processors as text: an integer is no
    // type, and a name nothing declares is no value at all.
    for expression in ["count", "kind_nothing_declares"] {
        let (ok, out) = run(
            &["check"],
            &typing(&format!(
                r##"<send event="go" typeexpr="{expression}" sce:types="{SCXML_PROCESSOR}"/>"##
            )),
        );
        assert!(!ok, "typeexpr=\"{expression}\" is no string:\n{out}");
    }
}

#[test]
fn the_types_a_computed_type_declares_are_held_to_what_a_build_delivers_through() {
    for (declared, fragment) in [
        (
            "scxml",
            "is not an Event I/O Processor a computed type selects",
        ),
        (
            "urn:example:other",
            "is not an Event I/O Processor a computed type selects",
        ),
        (
            &format!("{SCXML_PROCESSOR} {SCXML_PROCESSOR}") as &str,
            "twice",
        ),
    ] {
        let (ok, out) = run(
            &["check"],
            &typing(&format!(
                r##"<send event="go" typeexpr="kind" sce:types="{declared}"/>"##
            )),
        );
        assert!(!ok, "sce:types=\"{declared}\" is refused:\n{out}");
        assert!(
            out.contains(fragment),
            "sce:types=\"{declared}\": expected `{fragment}`:\n{out}"
        );
    }
    let (ok, out) = run(
        &["check"],
        &typing(r##"<send event="go" typeexpr="kind" sce:types="  "/>"##),
    );
    assert!(
        !ok,
        "an attribute written and left blank declares nothing:\n{out}"
    );
    assert!(
        out.contains("sce:types"),
        "the refusal names the attribute:\n{out}"
    );
    let (ok, out) = run(
        &["check"],
        &typing(&format!(
            r##"<send event="go" sce:types="{SCXML_PROCESSOR}"/>"##
        )),
    );
    assert!(!ok, "no expression chooses among them:\n{out}");
    assert!(
        out.contains("belongs only on a send that has one"),
        "the refusal says why:\n{out}"
    );
}

#[test]
fn sce_types_under_a_script_data_model_is_read_and_not_held_to() {
    // As `sce:targets` is: read so that a document an Interpreter lowering writes
    // is the document it was, and an entry that is no processor is refused here as
    // there.
    let document = format!(
        r##"<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" initial="s" datamodel="ecmascript">
  <state id="s">
    <onentry><send event="go" typeexpr="'{SCXML_PROCESSOR}'" sce:types="{SCXML_PROCESSOR}"/></onentry>
  </state>
</scxml>
"##
    );
    let (ok, out) = run(&["check"], &document);
    assert!(
        ok,
        "a declaration under a script data model is read:\n{out}"
    );
    let (ok, out) = run(
        &["check"],
        &document.replace(
            &format!("sce:types=\"{SCXML_PROCESSOR}\""),
            "sce:types=\"scxml\"",
        ),
    );
    assert!(
        !ok,
        "an entry that is no processor is refused there too:\n{out}"
    );
}

#[test]
fn every_generated_language_delivers_a_computed_type_by_the_processor_it_names() {
    // The SCXML Event I/O Processor is delivered through by every language; the
    // choice is a literal-type send for each declared type, taken by comparing the
    // value, so what a language lowers of a written `type` it lowers of each entry.
    let scxml_only = typing(&format!(
        r##"<send event="go" typeexpr="kind" sce:types="{SCXML_PROCESSOR}"/>"##
    ));
    for lang in computed_target_languages() {
        let (ok, out) = run(&check_args(lang), &scxml_only);
        assert!(ok, "{lang} delivers a computed SCXML type:\n{out}");
    }
    // BasicHTTP is delivered through by every language too (docs/adr/0005, decision
    // 4): the machine performs it itself, so a set that may name it is lowered
    // wherever a written BasicHTTP `type` is, which is everywhere.
    let with_http = typing(&format!(
        r##"<send event="go" typeexpr="kind" sce:types="{SCXML_PROCESSOR} {HTTP_PROCESSOR}"/>"##
    ));
    for lang in computed_target_languages() {
        let (ok, out) = run(&check_args(lang), &with_http);
        assert!(ok, "{lang} delivers a computed BasicHTTP type:\n{out}");
    }
}

#[test]
fn every_generated_language_lowers_a_basic_http_send_carrying_params() {
    // The pairs of a BasicHTTP request are the text map the machine already fills for
    // every other delivery (docs/adr/0005, decision 4), so no language refuses one:
    // C++ and C11 did, by name, until they wrote it.
    let document = typing(&format!(
        r##"<send event="note" type="{HTTP_PROCESSOR}" target="http://example.invalid/hook"><param name="k" expr="count"/></send>"##
    ));
    for lang in computed_target_languages() {
        let (ok, out) = run(&check_args(lang), &document);
        assert!(ok, "{lang} lowers a BasicHTTP send with a param:\n{out}");
    }
}

// ── A host action's arguments are typed expressions ─────────────────────

#[test]
fn a_host_action_takes_typed_datamodel_arguments_with_no_event_in_scope() {
    // Under any other data model an argument is a bare `_event.data.<field>`
    // and an eventless action takes none. Here an argument is any typed
    // expression over the scope, so a variable is admitted in `<onentry>`.
    let (ok, out) = run(
        &["check", "-l", "kotlin"],
        &machine(
            r#"<state id="s">
    <onentry>
      <sce:action name="show" effect="notice">
        <sce:arg name="n" expr="count"/>
        <sce:arg name="done" expr="count &gt;= 3 || ready"/>
      </sce:action>
    </onentry>
  </state>"#,
        ),
    );
    assert!(ok, "typed arguments are admitted and lowered:\n{out}");
}

#[test]
fn a_host_action_argument_reading_a_payload_with_none_in_scope_is_refused() {
    // With no triggering event there is no payload to type `_event.data`.
    let (ok, out) = run(
        &["check"],
        &machine(
            r#"<state id="s">
    <onentry>
      <sce:action name="show" effect="notice"><sce:arg expr="_event.data.n"/></sce:action>
    </onentry>
  </state>"#,
        ),
    );
    assert!(!ok, "no payload is in scope in <onentry>:\n{out}");
    assert!(
        out.contains("validation/native-action-argument"),
        "expected the native-action argument refusal:\n{out}"
    );
}

// ── A record variable is built whole and updated a field at a time ──────

/// The event-schema a `record:Day` variable is held in.
const SCHEMA_DAY: &str = r#"<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="event-schema" name="schema_day" sce:event-name="day.picked">
  <datamodel>
    <data id="year" sce:type="uint16" sce:direction="in"/>
    <data id="month" sce:type="uint8" sce:direction="in"/>
    <data id="dayOfMonth" sce:type="uint8" sce:direction="in"/>
  </datamodel>
</scxml>
"#;

/// Every field of `Day`, each given once — lines 7 to 9 of [`record`].
const EVERY_FIELD: &str = r#"<sce:set name="year" expr="2026"/>
      <sce:set name="month" expr="9"/>
      <sce:set name="dayOfMonth" expr="24"/>"#;

/// A `sce-static` machine holding one `record:Day` variable, `shown`, whose
/// `<data>` opens on line 6 and whose `sets` start on line 7, and `states`.
fn record(sets: &str, states: &str) -> String {
    format!(
        r##"<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" initial="s" datamodel="sce-static">
  <sce:import kind="event-schema" src="schema_day.scxml" as="Day"/>
  <datamodel>
    <data id="shown" sce:type="record:Day">
      {sets}
    </data>
  </datamodel>
  {states}
</scxml>
"##
    )
}

fn run_record(args: &[&str], doc: &str) -> (bool, String) {
    run_beside(args, doc, &[("schema_day.scxml", SCHEMA_DAY)])
}

/// A list of records (SCE_FORGE.md §4.12) is a machine variable too: it starts
/// empty, takes a bound, and its elements are declared as a record
/// variable's are. What it is filled and walked with is
/// `a_list_holds_records.rs`'s.
#[test]
fn a_list_of_records_variable_is_accepted() {
    let (ok, out) = run_record(
        &["check", "-l", "kotlin"],
        r##"<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" initial="s" datamodel="sce-static">
  <sce:import kind="event-schema" src="schema_day.scxml" as="Day"/>
  <datamodel>
    <data id="days" sce:type="list&lt;record:Day&gt;" sce:capacity="4"/>
  </datamodel>
  <state id="s"/>
</scxml>
"##,
    );
    assert!(ok, "a machine variable is a list of records:\n{out}");
}

#[test]
fn a_record_variable_is_read_and_updated_a_field_at_a_time() {
    // A field is read in a condition and in a host action's argument, and
    // assigned from its own old value and from the payload of the schema's
    // event — every read going through the one scope.
    let (ok, out) = run_record(
        &["check", "-l", "kotlin"],
        &record(
            EVERY_FIELD,
            r#"<state id="s">
    <onentry><sce:action name="show" effect="notice"><sce:arg name="day" expr="shown.dayOfMonth"/></sce:action></onentry>
    <transition event="next" cond="shown.dayOfMonth &lt; 28" type="internal">
      <assign location="shown.dayOfMonth" expr="shown.dayOfMonth + 1"/>
    </transition>
    <transition event="day.picked" type="internal">
      <assign location="shown.year" expr="_event.data.year"/>
    </transition>
  </state>"#,
        ),
    );
    assert!(ok, "a record read and updated field by field:\n{out}");
}

#[test]
fn a_record_missing_a_field_is_refused_at_its_type() {
    let (ok, out) = run_record(
        &["check"],
        &record(
            r#"<sce:set name="year" expr="2026"/>
      <sce:set name="month" expr="9"/>"#,
            r#"<state id="s"/>"#,
        ),
    );
    assert!(!ok, "`dayOfMonth` is given by nothing:\n{out}");
    assert_refused_at(&out, "validation/attribute-rule-violated", 6);
    assert!(
        out.contains("dayOfMonth"),
        "the refusal names the field:\n{out}"
    );
}

#[test]
fn a_field_the_schema_does_not_declare_is_refused_at_its_name() {
    let (ok, out) = run_record(
        &["check"],
        &record(
            &format!("{EVERY_FIELD}\n      <sce:set name=\"weekday\" expr=\"1\"/>"),
            r#"<state id="s"/>"#,
        ),
    );
    assert!(!ok, "Day has no `weekday`:\n{out}");
    assert_refused_at(&out, "validation/attribute-rule-violated", 10);
}

#[test]
fn a_field_given_twice_is_refused_at_the_second() {
    let (ok, out) = run_record(
        &["check"],
        &record(
            &format!("{EVERY_FIELD}\n      <sce:set name=\"year\" expr=\"2027\"/>"),
            r#"<state id="s"/>"#,
        ),
    );
    assert!(!ok, "`year` is given twice:\n{out}");
    assert_refused_at(&out, "validation/attribute-rule-violated", 10);
}

#[test]
fn a_field_value_of_another_kind_is_refused_on_its_line() {
    let (ok, out) = run_record(
        &["check"],
        &record(
            r#"<sce:set name="year" expr="2026"/>
      <sce:set name="month" expr="true"/>
      <sce:set name="dayOfMonth" expr="24"/>"#,
            r#"<state id="s"/>"#,
        ),
    );
    assert!(!ok, "a bool does not stand in a uint8 field:\n{out}");
    assert_refused_at(&out, "expression/type-mismatch", 8);
}

#[test]
fn a_record_variable_with_an_expr_is_refused() {
    // There is no record literal: the `<sce:set>`s are the initial value.
    let (ok, out) = run_record(
        &["check"],
        &record(EVERY_FIELD, r#"<state id="s"/>"#).replace(
            r#"sce:type="record:Day">"#,
            r#"sce:type="record:Day" expr="0">"#,
        ),
    );
    assert!(!ok, "a record variable takes no expr:\n{out}");
    assert_refused_at(&out, "scxml/static-datamodel-rule", 6);
}

#[test]
fn a_field_nothing_declares_is_refused_where_it_is_read() {
    let (ok, out) = run_record(
        &["check"],
        &record(
            EVERY_FIELD,
            r#"<state id="s"><transition event="next" cond="shown.weekday &gt; 1" type="internal"/></state>"#,
        ),
    );
    assert!(!ok, "`shown` is closed over Day's fields:\n{out}");
    assert_refused_at(&out, "expression/unknown-member", 12);
}

#[test]
fn a_whole_record_is_assigned_only_from_a_record_by_name() {
    // Nothing in an expression makes a record: one is taken whole from another
    // record, by name, from the payload of an event whose schema it is, or from
    // the item of a loop over a list of it. `a_list_holds_records.rs` holds the
    // first and `a_payload_is_a_record_of_its_schema.rs` the payload.
    let (ok, out) = run_record(
        &["check"],
        &record(
            EVERY_FIELD,
            r#"<state id="s"><transition event="day.picked" type="internal"><assign location="shown" expr="0"/></transition></state>"#,
        ),
    );
    assert!(!ok, "a record is taken whole from a record:\n{out}");
    assert_refused_at(&out, "scxml/static-datamodel-rule", 12);
}

// ── A child session is handed what its invoke's <param>s and namelist name ──
//
// Under `sce-static` a variable is a native field, and a field is set by the
// machine's own code, so a value handed to a child session is accepted only
// where the child gives it a field to arrive in: the child is a `sce-static`
// document this build read, declares the name as a top-level `<data>`, and
// declares it as a bool, a string, an integer or a real; the value is held to
// that type as an `<assign>` to it would be. Anything else would be typed here,
// accepted, and never delivered — measured 2026-10-01 on Rust and Kotlin, when
// no generated code handed a parent's `<param>` to a child — so it is refused
// where it is written. Each of Rust and Kotlin delivers the value
// (`a_static_child_is_handed_its_params` in each backend's tests).

/// A `sce-static` parent holding `count: uint32`, whose first state invokes a
/// child session with `params` written inside the `<invoke>`. The `<state>`
/// opens on line 8 and the `<invoke>` on line 9, so a param written on its own
/// line is on line 10.
fn invoking(params: &str) -> String {
    invoking_with(
        "",
        params,
        r#"<data id="start" sce:type="uint32" expr="0"/>"#,
    )
}

/// [`invoking`], with `invoke_attrs` on the `<invoke>` and `child_data` as the
/// child's `<datamodel>`.
fn invoking_with(invoke_attrs: &str, params: &str, child_data: &str) -> String {
    machine(&invoke_state(
        &format!(r#"id="child" {invoke_attrs}"#),
        params,
        child_data,
    ))
}

/// The state `s` of [`invoking_with`], whose `<invoke>` carries `attrs` whole
/// (its `id` among them, or not): on the line after the `<state>`.
fn invoke_state(attrs: &str, params: &str, child_data: &str) -> String {
    format!(
        r#"<state id="s">
    <invoke type="scxml" {attrs}>
      {params}
      <content>
        <scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
               version="1.0" initial="busy" datamodel="sce-static">
          <datamodel>{child_data}</datamodel>
          <state id="busy"><transition event="finish" target="end"/></state>
          <final id="end"/>
        </scxml>
      </content>
    </invoke>
    <transition event="done.invoke.child" target="done"/>
  </state>"#
    )
}

#[test]
fn a_child_session_with_no_param_is_accepted() {
    // The control: the document the cases below differ from only by a
    // `<param>`.
    for lang in ["rust", "kotlin"] {
        let (ok, out) = run(&["check", "-l", lang], &invoking(""));
        assert!(ok, "{lang}: an invoke with no param is fine:\n{out}");
    }
}

#[test]
fn a_value_the_child_declares_a_variable_for_is_accepted() {
    for (what, param) in [
        ("an expression", r#"<param name="start" expr="count"/>"#),
        ("a literal", r#"<param name="start" expr="7"/>"#),
        ("a location", r#"<param name="start" location="count"/>"#),
        (
            "a computed value",
            r#"<param name="start" expr="count + 1"/>"#,
        ),
    ] {
        for lang in ["rust", "kotlin"] {
            let (ok, out) = run(&["check", "-l", lang], &invoking(param));
            assert!(ok, "{lang}, {what}: the child declares `start`:\n{out}");
        }
    }
}

#[test]
fn a_namelist_name_is_handed_as_the_param_it_abbreviates() {
    // `namelist="count"` is `<param name="count" expr="count"/>`, so the child
    // declares `count` and the value is the parent's.
    let document = invoking_with(
        r#"namelist="count""#,
        "",
        r#"<data id="count" sce:type="uint32" expr="0"/>"#,
    );
    for lang in ["rust", "kotlin"] {
        let (ok, out) = run(&["check", "-l", lang], &document);
        assert!(ok, "{lang}: the child declares `count`:\n{out}");
    }
    let (ok, out) = run(
        &["check"],
        &invoking_with(
            r#"namelist="count""#,
            "",
            r#"<data id="other" sce:type="uint32" expr="0"/>"#,
        ),
    );
    assert!(!ok, "the child declares no `count`:\n{out}");
    assert!(out.contains("count"), "it names what was written:\n{out}");
}

#[test]
fn c11_starts_a_static_child_and_hands_it_a_number() {
    // C holds a child in the parent's own struct and starts it in two steps,
    // handing it what the invoke's `<param>`s name between them
    // (docs/SCE_ACCEPTED_SUBSET.md §2.15, "Child sessions").
    let (ok, out) = run(
        &["check", "-l", "c11"],
        &invoking(r#"<param name="start" expr="count + 1"/>"#),
    );
    assert!(ok, "c11: the child declares `start`, a uint32:\n{out}");
}

#[test]
fn every_backend_hands_a_string_to_a_child_that_declares_its_bound() {
    // A string in a child is a buffer of the bound its variable declares, and a
    // value arriving from another machine is held to that bound as an
    // `<assign>` to it would be (docs/SCE_ACCEPTED_SUBSET.md §2.15, "Child
    // sessions"), so every backend that starts a child takes one.
    let document = invoking_with(
        "",
        r#"<param name="title" expr="'x'"/>"#,
        r#"<data id="title" sce:type="string" sce:capacity="8" expr="''"/>"#,
    );
    for lang in emitting(ForgeKind::Statechart)
        // Go is checked below, with the module prefix it needs to write its
        // imports.
        .filter(|language| *language != Language::Go)
        .map(|language| language.canonical_name())
    {
        let (ok, out) = run(&["check", "-l", lang], &document);
        assert!(ok, "{lang}: the child declares `title`, a string:\n{out}");
    }
    let (ok, out) = run(
        &["check", "-l", "go", "--go-module-prefix", "x/y"],
        &document,
    );
    assert!(ok, "go: the child declares `title`, a string:\n{out}");
}

/// The generated languages, as `check` names them. Every one builds an
/// `<invoke>` of a child that declares `<sce:action>`s with the host its parent's
/// own host answers (docs/adr/0005, decision 6). Each was refused by name until it
/// did, and the refusal was removed from the shared check when the last of them
/// did. The Interpreter is no generated language: its lowering is read through
/// `lower`, and its engine gives the child the host
/// (`INativeActionHost::hostForChild`).
fn child_host_languages() -> impl Iterator<Item = &'static str> {
    emitting(ForgeKind::Statechart).map(|language| language.canonical_name())
}

/// The arguments `check` takes to generate for `lang`: Go also names the module
/// its packages live under.
fn check_args(lang: &str) -> Vec<&str> {
    match lang {
        "go" => vec!["check", "-l", "go", "--go-module-prefix", "x/y"],
        _ => vec!["check", "-l", lang],
    }
}

#[test]
fn every_language_builds_a_child_with_the_host_its_parent_answers() {
    // The child's machine takes the host that performs its acts when it is
    // built. A parent that did not obtain one wrote that constructor called
    // without it, which Rust, Kotlin, Go and C++ do not compile and Python fails
    // at when the invoke starts, and C11 held the child as a value with no host
    // to give its act table to. Every language now asks its parent's own host.
    let document = machine(
        r#"<state id="s">
    <invoke type="scxml" id="child">
      <content>
        <scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
               version="1.0" initial="busy" datamodel="sce-static">
          <datamodel><data id="start" sce:type="uint32" expr="0"/></datamodel>
          <state id="busy">
            <onentry>
              <sce:action name="announce" effect="notice"><sce:arg name="seen" expr="start"/></sce:action>
            </onentry>
            <transition event="finish" target="end"/>
          </state>
          <final id="end"/>
        </scxml>
      </content>
    </invoke>
    <transition event="done.invoke.child" target="done"/>
  </state>"#,
    );
    for lang in child_host_languages() {
        let (ok, out) = run(&check_args(lang), &document);
        assert!(
            ok,
            "{lang} gives the child the host its parent answers:\n{out}"
        );
    }
    // The Interpreter lowers the document as ECMAScript and is no generated
    // language, so the lowering itself answers for it: the engine that runs the
    // parent gives each child the host its parent's host answers, and the child's
    // `<sce:action>` is carried as it is written.
    let (ok, out) = run(&["lower"], &document);
    assert!(
        ok,
        "the Interpreter lowers a child that declares acts:\n{out}"
    );
    assert!(
        out.contains(r#"<sce:action name="announce" effect="notice">"#),
        "the child's act is carried to the Interpreter as written:\n{out}"
    );
    // A child that declares no act is lowered as well.
    let (ok, out) = run(&["lower"], &invoking(""));
    assert!(ok, "the Interpreter lowers a child with no act:\n{out}");
}

#[test]
fn a_parent_of_another_data_model_gives_its_child_the_host_too() {
    // The child is a `sce-static` document with an act whatever the parent is
    // under, and the parent builds it as it builds any child — a parent under the
    // ECMAScript data model never reaches the static lowering, so a language that
    // did not answer the child's host used to generate a parent that did not
    // build, and said nothing.
    let document = r##"<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" initial="s">
  <state id="s">
    <invoke type="scxml" id="child">
      <content>
        <scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
               version="1.0" initial="busy" datamodel="sce-static">
          <state id="busy">
            <onentry><sce:action name="announce" effect="notice"/></onentry>
            <transition event="finish" target="end"/>
          </state>
          <final id="end"/>
        </scxml>
      </content>
    </invoke>
    <transition event="done.invoke.child" target="done"/>
  </state>
  <final id="done"/>
</scxml>
"##;
    for lang in child_host_languages() {
        let (ok, out) = run(&check_args(lang), document);
        assert!(
            ok,
            "{lang} gives the child the host its parent answers:\n{out}"
        );
    }
}

/// A candidate that declares an act, which only a host can perform.
const HYBRID_ACTING: &str = r##"<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" initial="busy" datamodel="sce-static" name="second">
  <datamodel>
    <data id="start" sce:type="uint32" expr="0"/>
  </datamodel>
  <state id="busy">
    <onentry><sce:action name="announce" effect="notice"/></onentry>
    <transition event="finish" target="end"/>
  </state>
  <final id="end"/>
</scxml>
"##;

#[test]
fn a_candidate_that_declares_acts_is_given_its_host_as_a_child_is() {
    // Each candidate of a hybrid `<invoke>` is a document of its own, with acts
    // of its own, so the host its parent's host answers is the candidate's: a
    // language that did not give a child its host generated, for a candidate that
    // needed one, a parent that did not build.
    let document = hybrid_invoking(HYBRID_ATTRS, "");
    let siblings = [
        ("first.scxml", HYBRID_FIRST),
        ("second.scxml", HYBRID_ACTING),
    ];
    for lang in child_host_languages() {
        let (ok, out) = run_beside(&check_args(lang), &document, &siblings);
        assert!(
            ok,
            "{lang} gives the candidate the host its parent answers:\n{out}"
        );
    }
    // And the Interpreter lowers the invoking document with it: the candidate is a
    // document of its own, beside this one, so the lowering is the set of documents
    // (`--out-dir`), and its engine gives the candidate the host the parent's host
    // answers for its stem.
    let written = tempdir().expect("tempdir");
    let (ok, out) = run_beside(
        &[
            "lower",
            "--out-dir",
            written.path().to_str().expect("a path of text"),
        ],
        &document,
        &siblings,
    );
    assert!(
        ok,
        "the Interpreter lowers a candidate that declares acts:\n{out}"
    );
    let candidate = std::fs::read_to_string(written.path().join("second.scxml"))
        .expect("the lowered candidate is written beside the invoking document");
    assert!(
        candidate.contains(r#"<sce:action name="announce" effect="notice"/>"#),
        "the candidate's act is carried to the Interpreter as written:\n{candidate}"
    );
}

/// A child written beside the document, declaring `start: uint32`.
const CHILD_BESIDE: &str = r##"<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" initial="busy" datamodel="sce-static">
  <datamodel><data id="start" sce:type="uint32" expr="0"/></datamodel>
  <state id="busy"><transition event="finish" target="end"/></state>
  <final id="end"/>
</scxml>
"##;

/// `invoking`, with the child in a document beside the parent (`src`) rather
/// than written inside the `<invoke>`. The `<param>` is on line 10 here too.
fn invoking_beside(params: &str) -> String {
    machine(&format!(
        r#"<state id="s">
    <invoke type="scxml" id="child" src="child.scxml">
      {params}
    </invoke>
    <transition event="done.invoke.child" target="done"/>
  </state>"#
    ))
}

#[test]
fn a_child_written_beside_the_document_is_held_to_its_own_variables() {
    let siblings = [("child.scxml", CHILD_BESIDE)];
    for lang in ["rust", "kotlin"] {
        let (ok, out) = run_beside(
            &["check", "-l", lang],
            &invoking_beside(r#"<param name="start" expr="count"/>"#),
            &siblings,
        );
        assert!(ok, "{lang}: the child beside declares `start`:\n{out}");
    }
    let (ok, out) = run_beside(
        &["check"],
        &invoking_beside(r#"<param name="other" expr="count"/>"#),
        &siblings,
    );
    assert!(!ok, "the child beside declares no `other`:\n{out}");
    assert_refused_at(&out, "scxml/static-datamodel-rule", 10);
}

#[test]
fn a_value_the_child_has_no_variable_for_is_refused_on_its_param() {
    for (what, param, says) in [
        (
            "a name the child does not declare",
            r#"<param name="other" expr="count"/>"#,
            "declares no top-level",
        ),
        (
            "two values for one name",
            r#"<param name="start" expr="count"/><param name="start" expr="7"/>"#,
            "handed this name twice",
        ),
        (
            "a param whose value is blank",
            r#"<param name="start" expr=" "/>"#,
            "names none",
        ),
    ] {
        let (ok, out) = run(&["check"], &invoking(param));
        assert!(!ok, "{what}: the value would never arrive:\n{out}");
        assert_refused_at(&out, "scxml/static-datamodel-rule", 10);
        assert!(out.contains(says), "{what}: it says why:\n{out}");
    }
}

#[test]
fn a_value_of_another_type_than_the_childs_variable_is_refused() {
    // The value is held to the variable's type as an `<assign>` to it would be:
    // a bool does not land in a `uint32`.
    let (ok, out) = run(
        &["check"],
        &invoking(r#"<param name="start" expr="ready"/>"#),
    );
    assert!(!ok, "a bool is not a uint32:\n{out}");
    assert!(out.contains("ready"), "it names what was written:\n{out}");
}

#[test]
fn a_child_under_another_data_model_is_given_no_typed_value() {
    // Nothing here knows the type of a variable an engine holds, so the value
    // has no typed place to arrive in.
    let document = invoking_with(
        "",
        r#"<param name="start" expr="count"/>"#,
        r#"<data id="start" expr="0"/>"#,
    )
    .replacen(
        r#"initial="busy" datamodel="sce-static""#,
        r#"initial="busy" datamodel="ecmascript""#,
        1,
    );
    let (ok, out) = run(&["check"], &document);
    assert!(!ok, "an ecmascript child has no typed variable:\n{out}");
    assert_refused_at(&out, "scxml/static-datamodel-rule", 10);
}

#[test]
fn a_param_is_still_given_to_a_child_under_ecmascript() {
    // The refusals above are of this data model's lacking a typed field to
    // arrive in, not of `<param>`: under `ecmascript` the value is seeded into
    // the child's datamodel.
    let document = invoking(r#"<param name="start" expr="count"/>"#)
        .replace(r#"datamodel="sce-static""#, r#"datamodel="ecmascript""#)
        .replace(r#" sce:type="uint32""#, "")
        .replace(r#" sce:type="bool""#, "");
    let (ok, out) = run(&["check"], &document);
    assert!(ok, "ecmascript hands a param to its child:\n{out}");
}

// ── A hybrid <invoke> starts the candidate its srcexpr names ────────────
//
// An `<invoke srcexpr>` names its child when it starts. Under `sce-static`
// that child is one of the documents `sce:candidates` declares — the value
// names one by its document stem, and the build has generated each — so a
// document that does not declare any, or that PRODUCES the child's text with a
// `<content expr>`, has no finite set of children to lower and is refused where
// it is written. The invoke's arguments are the same whichever child is
// chosen, and what each candidate keeps of them is its own (W3C SCXML 6.4.3):
// a name it declares is typed against that variable, and a name no candidate
// declares would be dropped by every one.

/// A candidate declaring `start: uint32` and `ready: bool`.
const HYBRID_FIRST: &str = r##"<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" initial="busy" datamodel="sce-static" name="first">
  <datamodel>
    <data id="start" sce:type="uint32" expr="0"/>
    <data id="ready" sce:type="bool" expr="false"/>
  </datamodel>
  <state id="busy"><transition event="finish" target="end"/></state>
  <final id="end"/>
</scxml>
"##;

/// A candidate declaring `start: uint32` and nothing else.
const HYBRID_SECOND: &str = r##"<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" initial="busy" datamodel="sce-static" name="second">
  <datamodel>
    <data id="start" sce:type="uint32" expr="0"/>
  </datamodel>
  <state id="busy"><transition event="finish" target="end"/></state>
  <final id="end"/>
</scxml>
"##;

/// The `<invoke>` attributes of a hybrid invoke of the two candidates above.
const HYBRID_ATTRS: &str = r#"srcexpr="pick" sce:candidates="first.scxml second.scxml""#;

fn hybrid_siblings() -> [(&'static str, &'static str); 2] {
    [
        ("first.scxml", HYBRID_FIRST),
        ("second.scxml", HYBRID_SECOND),
    ]
}

/// A `sce-static` parent holding `pick: string` (line 5), `count: uint32` and
/// `ready: bool`, whose first state opens on line 9 and hybrid-invokes with
/// `invoke_attrs` on line 10, so a child written on its own line is on line 11.
fn hybrid_invoking(invoke_attrs: &str, params: &str) -> String {
    format!(
        r##"<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" initial="s" datamodel="sce-static">
  <datamodel>
    <data id="pick" sce:type="string" sce:capacity="32" expr="'first.scxml'"/>
    <data id="count" sce:type="uint32" expr="0"/>
    <data id="ready" sce:type="bool" expr="false"/>
  </datamodel>
  <state id="s">
    <invoke type="scxml" id="child" {invoke_attrs}>
      {params}
    </invoke>
    <transition event="done.invoke.child" target="done"/>
  </state>
  <final id="done"/>
</scxml>
"##
    )
}

#[test]
fn a_hybrid_invoke_among_declared_static_candidates_is_accepted() {
    // `start` is declared by both candidates and `ready` by one: each keeps the
    // names it declares and leaves out the rest (W3C SCXML 6.4.3).
    let document = hybrid_invoking(
        r#"srcexpr="pick" namelist="ready" sce:candidates="first.scxml second.scxml""#,
        r#"<param name="start" expr="count + 1"/>"#,
    );
    for args in [&["check"][..], &["check", "-l", "rust"][..]] {
        let (ok, out) = run_beside(args, &document, &hybrid_siblings());
        assert!(ok, "{args:?}: both candidates are static documents:\n{out}");
    }
}

#[test]
fn a_hybrid_invoke_that_declares_no_candidate_is_refused_on_its_srcexpr() {
    let (ok, out) = run_beside(
        &["check"],
        &hybrid_invoking(r#"srcexpr="pick""#, ""),
        &hybrid_siblings(),
    );
    assert!(!ok, "there is no child to start:\n{out}");
    assert_refused_at(&out, "scxml/static-datamodel-rule", 10);
    assert!(
        out.contains("sce:candidates"),
        "it says what to write:\n{out}"
    );
}

#[test]
fn a_hybrid_invoke_that_produces_its_child_is_refused_on_its_content() {
    // `sce:candidates` beside a `contentexpr` is refused by the parser, before
    // this model is asked (`validation/incompatible-attributes`), so what
    // reaches it is a `contentexpr` that declares no set at all.
    let (ok, out) = run_beside(
        &["check"],
        &hybrid_invoking("", r#"<content expr="pick"/>"#),
        &hybrid_siblings(),
    );
    assert!(
        !ok,
        "a produced document has no finite set to lower:\n{out}"
    );
    assert_refused_at(&out, "scxml/static-datamodel-rule", 11);
    assert!(
        out.contains("no finite set of documents"),
        "it says why:\n{out}"
    );
}

#[test]
fn a_candidate_under_another_data_model_is_refused_on_the_invoke() {
    let ecmascript = HYBRID_FIRST
        .replace(r#"datamodel="sce-static""#, r#"datamodel="ecmascript""#)
        .replace(r#" sce:type="uint32""#, "")
        .replace(r#" sce:type="bool""#, "");
    let (ok, out) = run_beside(
        &["check"],
        &hybrid_invoking(HYBRID_ATTRS, ""),
        &[
            ("first.scxml", &ecmascript),
            ("second.scxml", HYBRID_SECOND),
        ],
    );
    assert!(!ok, "a value has no typed variable to arrive in:\n{out}");
    assert_refused_at(&out, "scxml/static-datamodel-rule", 10);
    assert!(
        out.contains("first.scxml"),
        "it names the candidate:\n{out}"
    );
}

#[test]
fn a_name_no_candidate_declares_is_refused_on_its_param() {
    let (ok, out) = run_beside(
        &["check"],
        &hybrid_invoking(HYBRID_ATTRS, r#"<param name="other" expr="count"/>"#),
        &hybrid_siblings(),
    );
    assert!(!ok, "every candidate would drop it:\n{out}");
    assert_refused_at(&out, "scxml/static-datamodel-rule", 11);
    assert!(out.contains("no candidate declares"), "it says why:\n{out}");
}

#[test]
fn a_value_of_another_type_than_a_candidates_variable_is_refused() {
    // Held to the variable as an `<assign>` to it would be: a bool does not
    // land in a `uint32`, even though the OTHER candidate would take it.
    let (ok, out) = run_beside(
        &["check"],
        &hybrid_invoking(HYBRID_ATTRS, r#"<param name="start" expr="ready"/>"#),
        &hybrid_siblings(),
    );
    assert!(!ok, "a bool is not a uint32:\n{out}");
    assert!(out.contains("ready"), "it names what was written:\n{out}");
}

#[test]
fn a_srcexpr_that_is_not_a_string_is_refused() {
    let (ok, out) = run_beside(
        &["check"],
        &hybrid_invoking(
            r#"srcexpr="count" sce:candidates="first.scxml second.scxml""#,
            "",
        ),
        &hybrid_siblings(),
    );
    assert!(!ok, "a number names no document:\n{out}");
    assert!(out.contains("count"), "it names what was written:\n{out}");
}

#[test]
fn a_hybrid_invoke_is_still_given_its_candidates_under_ecmascript() {
    // The refusals above are of this data model's having no typed place for a
    // value and no finite set of documents, not of `sce:candidates`.
    let document = hybrid_invoking(HYBRID_ATTRS, r#"<param name="start" expr="count"/>"#)
        .replace(r#"datamodel="sce-static""#, r#"datamodel="ecmascript""#)
        .replace(r#" sce:type="uint32""#, "")
        .replace(r#" sce:type="bool""#, "")
        .replace(r#" sce:type="string" sce:capacity="32""#, "");
    let (ok, out) = run_beside(&["check"], &document, &hybrid_siblings());
    assert!(ok, "ecmascript starts a candidate by its value:\n{out}");
}

// ── A <finalize> is run by no machine of this data model ────────────────
//
// The model keeps an `<invoke>`'s `<finalize>` as script text (the parser
// transpiles its actions to one string), so no type rule reaches it, and the
// generated code hands that string to a script engine this data model never
// builds: the Rust body is an empty block and Kotlin reads the engine
// `executeFinalizeForChildEvent` finds absent. Measured 2026-10-01 on the
// generated code of a `sce-static` parent: the document was accepted, `check`
// said nothing, and the assignment never ran.
//
// Running one natively is not a matter of lowering the body: a `<finalize>` runs
// before the next event from ANY of the child's events is processed, to read that
// event's `_event.data`, and no type rule reaches a payload that arrives from
// whichever event comes next. A body that reads no payload has no consumer, so it
// stays refused until a typed form of the payload exists.

/// The control and the refusal's document: `invoking` with a `<finalize>` that
/// assigns `count`, written on the line after the `<invoke>` opens (line 10).
fn finalizing() -> String {
    invoking(r#"<finalize><assign location="count" expr="count + 1"/></finalize>"#)
}

#[test]
fn a_finalize_no_machine_here_would_run_is_refused_on_its_invoke() {
    let (ok, out) = run(&["check"], &finalizing());
    assert!(!ok, "no generated code runs it:\n{out}");
    // The model records the element the `<finalize>` is written in, not the
    // `<finalize>` itself, so the refusal sits on the `<invoke>` (line 9).
    assert_refused_at(&out, "scxml/static-datamodel-rule", 9);
}

#[test]
fn a_finalize_whose_body_has_no_script_is_refused_as_any_body_is() {
    // A `<raise>` has no statement in the script a `<finalize>` is run as, so
    // this body has no script. Read by its script, it was no body at all: the
    // document was accepted and the raise was never run.
    let (ok, out) = run(
        &["check"],
        &invoking(r#"<finalize><raise event="heard"/></finalize>"#),
    );
    assert!(!ok, "no generated code runs it:\n{out}");
    assert_refused_at(&out, "scxml/static-datamodel-rule", 9);
}

#[test]
fn the_finalize_refusal_names_the_invoke_and_says_what_would_happen() {
    let (_, out) = run(&["check"], &finalizing());
    let record = out
        .lines()
        .find(|l| l.contains("\"code\":\"scxml/static-datamodel-rule\""))
        .unwrap_or_else(|| panic!("expected a static-datamodel-rule refusal:\n{out}"));
    assert!(
        record.contains("finalize"),
        "it names the element:\n{record}"
    );
    assert!(record.contains("child"), "it names the invoke:\n{record}");
    assert!(
        record.contains("never run"),
        "it says the body would be accepted and not executed:\n{record}"
    );
}

#[test]
fn an_empty_finalize_beside_a_param_is_refused_as_the_update_it_stands_for() {
    // §scxml-6.5.2 gives an empty `<finalize/>` the meaning "update each
    // `<param location>` from the event's data of that name", and the model
    // writes that update out as script text. Now that a child's `<param>` is
    // accepted, the pair reaches the same refusal a written body does, rather
    // than being accepted and never run.
    let (ok, out) = run(
        &["check"],
        &invoking(r#"<param name="start" location="count"/><finalize/>"#),
    );
    assert!(!ok, "the update it stands for is never run:\n{out}");
    assert_refused_at(&out, "scxml/static-datamodel-rule", 9);
    assert!(out.contains("finalize"), "it names the element:\n{out}");

    // An empty `<finalize/>` with nothing to update is inert, as the clause
    // leaves it.
    let (ok, out) = run(&["check"], &invoking("<finalize/>"));
    assert!(ok, "there is nothing for it to update:\n{out}");
}

#[test]
fn a_finalize_is_still_run_under_ecmascript() {
    // The refusal is of this data model's having no engine to run the text, not
    // of `<finalize>`: `ecmascript` builds one.
    let document = finalizing()
        .replace(r#"datamodel="sce-static""#, r#"datamodel="ecmascript""#)
        .replace(r#" sce:type="uint32""#, "")
        .replace(r#" sce:type="bool""#, "");
    let (ok, out) = run(&["check"], &document);
    assert!(ok, "ecmascript runs a finalize:\n{out}");
}

#[test]
fn a_host_run_invokes_param_is_still_accepted() {
    // The refusal is of a CHILD SESSION's `<param>`. A host-run invoke's is part
    // of the request the host receives, so it has somewhere to arrive, and is
    // judged as a typed expression like any other.
    let host = machine(
        r#"<state id="s">
    <invoke type="x-sce-host" id="h"><param name="k" expr="count"/></invoke>
    <transition event="done.invoke.h" target="done"/>
  </state>"#,
    );
    let (ok, out) = run(&["check"], &host);
    assert!(ok, "a param addressed to the host is not refused:\n{out}");

    // ... and it is judged: a name nothing declares is still refused there.
    let (ok, out) = run(
        &["check"],
        &host.replace(r#"expr="count""#, r#"expr="cuont""#),
    );
    assert!(!ok, "`cuont` is declared nowhere:\n{out}");
    assert!(out.contains("cuont"), "it names what was written:\n{out}");
}

// ── What a <param> carries across to the host ───────────────────────────
//
// A `<param>` of a `<send>` or of an `<invoke>` the host runs is a typed
// expression, read from the machine's fields when the element runs, and it
// crosses as text and as a JSON value. The values every backend spells alike
// are carried; any other is refused where it is written, not dropped or carried
// differently by two backends.

/// A `sce-static` machine whose `<state>` (line 8) sends to the host from its
/// `<onentry>`, with `params` on line 11.
fn sending(params: &str) -> String {
    machine(&format!(
        r#"<state id="s">
    <onentry>
      <send type="x-sce-host" event="notify">
        {params}
      </send>
    </onentry>
    <transition event="go" target="done"/>
  </state>"#
    ))
}

#[test]
fn every_value_a_param_can_carry_is_accepted() {
    for expr in ["count", "ready", "count + 1", "7", "1.5", "'text'"] {
        let params = format!(r#"<param name="k" expr="{expr}"/>"#);
        let (ok, out) = run(&["check"], &sending(&params));
        assert!(
            ok,
            "`{expr}` is a bool, a string, a narrow integer or a real:\n{out}"
        );
    }
    // A location names a variable and is read as one.
    let (ok, out) = run(
        &["check"],
        &sending(r#"<param name="k" location="count"/>"#),
    );
    assert!(ok, "a location names a variable:\n{out}");
}

#[test]
fn a_64_bit_integer_param_is_carried_as_the_text_of_its_digits() {
    // `big` is a 64-bit integer: a backend that reads numbers through a double
    // would carry one past 2^53 with its low bits wrong, and say nothing, so it
    // crosses as text and is accepted at either signedness.
    for ty in ["int64", "uint64"] {
        let document = sending(r#"<param name="k" expr="big"/>"#).replace(
            r#"<data id="ready" sce:type="bool" expr="false"/>"#,
            &format!(r#"<data id="big" sce:type="{ty}" expr="0"/>"#),
        );
        let (ok, out) = run(&["check"], &document);
        assert!(
            ok,
            "a {ty} has a wire spelling, the text of its digits:\n{out}"
        );
    }
}

#[test]
fn a_param_reading_the_events_payload_is_accepted_in_a_transition_on_that_event() {
    // The transition's content runs only for a delivery that carried the
    // payload, as an `<assign>` that reads it does, so a `<send>` of it is
    // carried on like any other value.
    for expr in ["_event.data.dayOfMonth", "_event.data.month + 1"] {
        let (ok, out) = run_record(
            &["check"],
            &record(
                EVERY_FIELD,
                &format!(
                    r#"<state id="s"><transition event="day.picked" type="internal"><send type="x-sce-host" event="forward"><param name="d" expr="{expr}"/></send></transition></state>"#
                ),
            ),
        );
        assert!(
            ok,
            "`{expr}` is read from the payload of the event the transition is on:\n{out}"
        );
    }
}

#[test]
fn a_param_reading_a_payload_that_is_not_in_scope_is_refused_on_its_line() {
    // An entry runs when no event's payload is in scope, a transition on an
    // event that declares no schema has no typed payload to read, and what a
    // `<final>` hands its done event is read as the state is entered.
    let param = r#"<param name="d" expr="_event.data.dayOfMonth"/>"#;
    for (what, states) in [
        (
            "an entry",
            format!(
                r#"<state id="s"><onentry><send type="x-sce-host" event="forward">{param}</send></onentry></state>"#
            ),
        ),
        (
            "a transition on an event with no schema",
            format!(
                r#"<state id="s"><transition event="other" type="internal"><send type="x-sce-host" event="forward">{param}</send></transition></state>"#
            ),
        ),
        (
            "a donedata",
            format!(
                r#"<state id="s"><transition event="go" target="d"/></state><final id="d"><donedata>{param}</donedata></final>"#
            ),
        ),
    ] {
        let (ok, out) = run_record(&["check"], &record(EVERY_FIELD, &states));
        assert!(!ok, "{what}: no payload is in scope to read:\n{out}");
        assert_refused_at(&out, "scxml/static-datamodel-rule", 12);
        assert!(
            out.contains("declares a schema"),
            "{what}: it says where the payload is read:\n{out}"
        );
    }
}

/// A `sce-static` machine whose entry (line 8) sends with `namelist`.
fn sending_by_namelist(namelist: &str) -> String {
    machine(&format!(
        r#"<state id="s"><onentry><send event="notify" namelist="{namelist}"/></onentry></state>"#
    ))
}

#[test]
fn a_send_namelist_names_variables_the_machine_holds() {
    // Each name is the `<param name="x" expr="x"/>` it abbreviates, so a bool
    // and a narrow integer cross as they do in a param.
    let (ok, out) = run(&["check"], &sending_by_namelist("count ready"));
    assert!(ok, "a namelist of variables is typed values:\n{out}");
}

#[test]
fn a_send_namelist_is_lowered_to_the_pairs_it_abbreviates_and_needs_no_engine() {
    // The names are read from the machine's fields when the send runs, as a
    // `<param>`'s value is, so no engine evaluates them and the manifest says so.
    let out_dir = tempdir().expect("tempdir");
    let (ok, out) = run(
        &[
            "generate",
            "-l",
            "go",
            "-o",
            out_dir.path().to_str().expect("a path"),
        ],
        &sending_by_namelist("count ready"),
    );
    assert!(ok, "the machine generates:\n{out}");
    assert!(
        out.contains("\"needs_script_engine\":false"),
        "a namelist of variables needs no script engine:\n{out}"
    );
    let generated: Vec<_> = std::fs::read_dir(out_dir.path())
        .expect("the output directory")
        .map(|entry| entry.expect("an entry").path())
        .filter(|path| path.extension().is_some_and(|e| e == "go"))
        .collect();
    assert_eq!(generated.len(), 1, "one machine: {generated:?}");
    let source = std::fs::read_to_string(&generated[0]).expect("a generated machine");
    for name in ["count", "ready"] {
        assert!(
            source.contains(&format!("Name: \"{name}\"")),
            "`{name}` is carried as a pair of the event's data"
        );
    }
    assert!(
        !source.contains("EvaluateExpression"),
        "no pair is read by an engine"
    );
}

#[test]
fn a_send_namelist_name_is_held_to_the_rule_a_param_is() {
    // A name nothing declares reads no variable.
    let (ok, out) = run(&["check"], &sending_by_namelist("count missing"));
    assert!(!ok, "a name that is no variable is refused:\n{out}");
    assert!(out.contains("missing"), "it names the name:\n{out}");

    // A 64-bit variable crosses as the text of its digits.
    let document = sending_by_namelist("big").replace(
        r#"<data id="ready" sce:type="bool" expr="false"/>"#,
        r#"<data id="big" sce:type="int64" expr="0"/>"#,
    );
    let (ok, out) = run(&["check"], &document);
    assert!(ok, "a 64-bit variable crosses as its digits:\n{out}");
}

// ── A `<send>`'s `<content expr>` names a record ────────────────────────

/// A `sce-static` machine holding the record variable `shown` whose `states`
/// are on line 12.
fn sending_content(states: &str) -> String {
    record(EVERY_FIELD, states)
}

#[test]
fn a_send_content_that_names_a_record_is_accepted() {
    // A record variable, and the payload of the event the transition is on,
    // each the pairs of its fields.
    for states in [
        r#"<state id="s"><onentry><send event="out"><content expr="shown"/></send></onentry></state>"#,
        r#"<state id="s"><transition event="day.picked" type="internal"><send event="out"><content expr="_event.data"/></send></transition></state>"#,
    ] {
        let (ok, out) = run_record(&["check"], &sending_content(states));
        assert!(ok, "a record crosses as the pairs of its fields:\n{out}");
    }
}

#[test]
fn a_send_content_that_names_one_value_is_accepted() {
    // An expression that is no record is the one value the event carries, held
    // to the rule a param's value is: a field of a record and an operation on one.
    for expr in ["shown.year + 1", "shown.month", "shown.year > 2000"] {
        let states = format!(
            r#"<state id="s"><onentry><send event="out"><content expr="{expr}"/></send></onentry></state>"#
        );
        let (ok, out) = run_record(&["check"], &sending_content(&states));
        assert!(ok, "`{expr}` is one value the event carries:\n{out}");
    }
    // A variable of the machine, a bool and a number, each crossing alone.
    for expr in ["count", "ready", "count * 2"] {
        let (ok, out) = run(&["check"], &sending_content_of_a_value(expr));
        assert!(ok, "`{expr}` is one value the event carries:\n{out}");
    }
}

#[test]
fn a_send_content_that_names_no_record_or_value_is_refused_on_its_line() {
    for (what, states) in [
        (
            "the payload of an entry, where none is in scope",
            r#"<state id="s"><onentry><send event="out"><content expr="_event.data"/></send></onentry></state>"#,
        ),
        (
            "a field of the payload of an entry, where none is in scope",
            r#"<state id="s"><onentry><send event="out"><content expr="_event.data.year"/></send></onentry></state>"#,
        ),
    ] {
        let (ok, out) = run_record(&["check"], &sending_content(states));
        assert!(!ok, "{what}: no record or value is named alone:\n{out}");
        assert_refused_at(&out, "scxml/static-datamodel-rule", 12);
    }
    // A <content> beside a <param> breaks the content model of <send>
    // (§scxml-6.2), refused before any expression in it is typed.
    for (what, states) in [
        (
            "a record beside a param",
            r#"<state id="s"><onentry><send event="out"><content expr="shown"/><param name="k" expr="1"/></send></onentry></state>"#,
        ),
        (
            "a value beside a param",
            r#"<state id="s"><onentry><send event="out"><content expr="shown.year + 1"/><param name="k" expr="1"/></send></onentry></state>"#,
        ),
    ] {
        let (ok, out) = run_record(&["check"], &sending_content(states));
        assert!(!ok, "{what}: a content is written alone:\n{out}");
        assert_refused_at(&out, "validation/unexpected-child-element", 12);
    }
    // A `namelist` is an attribute, which no content model sees: the data model
    // refuses it beside the content (§scxml-6.2.4), a record or a value alike.
    for expr in ["count", "count * 2"] {
        let document = sending_content_of_a_value(expr).replace(
            r#"<send event="out">"#,
            r#"<send event="out" namelist="ready">"#,
        );
        let (ok, out) = run(&["check"], &document);
        assert!(!ok, "`{expr}` beside a namelist is refused:\n{out}");
        assert_refused_at(&out, "scxml/static-datamodel-rule", 8);
        assert!(
            out.contains("as <content> or as a `namelist`"),
            "it names the two ways a send carries its data:\n{out}"
        );
    }
}

/// A `sce-static` machine whose entry (line 8) sends the one value `expr`
/// computes as its `<content>`.
fn sending_content_of_a_value(expr: &str) -> String {
    machine(&format!(
        r#"<state id="s"><onentry><send event="out"><content expr="{expr}"/></send></onentry></state>"#
    ))
}

#[test]
fn a_send_content_value_is_held_to_the_rule_a_param_is() {
    // A name nothing declares reads no variable.
    let (ok, out) = run(&["check"], &sending_content_of_a_value("missing"));
    assert!(!ok, "a name that is no variable is refused:\n{out}");
    assert!(out.contains("missing"), "it names the name:\n{out}");

    // A 64-bit variable crosses as the text of its digits, the one value the
    // event carries.
    let document = sending_content_of_a_value("big").replace(
        r#"<data id="ready" sce:type="bool" expr="false"/>"#,
        r#"<data id="big" sce:type="int64" expr="0"/>"#,
    );
    let (ok, out) = run(&["check"], &document);
    assert!(ok, "a 64-bit variable crosses as its digits:\n{out}");
}

#[test]
fn a_send_content_value_is_lowered_to_one_typed_value_and_needs_no_engine() {
    // The value is read from the machine's fields when the send runs, as a
    // `<param>`'s is, so no engine evaluates it and the manifest says so; it is
    // the event's whole data, so it is written as one value and not as a pair.
    let out_dir = tempdir().expect("tempdir");
    let (ok, out) = run(
        &[
            "generate",
            "-l",
            "go",
            "-o",
            out_dir.path().to_str().expect("a path"),
        ],
        &sending_content_of_a_value("count * 2"),
    );
    assert!(ok, "the machine generates:\n{out}");
    assert!(
        out.contains("\"needs_script_engine\":false"),
        "a value named by a content needs no script engine:\n{out}"
    );
    let generated: Vec<_> = std::fs::read_dir(out_dir.path())
        .expect("the output directory")
        .map(|entry| entry.expect("an entry").path())
        .filter(|path| path.extension().is_some_and(|e| e == "go"))
        .collect();
    assert_eq!(generated.len(), 1, "one machine: {generated:?}");
    let source = std::fs::read_to_string(&generated[0]).expect("a generated machine");
    assert!(
        source.contains("sce.ScriptValueToJSON(contentValue)"),
        "the value is the event's whole data"
    );
    assert!(
        !source.contains("Name: \"") && !source.contains("EvaluateExpression"),
        "no pair is built and no engine reads the value"
    );
}

#[test]
fn a_send_content_value_that_cannot_fail_leaves_no_check_of_a_failure() {
    // The expression is cleared once it is lowered. C++ writes the check that
    // ends the block after a value it could not read wherever an expression is
    // left to read, and a variable of the machine cannot fail to be read.
    let out_dir = tempdir().expect("tempdir");
    let (ok, out) = run(
        &[
            "generate",
            "-l",
            "cpp",
            "-o",
            out_dir.path().to_str().expect("a path"),
        ],
        &sending_content_of_a_value("ready"),
    );
    assert!(ok, "the machine generates:\n{out}");
    let generated: String = std::fs::read_dir(out_dir.path())
        .expect("the output directory")
        .map(|entry| entry.expect("an entry").path())
        .filter(|path| path.extension().is_some_and(|e| e == "h"))
        .map(|path| std::fs::read_to_string(path).expect("a generated file"))
        .collect();
    assert!(
        generated.contains("contentValue"),
        "the value is computed as the send runs"
    );
    assert!(
        !generated.contains("paramFailed"),
        "nothing of this send can fail"
    );
}

#[test]
fn a_send_content_record_is_lowered_to_the_pairs_of_its_fields_and_needs_no_engine() {
    // The record is read from the machine's fields when the send runs, as a
    // `<param>`'s value is, so no engine evaluates it and the manifest says so.
    let out_dir = tempdir().expect("tempdir");
    let (ok, out) = run_record(
        &[
            "generate",
            "-l",
            "go",
            "-o",
            out_dir.path().to_str().expect("a path"),
        ],
        &sending_content(
            r#"<state id="s"><onentry><send event="out"><content expr="shown"/></send></onentry></state>"#,
        ),
    );
    assert!(ok, "the machine generates:\n{out}");
    assert!(
        out.contains("\"needs_script_engine\":false"),
        "a record named by a content needs no script engine:\n{out}"
    );
    let generated: Vec<_> = std::fs::read_dir(out_dir.path())
        .expect("the output directory")
        .map(|entry| entry.expect("an entry").path())
        .filter(|path| path.extension().is_some_and(|e| e == "go"))
        .collect();
    assert_eq!(generated.len(), 1, "one machine: {generated:?}");
    let source = std::fs::read_to_string(&generated[0]).expect("a generated machine");
    for field in ["year", "month", "dayOfMonth"] {
        assert!(
            source.contains(&format!("Name: \"{field}\"")),
            "`{field}` is carried as a pair of the event's data"
        );
    }
    assert!(
        !source.contains("EvaluateExpression"),
        "no pair is read by an engine"
    );
}

#[test]
fn a_go_machine_that_joins_text_and_a_number_imports_what_it_names() {
    // The join is written as `strconv.FormatUint` where the statement stands, and
    // a Go file that names a package without importing it does not compile: the
    // import is read from the text the machine's own lowering wrote.
    let document = r#"<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" initial="s" datamodel="sce-static">
  <datamodel>
    <data id="n" sce:type="uint32" expr="7"/>
    <data id="label" sce:type="string" sce:capacity="16" expr="''"/>
  </datamodel>
  <state id="s">
    <transition event="go" type="internal">
      <assign location="label" expr="'n' + n"/>
    </transition>
  </state>
</scxml>
"#;
    let out_dir = tempdir().expect("tempdir");
    let (ok, out) = run(
        &[
            "generate",
            "-l",
            "go",
            "-o",
            out_dir.path().to_str().expect("a path"),
        ],
        document,
    );
    assert!(ok, "the machine generates:\n{out}");
    let generated: Vec<_> = std::fs::read_dir(out_dir.path())
        .expect("the output directory")
        .map(|entry| entry.expect("an entry").path())
        .filter(|path| path.extension().is_some_and(|e| e == "go"))
        .collect();
    assert_eq!(generated.len(), 1, "one machine: {generated:?}");
    let source = std::fs::read_to_string(&generated[0]).expect("a generated machine");
    assert!(
        source.contains("strconv.Format"),
        "the join is written with strconv:\n{source}"
    );
    assert!(
        source.contains("\t\"strconv\""),
        "and the file imports the package it names"
    );
}

#[test]
fn a_namelist_name_that_repeats_a_param_is_refused_for_c() {
    // C11 collects the `<param>`s of one name into one array, in document order,
    // as every engine does. Where a `namelist` name stands among the `<param>`s
    // that share it is not a document order the engines were held to, so a
    // `namelist` name that a `<param>` of the same send already names is refused
    // by name.
    let document = machine(
        r#"<state id="s"><onentry><send event="out" namelist="count"><param name="count" expr="1"/></send></onentry></state>"#,
    );
    let out_dir = tempdir().expect("tempdir");
    let (ok, out) = run(
        &[
            "generate",
            "-l",
            "c",
            "-o",
            out_dir.path().to_str().expect("a path"),
        ],
        &document,
    );
    assert!(!ok, "a name carried twice has no C11 lowering:\n{out}");
    assert!(
        out.contains("a <send> whose namelist names `count`"),
        "it says why:\n{out}"
    );
}

/// The text of the C source `generate -l c` writes for `document`, with `args`.
fn generated_c_source(document: &str, args: &[&str]) -> String {
    let out_dir = tempdir().expect("tempdir");
    let mut all = vec![
        "generate",
        "-l",
        "c",
        "-o",
        out_dir.path().to_str().expect("a path"),
    ];
    all.extend_from_slice(args);
    let (ok, out) = run(&all, document);
    assert!(ok, "C generation is not refused:\n{out}");
    generated_c(out_dir.path())
}

/// How many times the generated `source` writes a pair named `name` into the wire.
fn pairs_named(source: &str, name: &str) -> usize {
    source
        .matches(&format!(
            "sce_forge_wire_pair(&sce_wire_, \"\\\"{name}\\\"\""
        ))
        .count()
        + source
            .matches(&format!(
                "sce_forge_wire_pair(&_host_inv_wire, \"\\\"{name}\\\"\""
            ))
            .count()
}

#[test]
fn a_param_name_that_repeats_is_written_as_pairs_the_wire_collects_for_c() {
    // One array on every engine (ARCHITECTURE.md, "JSON Object Key Order"): the
    // generated code lists the pairs of a name one after another, in document
    // order, and the wire writer of the forge runtime collects them.
    let send = generated_c_source(
        &machine(
            r#"<state id="s"><onentry><send event="x"><param name="k" expr="count"/><param name="j" expr="count"/><param name="k" expr="count + 1"/></send></onentry></state>"#,
        ),
        &[],
    );
    assert_eq!(pairs_named(&send, "k"), 2, "a <send>'s two `k`s:\n{send}");
    assert_eq!(pairs_named(&send, "j"), 1, "and the one `j`:\n{send}");
    let k = send.find("\\\"k\\\"").expect("the first pair of k");
    let k2 = send[k + 1..]
        .find("\\\"k\\\"")
        .expect("the second pair of k")
        + k
        + 1;
    assert!(
        !send[k..k2].contains("\\\"j\\\""),
        "the pairs of a name are listed together, `j` not between them:\n{send}"
    );
    let donedata = generated_c_source(
        &machine(
            r#"<state id="s"><transition event="go" target="fin"/></state>
  <final id="fin"><donedata><param name="k" expr="count"/><param name="k" expr="count + 1"/></donedata></final>"#,
        ),
        &[],
    );
    assert_eq!(
        pairs_named(&donedata, "k"),
        2,
        "a <donedata>'s two `k`s:\n{donedata}"
    );
    let invoke = generated_c_source(
        &invoking_the_host(
            r#"<invoke type="x-sce-host" id="h"><param name="k" expr="count"/><param name="k" expr="count + 1"/></invoke>"#,
        ),
        &["--host-invoker", "x-sce-host"],
    );
    assert_eq!(
        pairs_named(&invoke, "k"),
        2,
        "a host-run <invoke>'s two `k`s:\n{invoke}"
    );
}

/// A `sce-static` machine whose entry (line 8) sends with the attributes `send`.
fn sending_with(send: &str) -> String {
    machine(&format!(
        r#"<state id="s"><onentry><send event="notify" {send}/></onentry></state>"#
    ))
}

#[test]
fn a_send_delayexpr_is_a_string_the_machine_computes() {
    // A literal, and a number joined to its unit: the CSS2 time a delay is
    // written in, read from the machine's fields when the send runs.
    for expr in ["'100ms'", "count + 'ms'", "count + 's'"] {
        let (ok, out) = run(&["check"], &sending_with(&format!(r#"delayexpr="{expr}""#)));
        assert!(ok, "`{expr}` is a string:\n{out}");
    }
}

#[test]
fn a_send_delayexpr_that_is_no_string_or_is_doubled_is_refused_on_its_line() {
    // Each is refused on the line of the send, under the code of the rule it
    // breaks: a type is the expression pass's, a delay written twice the model's.
    for (what, send, code) in [
        (
            "a number, which is no time",
            r#"delayexpr="count""#,
            "expression/type-mismatch",
        ),
        (
            "a delay beside it",
            r#"delay="1s" delayexpr="'2s'""#,
            "scxml/static-datamodel-rule",
        ),
    ] {
        let (ok, out) = run(&["check"], &sending_with(send));
        assert!(!ok, "{what}: no delay is had from it:\n{out}");
        assert_refused_at(&out, code, 8);
    }
    // A name nothing declares reads no variable, whatever the pass that says so.
    let (ok, out) = run(&["check"], &sending_with(r#"delayexpr="missing + 'ms'""#));
    assert!(!ok, "a name no variable declares is refused:\n{out}");
    assert!(out.contains("missing"), "it names the name:\n{out}");
}

#[test]
fn a_send_delayexpr_is_lowered_to_the_string_it_computes_and_needs_no_engine() {
    // Read from the machine's fields when the send runs, as a `<param>`'s value
    // is, so no engine evaluates it: the manifest says so, and says that the
    // machine must be driven with `tick()` for the delay to come due.
    let document = sending_with(r#"delayexpr="count + 'ms'""#);
    // Every backend, C11 too: C11 lowers the joined string since 66e6072f73,
    // and its own test below reads the buffer the data model sizes for it.
    // That test asserts generation, not this manifest, so C11 is held here.
    for language in emitting(ForgeKind::Statechart).map(|language| language.canonical_name()) {
        let out_dir = tempdir().expect("tempdir");
        let (ok, out) = run(
            &[
                "generate",
                "-l",
                language,
                "--go-module-prefix",
                "x/y",
                "-o",
                out_dir.path().to_str().expect("a path"),
            ],
            &document,
        );
        assert!(ok, "{language}: the machine generates:\n{out}");
        assert!(
            out.contains("\"needs_script_engine\":false"),
            "{language}: a delay computed from the fields needs no engine:\n{out}"
        );
        assert!(
            out.contains("\"needs_event_scheduler\":true"),
            "{language}: a delayed send needs the host to drive tick():\n{out}"
        );
    }

    // Go writes the delay as the string it computes and reads it with the one
    // duration reader every engine shares, with no engine to ask.
    let out_dir = tempdir().expect("tempdir");
    let (ok, out) = run(
        &[
            "generate",
            "-l",
            "go",
            "-o",
            out_dir.path().to_str().expect("a path"),
        ],
        &document,
    );
    assert!(ok, "the machine generates:\n{out}");
    let generated: Vec<_> = std::fs::read_dir(out_dir.path())
        .expect("the output directory")
        .map(|entry| entry.expect("an entry").path())
        .filter(|path| path.extension().is_some_and(|e| e == "go"))
        .collect();
    assert_eq!(generated.len(), 1, "one machine: {generated:?}");
    let source = std::fs::read_to_string(&generated[0]).expect("a generated machine");
    assert!(
        source.contains("sce.ParseDelayToUs(sceDelay)"),
        "the computed string is read as a CSS2 time"
    );
    assert!(
        !source.contains("EvaluateExpression"),
        "no engine evaluates the delay"
    );
}

#[test]
fn a_c_send_delay_is_computed_from_its_count_and_any_other_from_its_text() {
    // docs/adr/0134: C11 computes the microseconds where the send runs, a
    // `uint32` count joined to its unit from the count by its sign, with no
    // text to join, and a delay that is only written read as its text.
    let out_dir = tempdir().expect("tempdir");
    let (ok, out) = run(
        &[
            "generate",
            "-l",
            "c",
            "-o",
            out_dir.path().to_str().expect("a path"),
        ],
        &sending_with(r#"delayexpr="count + 'ms'""#),
    );
    assert!(ok, "a count joined to its unit has a C11 lowering:\n{out}");
    let source = generated_c(out_dir.path());
    for spelled in [
        "sce_delay_of_unsigned_count(",
        ", SCE_DELAY_UNIT_MS)",
        "const sce_delay_t _send_delay = ",
    ] {
        assert!(
            source.contains(spelled),
            "the delay is computed from its count, `{spelled}` in:\n{source}"
        );
    }
    assert!(
        !source.contains("SCE_FORGE_CONCAT("),
        "a count is not joined into a text:\n{source}"
    );

    let out_dir = tempdir().expect("tempdir");
    let (ok, out) = run(
        &[
            "generate",
            "-l",
            "c",
            "-o",
            out_dir.path().to_str().expect("a path"),
        ],
        &sending_with(r#"delayexpr="'100ms'""#),
    );
    assert!(
        ok,
        "a string that is only written generates for C11:\n{out}"
    );
    let source = generated_c(out_dir.path());
    assert!(
        source.contains("sce_delay_of_text("),
        "a delay that is only written is read as its text:\n{source}"
    );
}

#[test]
fn a_rust_delay_is_computed_with_no_heap_on_either_profile() {
    // docs/adr/0134: a count joined to its unit is computed from the count by
    // checked arithmetic, with no text, and a delay that joins texts is written
    // into a buffer on the stack the data model sizes (1 + 10 + 1 bytes here),
    // on the std profile and the bare-metal one alike: one emission, no heap.
    for (send, expected) in [
        (
            r#"delayexpr="count + 'ms'""#,
            "::sce_rust_runtime::helpers::send::delay_of_count(",
        ),
        (
            r#"delayexpr="count + 'S'""#,
            "::sce_rust_runtime::helpers::send::DelayUnit::Seconds)",
        ),
        (
            r#"delayexpr="'1' + count + 's'""#,
            "::sce_rust_runtime::helpers::send::parse_delay_to_us(&::sce_rust_runtime::sce_delay_text!(12, ",
        ),
    ] {
        for profile in [&[][..], &["--no-std"][..]] {
            let out_dir = tempdir().expect("tempdir");
            let mut args = vec![
                "generate",
                "-l",
                "rust",
                "-o",
                out_dir.path().to_str().expect("a path"),
            ];
            args.extend_from_slice(profile);
            let (ok, out) = run(&args, &sending_with(send));
            assert!(ok, "{send} {profile:?}: the machine generates:\n{out}");
            let source = generated_with_extension(out_dir.path(), "rs");
            assert!(
                source.contains(expected),
                "{send} {profile:?}: `{expected}` is not in the machine:\n{source}"
            );
            assert!(
                !source.contains("parse_delay_to_us(&format!("),
                "{send} {profile:?}: the delay is joined on the heap:\n{source}"
            );
        }
    }
}

/// The text of every generated file with the extension `ext`.
fn generated_with_extension(dir: &std::path::Path, ext: &str) -> String {
    let mut text = String::new();
    for entry in std::fs::read_dir(dir).expect("the output directory") {
        let path = entry.expect("an entry").path();
        if path.extension().is_some_and(|e| e == ext) {
            text.push_str(&std::fs::read_to_string(&path).expect("a generated file"));
        }
    }
    text
}

#[test]
fn a_delayed_send_carries_its_params_through_the_scheduled_entry_of_a_c_machine_with_no_engine() {
    // §scxml-6.2.4 + §scxml-5.10: the params are read from the machine's fields
    // when the send runs and wait on the entry until it is due, so the entry
    // has room for them and the drain raises the event with them. The send used
    // to be refused when it ran, because that room existed only for a machine
    // with a script engine.
    let out_dir = tempdir().expect("tempdir");
    let document = machine(
        r#"<state id="s"><onentry>
      <send event="notify" delay="1s"><param name="n" expr="count"/></send>
    </onentry></state>"#,
    );
    let (ok, out) = run(
        &[
            "generate",
            "-l",
            "c",
            "-o",
            out_dir.path().to_str().expect("a path"),
        ],
        &document,
    );
    assert!(ok, "a delayed send with a param generates for C11:\n{out}");
    assert!(
        out.contains("\"needs_script_engine\":false"),
        "the machine still needs no engine:\n{out}"
    );
    let header = generated_with_extension(out_dir.path(), "h");
    let source = generated_with_extension(out_dir.path(), "c");
    assert!(
        !source.contains("a combination of attributes this backend cannot emit"),
        "the delayed send is emitted, not refused when it runs:\n{source}"
    );
    // docs/adr/0086, section 8.1: the entry's room is the machine's slot of
    // `_event.data`, and the copy onto it is bounded by that room.
    assert!(
        header.contains("_DATA_LEN];\n    /* W3C SCXML 6.2.4 + C.1: where"),
        "the scheduled entry holds the payload in the machine's slot:\n{header}"
    );
    assert!(
        source.contains("sce_copy_bounded_n(slot->data, payload_json, sizeof(slot->data));"),
        "the payload is copied onto the entry when it is scheduled:\n{source}"
    );
    assert!(
        source.contains("evt.data = ready->data;"),
        "the drain raises the event with the payload it was sent with:\n{source}"
    );
    assert!(
        source.contains("sce_forge_wire_pair(&sce_wire_, \"\\\"n\\\"\""),
        "the pair is written from the machine's field, with no engine:\n{source}"
    );
    assert!(
        !source.contains("luaL_dostring"),
        "no script engine reads the param:\n{source}"
    );
}

#[test]
fn a_c_machine_whose_delayed_sends_carry_nothing_keeps_its_scheduled_entry_free_of_a_payload() {
    // The room for a payload costs the machine's slot of `_event.data` per
    // queued send (docs/adr/0086, section 8.1), so a
    // machine pays it only when its document sends a delayed payload: an
    // undelayed send with params, and a delayed one with none, leave it out.
    for states in [
        r#"<state id="s"><onentry><send event="notify" delay="1s"/></onentry></state>"#,
        r#"<state id="s"><onentry>
      <send event="notify"><param name="n" expr="count"/></send>
      <send event="again" delay="1s"/>
    </onentry></state>"#,
    ] {
        let out_dir = tempdir().expect("tempdir");
        let (ok, out) = run(
            &[
                "generate",
                "-l",
                "c",
                "-o",
                out_dir.path().to_str().expect("a path"),
            ],
            &machine(states),
        );
        assert!(ok, "the machine generates for C11:\n{out}");
        let header = generated_with_extension(out_dir.path(), "h");
        let source = generated_with_extension(out_dir.path(), "c");
        assert!(
            !header.contains("_DATA_LEN];\n    /* W3C SCXML 6.2.4 + C.1: where"),
            "a send with nothing to carry needs no payload on the entry:\n{header}"
        );
        assert!(
            !source.contains("evt.data = ready->data;"),
            "nothing is restored onto the event it raises:\n{source}"
        );
    }
}

/// A `sce-static` machine whose entry (line 8) sends with the attributes `send`
/// and no `event` of its own.
fn sending_event(send: &str) -> String {
    machine(&format!(
        r#"<state id="s"><onentry><send {send}/></onentry></state>"#
    ))
}

#[test]
fn a_send_eventexpr_is_a_string_the_machine_computes() {
    // The name of the event is a string, written out or joined from the machine's
    // fields, read when the send runs.
    for expr in ["'notify'", "'on.' + count", "'go'"] {
        let (ok, out) = run(
            &["check"],
            &sending_event(&format!(r#"eventexpr="{expr}""#)),
        );
        assert!(ok, "`{expr}` is a string:\n{out}");
    }
}

#[test]
fn a_send_eventexpr_that_is_no_string_or_is_doubled_is_refused_on_its_line() {
    for (what, send, code) in [
        (
            "a number, which names no event",
            r#"eventexpr="count""#,
            "expression/type-mismatch",
        ),
        (
            "an event beside it",
            r#"event="a" eventexpr="'b'""#,
            "scxml/static-datamodel-rule",
        ),
    ] {
        let (ok, out) = run(&["check"], &sending_event(send));
        assert!(!ok, "{what}: no event is named by it:\n{out}");
        assert_refused_at(&out, code, 8);
    }
    let (ok, out) = run(&["check"], &sending_event(r#"eventexpr="missing + 'x'""#));
    assert!(!ok, "a name no variable declares is refused:\n{out}");
    assert!(out.contains("missing"), "it names the name:\n{out}");
}

#[test]
fn a_send_eventexpr_is_lowered_to_the_string_it_computes_and_needs_no_engine() {
    // Read from the machine's fields when the send runs, as a `<param>`'s value
    // is, so no engine evaluates it and the manifest says so.
    let document = sending_event(r#"eventexpr="'on.' + count""#);
    // Every backend, C11 too, for the reason the delayexpr test gives.
    for language in emitting(ForgeKind::Statechart).map(|language| language.canonical_name()) {
        let out_dir = tempdir().expect("tempdir");
        let (ok, out) = run(
            &[
                "generate",
                "-l",
                language,
                "--go-module-prefix",
                "x/y",
                "-o",
                out_dir.path().to_str().expect("a path"),
            ],
            &document,
        );
        assert!(ok, "{language}: the machine generates:\n{out}");
        assert!(
            out.contains("\"needs_script_engine\":false"),
            "{language}: an event named by the fields needs no engine:\n{out}"
        );
    }
    // Go delivers the name it computed, with no engine to ask.
    let out_dir = tempdir().expect("tempdir");
    let (ok, out) = run(
        &[
            "generate",
            "-l",
            "go",
            "-o",
            out_dir.path().to_str().expect("a path"),
        ],
        &document,
    );
    assert!(ok, "the machine generates:\n{out}");
    let generated: Vec<_> = std::fs::read_dir(out_dir.path())
        .expect("the output directory")
        .map(|entry| entry.expect("an entry").path())
        .filter(|path| path.extension().is_some_and(|e| e == "go"))
        .collect();
    assert_eq!(generated.len(), 1, "one machine: {generated:?}");
    let source = std::fs::read_to_string(&generated[0]).expect("a generated machine");
    assert!(
        source.contains("engine.SendNamedExternal(sendEventName"),
        "the computed name is the event delivered"
    );
    assert!(
        !source.contains("EvaluateExpression"),
        "no engine evaluates the name"
    );
}

#[test]
fn a_send_eventexpr_that_joins_text_is_written_for_c_into_a_buffer_the_model_sizes() {
    // The join of a literal and a `uint32` is a buffer of 3 + 10 + 1 bytes; a
    // name that is only written out needs none.
    let out_dir = tempdir().expect("tempdir");
    let (ok, out) = run(
        &[
            "generate",
            "-l",
            "c",
            "-o",
            out_dir.path().to_str().expect("a path"),
        ],
        &sending_event(r#"eventexpr="'on.' + count""#),
    );
    assert!(ok, "operands the model sizes have a C11 lowering:\n{out}");
    let source = generated_c(out_dir.path());
    // A statement's joins take the machine's buffer from its start
    // (docs/adr/0175, D11).
    assert!(
        source.contains(
            r#"SCE_FORGE_CONCAT(&sm->scratch.joined[0], 14, sce_forge_wire_string("on.")"#
        ),
        "the join is a part of 3 + 10 + 1 bytes of the machine's buffer:\n{source}"
    );
    assert!(
        !source.contains("SCE_FORGE_CONCAT((char["),
        "no join is written on the stack:\n{source}"
    );
    let header = generated_h(out_dir.path());
    assert!(
        header.contains("    char joined[14];"),
        "the machine's scratch holds the buffer for joins:\n{header}"
    );

    let out_dir = tempdir().expect("tempdir");
    let (ok, out) = run(
        &[
            "generate",
            "-l",
            "c",
            "-o",
            out_dir.path().to_str().expect("a path"),
        ],
        &sending_event(r#"eventexpr="'notify'""#),
    );
    assert!(ok, "a name that is only written generates for C11:\n{out}");
}

/// [`sending_event`] over a machine that also holds the string `prefix`, bounded
/// to six bytes, and the `int8` `level`.
fn sending_event_over_variables(send: &str) -> String {
    sending_event(send).replace(
        r#"<data id="ready" sce:type="bool" expr="false"/>"#,
        r#"<data id="ready" sce:type="bool" expr="false"/>
    <data id="prefix" sce:type="string" sce:capacity="6" expr="'ab'"/>
    <data id="level" sce:type="int8" expr="0"/>"#,
    )
}

#[test]
fn a_join_for_c_is_sized_by_a_variables_capacity_and_an_integers_width() {
    // The C source of the machine whose `eventexpr` is `event`.
    let generate = |event: &str| {
        let out_dir = tempdir().expect("tempdir");
        let (ok, out) = run(
            &[
                "generate",
                "-l",
                "c",
                "-o",
                out_dir.path().to_str().expect("a path"),
            ],
            &sending_event_over_variables(&format!(r#"eventexpr="{event}""#)),
        );
        assert!(ok, "`{event}` has a C11 lowering:\n{out}");
        generated_c(out_dir.path())
    };

    // A string variable by the capacity it declares (6), a literal by its text
    // (1), an `int8` by its three digits and its sign (4), and the terminator.
    let source = generate("prefix + '.' + level");
    assert!(
        joins_into_the_machine(&source, 12, "sce_forge_wire_string("),
        "6 + 1 + 4 + 1 bytes:\n{source}"
    );
    // A chain is one buffer, not a join of a join.
    assert_eq!(
        source.matches("SCE_FORGE_CONCAT(").count(),
        1,
        "one join for the chain:\n{source}"
    );

    // A conditional is as long as its longer branch, whichever it is.
    let source = generate("(ready ? 'ab' : prefix) + 'x'");
    assert!(
        joins_into_the_machine(&source, 8, ""),
        "6 + 1 + 1 bytes:\n{source}"
    );
}

/// A text a C11 machine stores is evaluated once. A join answers the length of
/// what it wrote, by which the text is copied out of the machine's buffer for
/// joins, and any other text, a choice of joins and the variable's own text among
/// them, is handed whole to the one move that measures it. Red where the store
/// writes its value once as the source and again to measure it, which joined
/// every text twice.
#[test]
fn a_text_a_c_machine_stores_is_evaluated_once() {
    let assigned = |expr: &str| {
        let out_dir = tempdir().expect("tempdir");
        let (ok, out) = run(
            &[
                "generate",
                "-l",
                "c",
                "-o",
                out_dir.path().to_str().expect("a path"),
            ],
            &machine_holding(
                r#"<data id="count" sce:type="uint32" expr="0"/>
    <data id="ready" sce:type="bool" expr="false"/>
    <data id="title" sce:type="string" sce:capacity="16" expr="'ab'"/>"#,
                &format!(
                    r#"<state id="s"><onentry><assign location="title" expr="{expr}"/></onentry></state>"#
                ),
            ),
        );
        assert!(ok, "`{expr}` has a C11 lowering:\n{out}");
        generated_c(out_dir.path())
    };
    // The one line of the source that stores the text.
    let store = |source: &str| {
        let stores: Vec<&str> = source
            .lines()
            .filter(|line| line.contains("(sm->policy.v_title.data, "))
            .map(str::trim)
            .collect();
        assert_eq!(stores.len(), 1, "one store:\n{source}");
        stores[0].to_string()
    };

    let joined = store(&assigned("'n' + count"));
    assert!(
        joined.contains(
            "memcpy(sm->policy.v_title.data, &sm->scratch.joined[0], \
             SCE_FORGE_CONCAT_LENGTH(&sm->scratch.joined[0], 12, sce_forge_wire_string(\"n\"), "
        ),
        "{joined}"
    );
    assert_eq!(joined.matches("SCE_FORGE_CONCAT").count(), 1, "{joined}");

    let chosen = store(&assigned("ready ? 'n' + count : 'none'"));
    assert!(
        chosen.contains("sce_text_move(sm->policy.v_title.data, "),
        "{chosen}"
    );
    assert_eq!(chosen.matches("SCE_FORGE_CONCAT(").count(), 1, "{chosen}");

    let own = store(&assigned("title"));
    assert!(
        own.contains("sce_text_move(sm->policy.v_title.data, sm->policy.v_title.data);"),
        "{own}"
    );
}

/// docs/adr/0175, D11: the argument of a host's action that joins text is
/// written into the buffer the machine holds for joins, which its scratch holds
/// as long as the action's join though no statement of the machine joins
/// anything. Red if the host's calls write their joins on the stack, or if the
/// machine's buffer leaves out what they take.
#[test]
fn a_host_actions_join_is_written_for_c_into_the_machines_buffer_for_joins() {
    let out_dir = tempdir().expect("tempdir");
    let (ok, out) = run(
        &[
            "generate",
            "-l",
            "c",
            "-o",
            out_dir.path().to_str().expect("a path"),
        ],
        &machine(
            r#"<state id="s"><onentry><sce:action name="show" effect="notice"><sce:arg name="text" expr="'on.' + count"/></sce:action></onentry></state>"#,
        ),
    );
    assert!(
        ok,
        "a host's action that joins text generates for C11:\n{out}"
    );
    let source = generated_c(out_dir.path());
    assert!(
        source.contains(
            r#"SCE_FORGE_CONCAT(&sm->scratch.joined[0], 14, sce_forge_wire_string("on.")"#
        ),
        "the join is a part of 3 + 10 + 1 bytes of the machine's buffer:\n{source}"
    );
    assert!(
        !source.contains("SCE_FORGE_CONCAT((char["),
        "no join is written on the stack:\n{source}"
    );
    let header = generated_h(out_dir.path());
    assert!(
        header.contains("    char joined[14];"),
        "the machine's scratch holds the buffer the action's join takes:\n{header}"
    );
}

// ── A `<cancel>`'s `sendidexpr` is a string the machine computes ────────

/// A `sce-static` machine whose entry (line 8) cancels with the attributes
/// `cancel`.
fn cancelling(cancel: &str) -> String {
    machine(&format!(
        r#"<state id="s"><onentry><cancel {cancel}/></onentry></state>"#
    ))
}

#[test]
fn a_cancel_sendidexpr_is_a_string_the_machine_computes() {
    // The id of the send to remove is a string, written out or joined from the
    // machine's fields, read when the cancel runs.
    for expr in ["'timer'", "'timer.' + count", "ready ? 'a' : 'b'"] {
        let (ok, out) = run(&["check"], &cancelling(&format!(r#"sendidexpr="{expr}""#)));
        assert!(ok, "`{expr}` is a string:\n{out}");
    }
}

#[test]
fn a_cancel_sendidexpr_that_is_no_string_or_is_doubled_is_refused_on_its_line() {
    for (what, cancel, code) in [
        (
            "a number, which names no send",
            r#"sendidexpr="count""#,
            "expression/type-mismatch",
        ),
        (
            "a sendid beside it",
            r#"sendid="a" sendidexpr="'b'""#,
            "scxml/static-datamodel-rule",
        ),
    ] {
        let (ok, out) = run(&["check"], &cancelling(cancel));
        assert!(!ok, "{what}: no send is named by it:\n{out}");
        assert_refused_at(&out, code, 8);
    }
    let (ok, out) = run(&["check"], &cancelling(r#"sendidexpr="missing + 'x'""#));
    assert!(!ok, "an id no variable declares is refused:\n{out}");
    assert!(out.contains("missing"), "it names the name:\n{out}");
}

#[test]
fn a_cancel_sendidexpr_is_lowered_to_the_string_it_computes_and_needs_no_engine() {
    // Read from the machine's fields when the cancel runs, so no engine
    // evaluates it and the manifest says so.
    let document = cancelling(r#"sendidexpr="'timer.' + count""#);
    // Every backend, C11 too, for the reason the delayexpr test gives.
    for language in emitting(ForgeKind::Statechart).map(|language| language.canonical_name()) {
        let out_dir = tempdir().expect("tempdir");
        let (ok, out) = run(
            &[
                "generate",
                "-l",
                language,
                "--go-module-prefix",
                "x/y",
                "-o",
                out_dir.path().to_str().expect("a path"),
            ],
            &document,
        );
        assert!(ok, "{language}: the machine generates:\n{out}");
        assert!(
            out.contains("\"needs_script_engine\":false"),
            "{language}: an id computed from the fields needs no engine:\n{out}"
        );
    }
    // Go hands the scheduler the id it computed, with no engine to ask.
    let out_dir = tempdir().expect("tempdir");
    let (ok, out) = run(
        &[
            "generate",
            "-l",
            "go",
            "-o",
            out_dir.path().to_str().expect("a path"),
        ],
        &document,
    );
    assert!(ok, "the machine generates:\n{out}");
    let generated: Vec<_> = std::fs::read_dir(out_dir.path())
        .expect("the output directory")
        .map(|entry| entry.expect("an entry").path())
        .filter(|path| path.extension().is_some_and(|e| e == "go"))
        .collect();
    assert_eq!(generated.len(), 1, "one machine: {generated:?}");
    let source = std::fs::read_to_string(&generated[0]).expect("a generated machine");
    assert!(
        source.contains("engine.CancelEvent(cancelSendID)"),
        "the computed id is the one cancelled"
    );
    assert!(
        !source.contains("EvaluateExpression"),
        "no engine evaluates the id"
    );
}

#[test]
fn a_cancel_sendidexpr_that_joins_text_is_written_for_c_into_a_buffer_the_model_sizes() {
    // The join of a literal and a `uint32` is a buffer of 6 + 10 + 1 bytes; an
    // id that is only written out needs none.
    let out_dir = tempdir().expect("tempdir");
    let (ok, out) = run(
        &[
            "generate",
            "-l",
            "c",
            "-o",
            out_dir.path().to_str().expect("a path"),
        ],
        &cancelling(r#"sendidexpr="'timer.' + count""#),
    );
    assert!(ok, "operands the model sizes have a C11 lowering:\n{out}");
    let source = generated_c(out_dir.path());
    assert!(
        joins_into_the_machine(&source, 17, r#"sce_forge_wire_string("timer.")"#),
        "the join is a part of 6 + 10 + 1 bytes of the machine's buffer:\n{source}"
    );

    let out_dir = tempdir().expect("tempdir");
    let (ok, out) = run(
        &[
            "generate",
            "-l",
            "c",
            "-o",
            out_dir.path().to_str().expect("a path"),
        ],
        &cancelling(r#"sendidexpr="'timer'""#),
    );
    assert!(ok, "an id that is only written generates for C11:\n{out}");
}

// ── A `<send>`'s `idlocation` is a string variable the machine writes to ──

/// A `sce-static` machine holding `data` (on line 5) whose entry (line 7) sends
/// with the attributes `send`.
fn identifying(data: &str, send: &str) -> String {
    format!(
        r##"<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" initial="s" datamodel="sce-static">
  <datamodel>
    {data}
  </datamodel>
  <state id="s"><onentry><send {send}/></onentry></state>
  <final id="done"/>
</scxml>
"##
    )
}

const ID_HOLDER: &str = r#"<data id="id" sce:type="string" sce:capacity="32" expr="''"/>"#;

#[test]
fn a_send_idlocation_names_a_string_variable_the_id_fits() {
    // A string variable declares the most bytes it holds; one that holds the id
    // declares at least the longest the machine generates (31 bytes) and a
    // terminator's room, which is what a C buffer needs.
    for data in [
        ID_HOLDER,
        r#"<data id="id" sce:type="string" sce:capacity="64" expr="''"/>"#,
    ] {
        let (ok, out) = run(
            &["check"],
            &identifying(data, r#"idlocation="id" event="e" delay="1s""#),
        );
        assert!(ok, "`{data}` holds the id:\n{out}");
    }
}

/// [`invoking_with`]'s state, its `<invoke>` writing no `id` and keeping the id
/// each start is started under in `held`, in a machine whose one variable `data`
/// declares: the `<invoke>` is on line 8.
fn invoking_into_held(data: &str) -> String {
    machine_holding(
        data,
        &invoke_state(
            r#"idlocation="held""#,
            "",
            r#"<data id="start" sce:type="uint32" expr="0"/>"#,
        ),
    )
}

/// A machine that starts the in-line child `kid`, whose own state starts a
/// grandchild with no `id` and keeps the id it is started under in `kid`'s
/// variable `held` (`kid_data` declares it).
fn invoking_below(kid_data: &str) -> String {
    format!(
        r##"<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" version="1.0" initial="s" datamodel="sce-static">
  <state id="s"><invoke type="scxml" id="kid"><content><scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" version="1.0" initial="k" datamodel="sce-static"><datamodel>{kid_data}</datamodel><state id="k"><invoke type="scxml" idlocation="held"><content><scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="c" datamodel="sce-static"><final id="c"/></scxml></content></invoke></state></scxml></content></invoke></state>
  <final id="done"/>
</scxml>
"##
    )
}

#[test]
fn an_invoke_idlocation_names_a_string_variable_the_started_id_fits() {
    // docs/adr/0045: each start of a child session is started under
    // `<state>.<start>.<id>`, the id its events carry and a saved tree holds, and
    // `idlocation` keeps it in a string variable whose bound it fits. Every
    // backend that lowers `sce-static` writes it, for an `idlocation` in a child
    // written in place too, which `check` asks of the document it is given: a run
    // that generated the document and failed on its child would stop a
    // regeneration midway. Swift, which writes a statechart in part, is among them.
    let held = r#"<data id="held" sce:type="string" sce:capacity="64" expr="''"/>"#;
    for document in [invoking_into_held(held), invoking_below(held)] {
        for written in
            emitting_in_part(ForgeKind::Statechart).map(|language| language.canonical_name())
        {
            let (ok, out) = run(&["check", "-l", written], &document);
            assert!(ok, "{written}: the started id has a place to go:\n{out}");
        }
    }
}

#[test]
fn a_host_run_invoke_idlocation_is_refused_on_its_line() {
    // A host-run invocation is started under the id the build wrote, so there is
    // no started id to keep: `id` names it.
    // The `<invoke>` is on line 7.
    let document = machine_holding(
        r#"<data id="held" sce:type="string" sce:capacity="64" expr="''"/>"#,
        r#"<state id="s"><invoke type="x-job" idlocation="held"/></state>"#,
    );
    let (ok, out) = run(
        &["check", "-l", "rust", "--host-invoker", "x-job"],
        &document,
    );
    assert!(!ok, "a host-run invocation has no started id:\n{out}");
    assert_refused_at(&out, "scxml/static-datamodel-rule", 7);
    assert!(out.contains("write `id`"), "it says what to write:\n{out}");
}

#[test]
fn an_invoke_idlocation_that_cannot_hold_the_started_id_or_names_no_string_is_refused() {
    for (what, data) in [
        (
            "a variable whose bound the id does not fit",
            r#"<data id="held" sce:type="string" sce:capacity="16" expr="''"/>"#,
        ),
        (
            "a variable that is no string",
            r#"<data id="held" sce:type="uint32" expr="0"/>"#,
        ),
        (
            "a variable no <data> declares",
            r#"<data id="other" sce:type="string" sce:capacity="64" expr="''"/>"#,
        ),
    ] {
        let (ok, out) = run(&["check", "-l", "rust"], &invoking_into_held(data));
        assert!(!ok, "{what}: the started id has nowhere to go:\n{out}");
        assert_refused_at(&out, "scxml/static-datamodel-rule", 8);
        assert!(out.contains("idlocation"), "{what}: {out}");
    }
}

#[test]
fn a_send_idlocation_that_cannot_hold_the_id_or_names_no_variable_is_refused_on_its_line() {
    for (what, data, send) in [
        (
            "a variable whose bound the id does not fit",
            r#"<data id="id" sce:type="string" sce:capacity="31" expr="''"/>"#,
            r#"idlocation="id" event="e""#,
        ),
        (
            "a variable that is no string",
            r#"<data id="id" sce:type="uint32" expr="0"/>"#,
            r#"idlocation="id" event="e""#,
        ),
        (
            "a variable no <data> declares",
            ID_HOLDER,
            r#"idlocation="missing" event="e""#,
        ),
        (
            "an id written beside the one generated",
            ID_HOLDER,
            r#"id="a" idlocation="id" event="e""#,
        ),
    ] {
        let (ok, out) = run(&["check"], &identifying(data, send));
        assert!(!ok, "{what}: the id has nowhere to go:\n{out}");
        assert_refused_at(&out, "scxml/static-datamodel-rule", 7);
    }
    // The refusal says what bound the id needs.
    let (_, out) = run(
        &["check"],
        &identifying(
            r#"<data id="id" sce:type="string" sce:capacity="31" expr="''"/>"#,
            r#"idlocation="id" event="e""#,
        ),
    );
    assert!(
        out.contains("31 UTF-8 bytes") && out.contains("at least 32"),
        "it names the longest id and the bound it needs:\n{out}"
    );
}

#[test]
fn the_bound_the_judge_holds_an_id_holder_to_is_the_one_every_runtime_states() {
    // The judge's number and the runtimes' are one fact written twice: the
    // longest id (`_auto_send_` and the twenty digits of the largest count).
    let runtime = std::fs::read_to_string(
        repo_root().join("backends/rust/runtime/src/helpers/unique_id_generator.rs"),
    )
    .expect("the Rust runtime's id generator");
    let stated = format!(
        "pub const AUTO_SEND_ID_MAX_LEN: usize = {};",
        sce_build::forge::static_datamodel::AUTO_SEND_ID_MAX_BYTES
    );
    assert!(
        runtime.contains(&stated),
        "the runtime states the same longest id: `{stated}`"
    );
    assert_eq!(
        "_auto_send_".len() + u64::MAX.to_string().len(),
        sce_build::forge::static_datamodel::AUTO_SEND_ID_MAX_BYTES as usize,
        "and it is what the format makes of the largest count"
    );
}

#[test]
fn a_send_idlocation_is_lowered_to_a_write_of_the_machines_own_count_and_needs_no_engine() {
    // The machine counts the ids it generates and writes the next one to the
    // variable, ahead of everything else the send does, so no engine stores it
    // and the manifest says so. The send is then known by the id that variable
    // holds, read back from it. Each backend spells these its own way.
    let document = identifying(ID_HOLDER, r#"idlocation="id" event="e" delay="1s""#);
    for (language, counter, read_back, no_engine_store) in [
        (
            "rust",
            "engine.next_auto_send_id()",
            "let send_id_text: String = self.v_id.to_string();",
            "store_id_in_location",
        ),
        (
            "go",
            "engine.NextAutoSendID()",
            "sendID := p.vId",
            "storeIDInLocation",
        ),
        (
            "kotlin",
            "nextAutoSendId()",
            "val sendIdGenerated: String = vId",
            "storeIdInLocation",
        ),
        (
            "python",
            "engine._next_auto_sendid()",
            "_sid = self.v_id",
            "self._resolve_send_id(",
        ),
        (
            "cpp",
            "engine.nextAutoSendId()",
            "std::string sendId = std::string(v_id);",
            "storeIdInLocation",
        ),
        (
            "c",
            // Taken once: the move into the variable evaluates its value once,
            // and a count taken twice would be two ids.
            "sce_text_move(sm->policy.v_id.data, sce_next_auto_send_id(&sm->auto_send_seq",
            "const char *_sce_send_id = sm->policy.v_id.data;",
            "_idloc_ok",
        ),
    ] {
        let (out, files) = generated_code(language, &document);
        assert!(
            out.contains("\"needs_script_engine\":false"),
            "{language}: an id the machine counts needs no engine:\n{out}"
        );
        let code: String = files.values().cloned().collect::<Vec<_>>().join("\n");
        assert!(
            code.contains(counter),
            "{language}: the machine generates the id from its own count (`{counter}`)"
        );
        assert!(
            code.contains(read_back),
            "{language}: the send is known by the id the variable holds (`{read_back}`)"
        );
        assert!(
            !code.contains(no_engine_store),
            "{language}: no engine stores the id (`{no_engine_store}`)"
        );
    }
}

#[test]
fn a_c_machine_carries_a_count_and_a_buffer_only_when_it_generates_an_id() {
    let (_, with_id) = generated_code(
        "c",
        &identifying(ID_HOLDER, r#"idlocation="id" event="e" delay="1s""#),
    );
    let header: String = with_id
        .iter()
        .filter(|(name, _)| name.ends_with(".h"))
        .map(|(_, text)| text.as_str())
        .collect();
    assert!(header.contains("uint64_t auto_send_seq;"), "the count");
    assert!(
        header.contains("char auto_send_id[SCE_AUTO_SEND_ID_BUF_LEN];"),
        "the buffer the id is formatted into"
    );
    assert!(
        header.contains("SCE_STATIC_ASSERT(SCE_MAX_ID_LEN >= SCE_AUTO_SEND_ID_BUF_LEN"),
        "an id is never cut short into another's"
    );

    let (_, without_id) = generated_code("c", &identifying(ID_HOLDER, r#"event="e" delay="1s""#));
    let header: String = without_id
        .iter()
        .filter(|(name, _)| name.ends_with(".h"))
        .map(|(_, text)| text.as_str())
        .collect();
    assert!(
        !header.contains("auto_send_seq"),
        "a machine that generates no id carries no count"
    );
}

/// A `sce-static` machine holding the record variable `shown` whose `<final>`
/// carries a `<donedata>` of `content`, all on line 12.
fn finishing_with_a_record(content: &str) -> String {
    record(
        EVERY_FIELD,
        &format!(
            r#"<state id="s"><transition event="go" target="d"/></state><final id="d"><donedata>{content}</donedata></final>"#
        ),
    )
}

#[test]
fn a_donedata_content_that_names_a_record_is_the_pairs_of_its_fields() {
    // Read as the state is entered, from the machine's fields, so no engine
    // evaluates it and the manifest says so.
    let content = r#"<content expr="shown"/>"#;
    let (ok, out) = run_record(&["check"], &finishing_with_a_record(content));
    assert!(ok, "a record crosses as the pairs of its fields:\n{out}");

    let out_dir = tempdir().expect("tempdir");
    let (ok, out) = run_record(
        &[
            "generate",
            "-l",
            "go",
            "-o",
            out_dir.path().to_str().expect("a path"),
        ],
        &finishing_with_a_record(content),
    );
    assert!(ok, "the machine generates:\n{out}");
    assert!(
        out.contains("\"needs_script_engine\":false"),
        "a record named by a donedata content needs no script engine:\n{out}"
    );
    let generated: Vec<_> = std::fs::read_dir(out_dir.path())
        .expect("the output directory")
        .map(|entry| entry.expect("an entry").path())
        .filter(|path| path.extension().is_some_and(|e| e == "go"))
        .collect();
    assert_eq!(generated.len(), 1, "one machine: {generated:?}");
    let source = std::fs::read_to_string(&generated[0]).expect("a generated machine");
    for field in ["year", "month", "dayOfMonth"] {
        assert!(
            source.contains(&format!("\\\"{field}\\\":")),
            "`{field}` is a pair of the done event's data"
        );
    }

    // C11 writes the pairs as one JSON object of its own, so it is asked too.
    let out_dir = tempdir().expect("tempdir");
    let (ok, out) = run_record(
        &[
            "generate",
            "-l",
            "c",
            "-o",
            out_dir.path().to_str().expect("a path"),
        ],
        &finishing_with_a_record(content),
    );
    assert!(ok, "the machine generates for C11:\n{out}");
}

#[test]
fn a_donedata_content_that_names_no_record_or_value_is_refused_on_its_line() {
    for (what, content) in [
        (
            "the payload, which no event has where a state is entered",
            r#"<content expr="_event.data"/>"#,
        ),
        (
            "a field of the payload, which no event has where a state is entered",
            r#"<content expr="_event.data.year"/>"#,
        ),
    ] {
        let (ok, out) = run_record(&["check"], &finishing_with_a_record(content));
        assert!(!ok, "{what}: no record or value is named alone:\n{out}");
        assert_refused_at(&out, "scxml/static-datamodel-rule", 12);
    }
    // A <content> beside a <param> breaks the content model of <donedata>
    // (§scxml-5.5), refused before any expression in it is typed.
    for (what, content) in [
        (
            "a record beside a param",
            r#"<content expr="shown"/><param name="k" expr="1"/>"#,
        ),
        (
            "a value beside a param",
            r#"<content expr="shown.year + 1"/><param name="k" expr="1"/>"#,
        ),
    ] {
        let (ok, out) = run_record(&["check"], &finishing_with_a_record(content));
        assert!(!ok, "{what}: a content is written alone:\n{out}");
        assert_refused_at(&out, "validation/unexpected-child-element", 12);
    }
}

#[test]
fn a_donedata_content_that_names_one_value_is_accepted() {
    // An expression that is no record is the one value the done event carries,
    // held to the rule a param's value is, as a `<send>`'s content is.
    for expr in ["shown.year + 1", "shown.month", "shown.year > 2000"] {
        let content = format!(r#"<content expr="{expr}"/>"#);
        let (ok, out) = run_record(&["check"], &finishing_with_a_record(&content));
        assert!(ok, "`{expr}` is one value the done event carries:\n{out}");
    }
    for expr in ["count", "ready", "count * 2"] {
        let content = format!(r#"<content expr="{expr}"/>"#);
        let (ok, out) = run(&["check"], &finishing(&content));
        assert!(ok, "`{expr}` is one value the done event carries:\n{out}");
    }
}

#[test]
fn a_donedata_content_value_is_held_to_the_rule_a_param_is() {
    // A name nothing declares reads no variable.
    let (ok, out) = run(&["check"], &finishing(r#"<content expr="missing"/>"#));
    assert!(!ok, "a name that is no variable is refused:\n{out}");
    assert!(out.contains("missing"), "it names the name:\n{out}");

    // A 64-bit variable crosses as the text of its digits, the one value the
    // done event carries.
    let document = finishing(r#"<content expr="big"/>"#).replace(
        r#"<data id="ready" sce:type="bool" expr="false"/>"#,
        r#"<data id="big" sce:type="int64" expr="0"/>"#,
    );
    let (ok, out) = run(&["check"], &document);
    assert!(ok, "a 64-bit variable crosses as its digits:\n{out}");
}

#[test]
fn a_donedata_content_value_is_lowered_to_one_typed_value_and_needs_no_engine() {
    // The value is read from the machine's fields when the state is entered, as
    // a `<param>`'s is, so no engine evaluates it and the manifest says so; it is
    // the done event's whole data, so it is written as one value, not as pairs.
    let out_dir = tempdir().expect("tempdir");
    let (ok, out) = run(
        &[
            "generate",
            "-l",
            "go",
            "-o",
            out_dir.path().to_str().expect("a path"),
        ],
        &finishing(r#"<content expr="count * 2"/>"#),
    );
    assert!(ok, "the machine generates:\n{out}");
    assert!(
        out.contains("\"needs_script_engine\":false"),
        "a value named by a donedata content needs no script engine:\n{out}"
    );
    let generated: Vec<_> = std::fs::read_dir(out_dir.path())
        .expect("the output directory")
        .map(|entry| entry.expect("an entry").path())
        .filter(|path| path.extension().is_some_and(|e| e == "go"))
        .collect();
    assert_eq!(generated.len(), 1, "one machine: {generated:?}");
    let source = std::fs::read_to_string(&generated[0]).expect("a generated machine");
    assert!(
        source.contains("doneEventData = sce.ScriptValueToJSON(contentValue)"),
        "the value is the done event's whole data"
    );
    assert!(
        !source.contains("EvaluateExpression"),
        "no engine reads the value"
    );
}

// ── A `<donedata>` param is the same value on the same wire ─────────────

/// A `sce-static` machine whose `<final>` (line 9) carries a `<donedata>`
/// (line 10) with `params` on line 11.
fn finishing(params: &str) -> String {
    machine(r#"<state id="s"><transition event="go" target="done"/></state>"#).replace(
        r#"<final id="done"/>"#,
        &format!(
            "<final id=\"done\">\n    <donedata>\n      {params}\n    </donedata>\n  </final>"
        ),
    )
}

#[test]
fn every_value_a_donedata_param_can_carry_is_accepted() {
    for expr in ["count", "ready", "count + 1", "7", "1.5", "'text'"] {
        let params = format!(r#"<param name="k" expr="{expr}"/>"#);
        let (ok, out) = run(&["check"], &finishing(&params));
        assert!(
            ok,
            "`{expr}` is a bool, a string, a narrow integer or a real:\n{out}"
        );
    }
    // A location names a variable and is read as one.
    let (ok, out) = run(
        &["check"],
        &finishing(r#"<param name="k" location="count"/>"#),
    );
    assert!(ok, "a location names a variable:\n{out}");
}

#[test]
fn a_donedata_param_of_a_64_bit_integer_is_carried_as_the_text_of_its_digits() {
    // The rule is the one a `<send>`'s param is held to, stated once.
    for ty in ["int64", "uint64"] {
        let document = finishing(r#"<param name="k" expr="big"/>"#).replace(
            r#"<data id="ready" sce:type="bool" expr="false"/>"#,
            &format!(r#"<data id="big" sce:type="{ty}" expr="0"/>"#),
        );
        let (ok, out) = run(&["check"], &document);
        assert!(
            ok,
            "a {ty} has a wire spelling, the text of its digits:\n{out}"
        );
    }
}

#[test]
fn a_donedata_param_naming_a_variable_that_is_not_declared_is_refused_on_its_line() {
    // Only an `expr` was judged once; a `location` reached an engine unread.
    let (ok, out) = run(
        &["check"],
        &finishing(r#"<param name="k" location="missing"/>"#),
    );
    assert!(
        !ok,
        "a location names a variable the machine declares:\n{out}"
    );
    assert_refused_at(&out, "expression/unknown-identifier", 11);
}

#[test]
fn a_donedata_param_is_lowered_to_native_code_and_not_handed_to_an_engine() {
    // Measured 2026-10-03: judged, accepted and never lowered. The Rust machine
    // called `ensure_script_engine`, which a sce-static machine does not have,
    // and the Kotlin machine raised its done event with no data at all. The
    // manifest says `needs_script_engine:false` either way, so what is read is
    // the generated machine.
    let document = finishing(r#"<param name="k" expr="count + 1"/>"#);
    for (language, extension, native, engine) in [
        ("rust", "rs", "json_parts", "ensure_script_engine"),
        ("kotlin", "kt", "doneParams", "evaluateExpr"),
        (
            "go",
            "go",
            "ScriptValueToJSON(sceValue)",
            "EvaluateExpression",
        ),
        // The generated module keeps its engine helpers whatever the document
        // is, so the spelling that reads a donedata param is the one looked for:
        // a pair whose value is the engine's answer, joined to its name.
        (
            "python",
            "py",
            "_ScriptValue.of(",
            "+ engine._script_engine.evaluate_expression(",
        ),
    ] {
        let out_dir = tempdir().expect("tempdir");
        let (ok, out) = run(
            &[
                "generate",
                "-l",
                language,
                "-o",
                out_dir.path().to_str().expect("a path"),
            ],
            &document,
        );
        assert!(ok, "{language}: the machine generates:\n{out}");
        let generated: Vec<_> = std::fs::read_dir(out_dir.path())
            .expect("the output directory")
            .map(|entry| entry.expect("an entry").path())
            .filter(|path| path.extension().is_some_and(|e| e == extension))
            // A C11 or C++ machine's saved state is a unit of its own beside
            // it (docs/adr/0110, D2; docs/adr/0236, D3), not a second machine.
            .filter(|path| {
                !path
                    .file_stem()
                    .is_some_and(|s| s.to_string_lossy().ends_with("_saved"))
            })
            .collect();
        assert_eq!(generated.len(), 1, "{language}: one machine: {generated:?}");
        let source = std::fs::read_to_string(&generated[0]).expect("a generated machine");
        assert!(
            source.contains(native),
            "{language}: the donedata is built from the lowered value"
        );
        assert!(
            !source.contains(engine),
            "{language}: no script engine reads a donedata param"
        );
    }
}

#[test]
fn a_go_send_param_is_lowered_to_native_code_and_not_handed_to_an_engine() {
    // Go refused a <send> carrying a <param> by name until its value was lowered
    // as the other targets lower it. The manifest says `needs_script_engine:false`
    // either way, so what is read is the generated machine: the value is computed
    // into a local from the machine's own fields and no engine evaluates it.
    let document = machine(
        r#"<state id="s">
    <transition event="go" type="internal">
      <send event="note"><param name="k" expr="count + 1"/></send>
    </transition>
  </state>"#,
    );
    let out_dir = tempdir().expect("tempdir");
    let (ok, out) = run(
        &[
            "generate",
            "-l",
            "go",
            "-o",
            out_dir.path().to_str().expect("a path"),
        ],
        &document,
    );
    assert!(ok, "the machine generates:\n{out}");
    assert!(
        out.contains("\"needs_script_engine\":false"),
        "a sce-static machine's params are read from its fields:\n{out}"
    );
    let generated: Vec<_> = std::fs::read_dir(out_dir.path())
        .expect("the output directory")
        .map(|entry| entry.expect("an entry").path())
        .filter(|path| path.extension().is_some_and(|e| e == "go"))
        .collect();
    assert_eq!(generated.len(), 1, "one machine: {generated:?}");
    let source = std::fs::read_to_string(&generated[0]).expect("a generated machine");
    assert!(
        source.contains("sce.EventDataParam{Name: \"k\", Value: sceValue}"),
        "the pair is built from the lowered value"
    );
    assert!(
        !source.contains("EvaluateExpression"),
        "no script engine reads a send param"
    );
}

#[test]
fn a_python_send_param_is_lowered_to_native_code_and_not_handed_to_an_engine() {
    // Python refused a <send> carrying a <param> by name until its value was
    // lowered as the other targets lower it. The generated module keeps the
    // helper that evaluates a payload through the engine whatever the document
    // is, and a host-run `<invoke>`'s helper calls it too, so what is looked for
    // is the call a `<send>` makes: absent, the pair is built from the lowered
    // value.
    let document = machine(
        r#"<state id="s">
    <transition event="go" type="internal">
      <send event="note"><param name="k" expr="count + 1"/></send>
    </transition>
  </state>"#,
    );
    let out_dir = tempdir().expect("tempdir");
    let (ok, out) = run(
        &[
            "generate",
            "-l",
            "python",
            "-o",
            out_dir.path().to_str().expect("a path"),
        ],
        &document,
    );
    assert!(ok, "the machine generates:\n{out}");
    assert!(
        out.contains("\"needs_script_engine\":false"),
        "a sce-static machine's params are read from its fields:\n{out}"
    );
    let generated: Vec<_> = std::fs::read_dir(out_dir.path())
        .expect("the output directory")
        .map(|entry| entry.expect("an entry").path())
        .filter(|path| path.extension().is_some_and(|e| e == "py"))
        .collect();
    assert_eq!(generated.len(), 1, "one machine: {generated:?}");
    let source = std::fs::read_to_string(&generated[0]).expect("a generated machine");
    assert!(
        source.contains("self._put_param(_data, _data_repeats, \"k\", "),
        "the pair is built from the lowered value"
    );
    assert!(
        !source.contains("_data = self._eval_send_payload("),
        "no script engine reads a send param"
    );
}

#[test]
fn a_cpp_send_param_is_lowered_to_native_code_and_not_handed_to_an_engine() {
    // C++ refused a <send> carrying a <param> or a <content> by name. The value is
    // now computed into a `ScriptValue` from the machine's own fields and put in
    // the typed map the event's JSON is built from; the manifest says
    // `needs_script_engine:false` either way, so what is read is the machine.
    let document = machine(
        r#"<state id="s">
    <transition event="go" type="internal">
      <send event="note"><param name="k" expr="count + 1"/></send>
    </transition>
  </state>"#,
    );
    let out_dir = tempdir().expect("tempdir");
    let (ok, out) = run(
        &[
            "generate",
            "-l",
            "cpp",
            "-o",
            out_dir.path().to_str().expect("a path"),
        ],
        &document,
    );
    assert!(ok, "the machine generates:\n{out}");
    assert!(
        out.contains("\"needs_script_engine\":false"),
        "a sce-static machine's params are read from its fields:\n{out}"
    );
    let generated: Vec<_> = std::fs::read_dir(out_dir.path())
        .expect("the output directory")
        .map(|entry| entry.expect("an entry").path())
        // The C++ generator writes a machine's code to its header, the policy's
        // methods included, so that is the file a send's code is in.
        .filter(|path| path.to_string_lossy().ends_with("_sm.h"))
        .collect();
    assert_eq!(generated.len(), 1, "one machine: {generated:?}");
    let source = std::fs::read_to_string(&generated[0]).expect("a generated machine");
    assert!(
        source.contains("typedParams[\"k\"].push_back(std::move(paramValue))"),
        "the pair is built from the lowered value"
    );
    assert!(
        !source.contains("scriptEngine.evaluateExpression("),
        "no script engine reads a send param"
    );
}

#[test]
fn a_cpp_basic_http_send_carries_its_params_as_the_text_a_form_does() {
    // C++ refused a BasicHTTP send carrying a `<param>` by name. The request of
    // such a send is a rendering of the text map every other delivery reads
    // (docs/adr/0005, decision 4): the value is computed into a `ScriptValue` from
    // the machine's own fields, given its text by the one header call that does
    // it, and the engine hands the map to its transport. So what is read is the
    // machine: the text map is filled from the lowered value, the request goes
    // through `performHttpSend`, and no script engine is asked for the pair. The
    // target names no endpoint of the suite (the fixture port is spelled once, in
    // `basic_http_test_endpoint.h`).
    let document = machine(
        r#"<state id="s">
    <transition event="go" type="internal">
      <send type="http://www.w3.org/TR/scxml/#BasicHTTPEventProcessor" target="http://example.invalid/hook" event="note"><param name="k" expr="count + 1"/></send>
    </transition>
  </state>"#,
    );
    let out_dir = tempdir().expect("tempdir");
    let (ok, out) = run(
        &[
            "generate",
            "-l",
            "cpp",
            "-o",
            out_dir.path().to_str().expect("a path"),
        ],
        &document,
    );
    assert!(ok, "the machine generates:\n{out}");
    assert!(
        out.contains("\"needs_script_engine\":false"),
        "a sce-static machine's params are read from its fields:\n{out}"
    );
    let generated: Vec<_> = std::fs::read_dir(out_dir.path())
        .expect("the output directory")
        .map(|entry| entry.expect("an entry").path())
        .filter(|path| path.to_string_lossy().ends_with("_sm.h"))
        .collect();
    assert_eq!(generated.len(), 1, "one machine: {generated:?}");
    let source = std::fs::read_to_string(&generated[0]).expect("a generated machine");
    assert!(
        source.contains("::SCE::ValueText::of(paramValue)"),
        "the pair's text is the lowered value's"
    );
    assert!(
        source.contains("engine.performHttpSend("),
        "the request goes through the engine's transport"
    );
    assert!(
        !source.contains("scriptEngine.evaluateExpression("),
        "no script engine reads a send param"
    );
}

/// A static document with a Mesh request in its state `s`, carrying `params`.
fn mesh_requesting(params: &str) -> String {
    machine(&format!(
        r##"<state id="s"><invoke type="sce:mesh-rpc" id="ask" src="#peer">
      <param name="_mesh_event" expr="'service.request'"/>{params}
    </invoke></state>"##
    ))
}

#[test]
fn a_cpp_mesh_request_reads_its_params_from_the_fields_and_asks_no_engine() {
    // C++ refused a Mesh request by name. It keeps its own route — the router the
    // build generates for the deployment — so the request is not turned into a
    // host-served invoke as it is elsewhere; the machine writes its params from its
    // own fields, hands the router their JSON, and no script engine is asked
    // (docs/adr/0005, decision 5). What is read is the machine.
    let document = mesh_requesting(r#"<param name="k" expr="count + 1"/>"#);
    let out_dir = tempdir().expect("tempdir");
    let (ok, out) = run(
        &[
            "generate",
            "-l",
            "cpp",
            "-o",
            out_dir.path().to_str().expect("a path"),
        ],
        &document,
    );
    assert!(ok, "the machine generates:\n{out}");
    assert!(
        out.contains("\"needs_script_engine\":false"),
        "a static machine's request params are read from its fields:\n{out}"
    );
    let generated: Vec<_> = std::fs::read_dir(out_dir.path())
        .expect("the output directory")
        .map(|entry| entry.expect("an entry").path())
        .filter(|path| path.to_string_lossy().ends_with("_sm.h"))
        .collect();
    assert_eq!(generated.len(), 1, "one machine: {generated:?}");
    let source = std::fs::read_to_string(&generated[0]).expect("a generated machine");
    assert!(
        source.contains("::SCE::ValueText::of(paramValue)"),
        "the pair's text is the lowered value's"
    );
    assert!(
        source.contains("performMeshInvoke("),
        "the request goes out by the router's callback"
    );
    assert!(
        !source.contains("scriptEngine_mesh_") && !source.contains("evaluateExpression("),
        "no script engine reads a request param"
    );
}

#[test]
fn every_generated_language_serves_a_static_mesh_request_by_the_route_it_has() {
    // One route per backend, as `every_backend_serves_a_mesh_request_by_exactly_one_route`
    // holds it: the five without a router of their own hand the request to the host
    // as a host-served invoke, and C++ sends it by the router it generates. None
    // refuses a static document that carries one.
    let document = mesh_requesting(r#"<param name="k" expr="count"/>"#);
    for lang in computed_target_languages() {
        let (ok, out) = run(&check_args(lang), &document);
        assert!(ok, "{lang} serves a static Mesh request:\n{out}");
    }
}

#[test]
fn the_interpreter_lowers_a_static_mesh_request_for_the_router_its_host_registers() {
    // The Interpreter runs the document's own `<invoke>` and serves a Mesh request
    // by the router its host registers (docs/adr/0084, D6), so the lowering keeps
    // the element and lowers its params as a `<send>`'s are (D7). The envelope is
    // literal and travels as written.
    let (ok, out) = run(
        &["lower"],
        &mesh_requesting(r#"<param name="k" expr="count + 1"/>"#),
    );
    assert!(ok, "the Interpreter lowers a static Mesh request:\n{out}");
    assert!(
        out.contains(r#"<param name="k" expr="$SceStatic.U32.add(count, 1)"/>"#),
        "the param is the value the machine computes, checked at its width:\n{out}"
    );
    assert!(
        out.contains(r##"<invoke type="sce:mesh-rpc" id="ask" src="#peer">"##),
        "the element is the author's:\n{out}"
    );
    assert!(
        out.contains(r#"<param name="_mesh_event" expr="'service.request'"/>"#),
        "the envelope travels as written:\n{out}"
    );
}

#[test]
fn the_interpreter_lowers_a_host_run_invoke_request_where_it_is_written() {
    // The Interpreter serves an invocation a host runs through the invoker its host
    // registered (docs/adr/0084, D4), and evaluates the element itself: each
    // `<param>`, the `srcexpr` and the `<content expr>` are lowered in the
    // attribute each is written in, and a `namelist` name that lowers to itself
    // is carried as written, as a `<send>`'s is (D7).
    let document = invoking_the_host(
        r#"<invoke type="x-sce-host" id="h" srcexpr="'job://' + (count + 2)" namelist="ready"><param name="k" expr="count + 1"/></invoke><invoke type="x-sce-host" id="g"><content expr="'body ' + (count + 3)"/></invoke>"#,
    );
    let (ok, out) = run(&["check"], &document);
    assert!(ok, "the document stands:\n{out}");
    let (ok, out) = run(&["lower"], &document);
    assert!(ok, "the Interpreter lowers a host-run invoke:\n{out}");
    assert!(
        out.contains(r#"<param name="k" expr="$SceStatic.U32.add(count, 1)"/>"#),
        "the param is the value the machine computes:\n{out}"
    );
    assert!(
        out.contains("$SceStatic.U32.add(count, 2)"),
        "the source is the string the machine computes:\n{out}"
    );
    assert!(
        out.contains("$SceStatic.U32.add(count, 3)"),
        "the body is the string the machine computes:\n{out}"
    );
    assert!(
        out.contains(r#"namelist="ready""#),
        "a namelist name that lowers to itself is carried as written:\n{out}"
    );
    assert!(
        out.contains(r#"type="x-sce-host""#),
        "the element is the author's:\n{out}"
    );
}

#[test]
fn a_mesh_request_param_is_held_to_the_data_model() {
    // A param is a typed expression of the machine's fields, so one that names
    // nothing the machine declares is refused where it is written.
    let (ok, out) = run(
        &["check"],
        &mesh_requesting(r#"<param name="k" expr="nothing_declares_this"/>"#),
    );
    assert!(!ok, "a name nothing declares is no value:\n{out}");
    assert!(
        out.contains("nothing_declares_this"),
        "the refusal names what was written:\n{out}"
    );
}

/// A static document whose state `s` carries a Mesh request naming its peer by
/// `srcexpr`, over `count: uint32` and `peer: string`.
fn mesh_asking(srcexpr: &str) -> String {
    format!(
        r##"<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" initial="s" datamodel="sce-static">
  <datamodel>
    <data id="count" sce:type="uint32" expr="0"/>
    <data id="peer" sce:type="string" sce:capacity="16" expr="'#peer'"/>
  </datamodel>
  <state id="s"><invoke type="sce:mesh-rpc" id="ask" srcexpr="{srcexpr}">
    <param name="_mesh_event" expr="'service.request'"/>
  </invoke></state>
  <final id="done"/>
</scxml>
"##
    )
}

#[test]
fn a_cpp_mesh_request_reads_its_peer_from_the_fields_and_asks_no_engine() {
    // The peer is a string over the machine's own fields, read when the invocation
    // starts and looked up among the bindings the deployment declares
    // (docs/adr/0005, decision 7). Where the document keeps a script engine the
    // attribute is evaluated by it; here nothing is, so what is read is the machine.
    let out_dir = tempdir().expect("tempdir");
    let (ok, out) = run(
        &[
            "generate",
            "-l",
            "cpp",
            "-o",
            out_dir.path().to_str().expect("a path"),
        ],
        &mesh_asking("peer"),
    );
    assert!(ok, "the machine generates:\n{out}");
    assert!(
        out.contains("\"needs_script_engine\":false"),
        "a static machine's request peer is read from its fields:\n{out}"
    );
    let generated: Vec<_> = std::fs::read_dir(out_dir.path())
        .expect("the output directory")
        .map(|entry| entry.expect("an entry").path())
        .filter(|path| path.to_string_lossy().ends_with("_sm.h"))
        .collect();
    assert_eq!(generated.len(), 1, "one machine: {generated:?}");
    let source = std::fs::read_to_string(&generated[0]).expect("a generated machine");
    assert!(
        source.contains("_srcexpr_read_ask"),
        "the peer is the string the machine computes"
    );
    assert!(
        source.contains("performMeshInvoke(this->_mesh_resolved_src_"),
        "the request goes to the peer the string names, by the router's callback"
    );
    assert!(
        !source.contains("_srcexpr_engine_") && !source.contains("evaluateExpression("),
        "no script engine reads the peer"
    );
}

#[test]
fn every_generated_language_serves_a_static_mesh_request_that_names_its_peer() {
    // The five without a router of their own hand the request to the host as a
    // host-served invoke, whose `srcexpr` every one of them lowers, and C++ sends it by
    // the router it generates. None refuses a static document that carries one.
    for lang in computed_target_languages() {
        let (ok, out) = run(&check_args(lang), &mesh_asking("peer"));
        assert!(
            ok,
            "{lang} serves a static Mesh request naming its peer:\n{out}"
        );
    }
}

#[test]
fn the_interpreter_lowers_the_peer_a_static_mesh_request_computes_in_its_attribute() {
    // The Interpreter evaluates the `srcexpr` itself, so the string it computes is
    // written where the attribute stands: an operation the model checks is the
    // library's call there, not the script engine's unchecked `+`.
    let (ok, out) = run(&["lower"], &mesh_asking("'#peer' + (count + 1)"));
    assert!(ok, "the Interpreter lowers a computed peer:\n{out}");
    assert!(
        out.contains("$SceStatic.U32.add(count, 1)"),
        "the peer is the string the lowered expression computes:\n{out}"
    );
    assert!(
        !out.contains("(count + 1)"),
        "nothing of the attribute is left as the author wrote it:\n{out}"
    );
    // A peer named by a variable lowers to itself and is left as written.
    let (ok, out) = run(&["lower"], &mesh_asking("peer"));
    assert!(
        ok,
        "the Interpreter lowers a peer named by a variable:\n{out}"
    );
    assert!(out.contains(r#"srcexpr="peer""#), "{out}");
}

#[test]
fn a_mesh_request_srcexpr_is_held_to_a_string_of_the_data_model() {
    // The peer is a name, so the expression is a string: an integer is no name, and a
    // variable nothing declares is no value.
    let (ok, out) = run(&["check"], &mesh_asking("count"));
    assert!(!ok, "an integer is not a peer's name:\n{out}");
    assert!(
        out.contains("count"),
        "the refusal names what was written:\n{out}"
    );
    let (ok, out) = run(&["check"], &mesh_asking("nothing_declares_this"));
    assert!(!ok, "a name nothing declares is no value:\n{out}");
    assert!(
        out.contains("nothing_declares_this"),
        "the refusal names what was written:\n{out}"
    );
}

#[test]
fn a_python_host_action_argument_that_can_fail_is_received_where_the_call_stands() {
    // Python refused a `<sce:action>` by name. A failing argument is an
    // exception, so the call stands in a `try`: the exception leaves it before the
    // host is called, `error.execution` is raised in its place, and `_ActionAbort`
    // ends the block (docs/adr/0167, D4), as on the other backends. A call that reads the event's payload
    // is more than one line, and sits in a block that checks the delivery
    // carried one — the shape no scenario runs, so what is read here is the
    // machine, and Python itself reads it as source.
    let (ok, out_dir) = {
        let out_dir = tempdir().expect("tempdir");
        let (ok, out) = run_record(
            &[
                "generate",
                "-l",
                "python",
                "-o",
                out_dir.path().to_str().expect("a path"),
            ],
            &record(
                EVERY_FIELD,
                r#"<state id="s">
    <transition event="day.picked" type="internal">
      <sce:action name="show" effect="notice"><sce:arg name="d" expr="_event.data.dayOfMonth + 1"/></sce:action>
    </transition>
  </state>"#,
            ),
        );
        assert!(ok, "the machine generates:\n{out}");
        (ok, out_dir)
    };
    assert!(ok);
    let generated: Vec<_> = std::fs::read_dir(out_dir.path())
        .expect("the output directory")
        .map(|entry| entry.expect("an entry").path())
        .filter(|path| path.extension().is_some_and(|e| e == "py"))
        .collect();
    assert_eq!(generated.len(), 1, "one machine: {generated:?}");
    let source = std::fs::read_to_string(&generated[0]).expect("a generated machine");
    let lines: Vec<&str> = source.lines().map(str::trim).collect();
    let call = lines
        .iter()
        .position(|line| line.starts_with("self._actions.show("))
        .expect("the host action is called");
    assert_eq!(lines[call - 1], "try:", "the call stands in a try");
    assert!(
        lines[call + 1].starts_with("except sce_algorithm.AlgorithmFailure:"),
        "a failed argument is received where the call stands: {}",
        lines[call + 1]
    );
    assert!(
        lines[call + 2..]
            .iter()
            .take(2)
            .any(|line| *line == "raise _ActionAbort"),
        "a failed argument ends the block (docs/adr/0167, D4): {:?}",
        &lines[call + 1..(call + 4).min(lines.len())]
    );
    assert!(
        lines[..call].iter().rev().take(3).any(|line| {
            line.starts_with("if (_p := self._pending_day_picked_payload) is not None:")
        }),
        "the call reads the payload only for a delivery that carried one"
    );
    let parsed = Command::new("python3")
        .arg("-c")
        .arg("import ast, sys; ast.parse(open(sys.argv[1]).read())")
        .arg(&generated[0])
        .output()
        .expect("run python3");
    assert!(
        parsed.status.success(),
        "the generated machine is not Python:\n{}",
        String::from_utf8_lossy(&parsed.stderr)
    );
}

#[test]
fn a_send_content_is_the_text_it_spells_and_no_engine_reads_it() {
    // Measured 2026-10-03: Go, Python and C++ refused a literal `<content>` by
    // name, and Kotlin accepted it and generated
    // `evaluateSendContent(ScriptSource.lua(…))` — a call to the script engine in
    // a machine whose manifest says it needs none, so the data depended on an
    // engine nothing had given the machine. Rust already wrote the text out.
    //
    // Under a data model with no engine the text is the value (the rung Go and
    // Rust take when `needs_script_engine` is false): the string it spells,
    // whitespace-normalised and JSON-quoted. What is read is the generated
    // machine, since the manifest says `needs_script_engine:false` either way.
    let document = machine(
        r#"<state id="s">
    <transition event="go" type="internal">
      <send event="note"><content>two   words</content></send>
    </transition>
    <transition event="note" type="internal"/>
  </state>"#,
    );
    // The wire text, as each language spells the string literal carrying it.
    let wire = r#""\"two words\"""#;
    for (language, extension, native, engine) in [
        ("kotlin", "kt", wire, "evaluateSendContent("),
        ("rust", "rs", wire, "evaluate_expression"),
        ("go", "go", wire, "EvaluateExpression"),
        (
            "python",
            "py",
            "_data = \"two words\"",
            "_data = self._eval_send_payload(",
        ),
        // C++ hands the normalised text to the helper `<donedata>` takes with no
        // data model, which quotes it as the others do here.
        (
            "cpp",
            "h",
            "emitContentLiteral(\"two words\"",
            "DoneDataHelper::evaluateContent(",
        ),
        // C copies the wire text into the event's data, with no call into the
        // Lua engine the machine was not given.
        ("c", "c", wire, "luaL_dostring("),
    ] {
        let out_dir = tempdir().expect("tempdir");
        let (ok, out) = run(
            &[
                "generate",
                "-l",
                language,
                "-o",
                out_dir.path().to_str().expect("a path"),
            ],
            &document,
        );
        assert!(ok, "{language}: the machine generates:\n{out}");
        assert!(
            out.contains("\"needs_script_engine\":false"),
            "{language}: a sce-static machine's content needs no engine:\n{out}"
        );
        let generated: Vec<_> = std::fs::read_dir(out_dir.path())
            .expect("the output directory")
            .map(|entry| entry.expect("an entry").path())
            .filter(|path| path.extension().is_some_and(|e| e == extension))
            // A C11 or C++ machine's saved state is a unit of its own beside
            // it (docs/adr/0110, D2; docs/adr/0236, D3), not a second machine.
            .filter(|path| {
                !path
                    .file_stem()
                    .is_some_and(|s| s.to_string_lossy().ends_with("_saved"))
            })
            .collect();
        assert_eq!(generated.len(), 1, "{language}: one machine: {generated:?}");
        let source = std::fs::read_to_string(&generated[0]).expect("a generated machine");
        assert!(
            source.contains(native),
            "{language}: the event's data is the text the content spells"
        );
        assert!(
            !source.contains(engine),
            "{language}: no script engine reads a send content"
        );
    }
}

#[test]
fn a_donedata_content_is_the_text_it_spells_and_no_engine_reads_it() {
    // Measured 2026-10-04: Rust, Go, Kotlin, Python and C++ accepted an inline
    // `<content>` in a final's `<donedata>` and generated a call to the script
    // engine for it, which made `needs_script_engine` true for a machine that was
    // to have none, and C refused it by name. A `<send>`'s literal content had
    // been finished at build time since 2026-10-03.
    //
    // Under a data model with no engine the text is the value: the string it
    // spells, whitespace-normalised and JSON-quoted, or the XML as written. What
    // is read is the generated machine, as for a `<send>`'s content, and the
    // scenario `static_donedata_content` runs it on every backend.
    let document = machine(
        r#"<state id="s">
    <transition event="go" target="fin"/>
  </state>
  <final id="fin"><donedata><content>two   words</content></donedata></final>"#,
    );
    for (language, extension, native, engine) in [
        (
            "kotlin",
            "kt",
            r##"val contentData = "\"two words\"""##,
            "engineDD.evaluateExpr(",
        ),
        (
            "rust",
            "rs",
            r##"String::from("\"two words\"")"##,
            "evaluate_expression",
        ),
        (
            "go",
            "go",
            r##"doneEventData = "\"two words\"""##,
            "EvaluateExpression",
        ),
        (
            "python",
            "py",
            r##"_done_data = "\"two words\"""##,
            "_done_data = engine._script_engine.evaluate_expression(",
        ),
        (
            "cpp",
            "h",
            r##"contentData = "\"two words\"";"##,
            "DoneDataHelper::evaluateContent(",
        ),
        (
            "c",
            "c",
            r##"static const char sce_lit_[] = "\"two words\"";"##,
            "luaL_dostring(",
        ),
    ] {
        let out_dir = tempdir().expect("tempdir");
        let (ok, out) = run(
            &[
                "generate",
                "-l",
                language,
                "-o",
                out_dir.path().to_str().expect("a path"),
            ],
            &document,
        );
        assert!(ok, "{language}: the machine generates:\n{out}");
        assert!(
            out.contains("\"needs_script_engine\":false"),
            "{language}: a sce-static machine's donedata content needs no engine:\n{out}"
        );
        let generated: Vec<_> = std::fs::read_dir(out_dir.path())
            .expect("the output directory")
            .map(|entry| entry.expect("an entry").path())
            .filter(|path| path.extension().is_some_and(|e| e == extension))
            // A C11 or C++ machine's saved state is a unit of its own beside
            // it (docs/adr/0110, D2; docs/adr/0236, D3), not a second machine.
            .filter(|path| {
                !path
                    .file_stem()
                    .is_some_and(|s| s.to_string_lossy().ends_with("_saved"))
            })
            .collect();
        assert_eq!(generated.len(), 1, "{language}: one machine: {generated:?}");
        let source = std::fs::read_to_string(&generated[0]).expect("a generated machine");
        assert!(
            source.contains(native),
            "{language}: the done event's data is the text the content spells"
        );
        assert!(
            !source.contains(engine),
            "{language}: no script engine reads a donedata content"
        );
    }
}

#[test]
fn a_host_run_invoke_content_expr_is_a_string_the_machine_computes() {
    // The `content` the host is handed — the body the service runs — is a
    // string, written out or joined from the machine's fields, read when the
    // invocation starts, as its `srcexpr` is.
    for expr in ["'select 1'", "'report ' + count"] {
        let (ok, out) = run(
            &["check"],
            &invoking_the_host(&format!(
                r#"<invoke type="x-sce-host" id="h"><content expr="{expr}"/></invoke>"#
            )),
        );
        assert!(ok, "`{expr}` is a string:\n{out}");
    }
}

#[test]
fn a_host_run_invoke_content_expr_that_is_no_string_is_refused_on_its_line() {
    // A body is text: a number is no body, and a name no variable declares
    // reads nothing.
    let (ok, out) = run(
        &["check"],
        &invoking_the_host(r#"<invoke type="x-sce-host" id="h"><content expr="count"/></invoke>"#),
    );
    assert!(!ok, "a number is no body:\n{out}");
    assert_refused_at(&out, "expression/type-mismatch", 9);
    let (ok, out) = run(
        &["check"],
        &invoking_the_host(
            r#"<invoke type="x-sce-host" id="h"><content expr="missing + 'x'"/></invoke>"#,
        ),
    );
    assert!(!ok, "a name no variable declares is refused:\n{out}");
    assert!(out.contains("missing"), "it names the name:\n{out}");
}

#[test]
fn a_host_run_invoke_content_expr_is_lowered_to_the_string_it_computes_and_needs_no_engine() {
    // Read from the machine's fields when the invocation starts, so no engine
    // evaluates it and the manifest says so, in every backend that runs one.
    let document = invoking_the_host_from_a_place(
        r#"<invoke type="x-sce-host" id="h"><content expr="place"/><param name="k" expr="count"/></invoke>"#,
    );
    // Each backend's assignment of the body from the variable, and the one it
    // makes when an engine evaluates the attribute, which this machine must not
    // carry: the helpers an engine's machines hold are in every generated
    // machine, so only that assignment tells the two apart.
    for (language, read, engine_call) in [
        (
            "rust",
            "host_invoke_content = self.v_place",
            "host_invoke_content = ::sce_rust_runtime",
        ),
        (
            "kotlin",
            "val hostInvokeContent: String = vPlace",
            "val hostInvokeContent = try",
        ),
        (
            "go",
            "hostInvokeContent = p.vPlace",
            "hostInvokeContent = sce.ToWireString",
        ),
        (
            "python",
            "_host_content = self.v_place",
            "_host_content = engine._script_engine",
        ),
        (
            "c",
            "_host_inv_content_native = sm->policy.v_place",
            "const char *_host_inv_content = \"\";",
        ),
        (
            "cpp",
            "std::string computedContent = std::string(v_place",
            "hostInvoke.content = ::SCE::ScriptResultUtils",
        ),
    ] {
        let (out, code) = generated_code(language, &document);
        assert!(
            out.contains("\"needs_script_engine\":false"),
            "{language}: a body computed from the fields needs no engine:\n{out}"
        );
        let text: String = code.values().cloned().collect();
        assert!(
            text.contains(read),
            "{language}: the body the host is handed is read from the variable (`{read}`)"
        );
        assert!(
            !text.contains(engine_call),
            "{language}: no engine evaluates the body (`{engine_call}`)"
        );
    }
}

#[test]
fn a_host_run_invoke_content_expr_that_joins_text_is_written_for_c_into_a_buffer_the_model_sizes() {
    // The join of a literal and a `uint32` is a buffer of 7 + 10 + 1 bytes.
    let out_dir = tempdir().expect("tempdir");
    let (ok, out) = run(
        &[
            "generate",
            "-l",
            "c",
            "-o",
            out_dir.path().to_str().expect("a path"),
            "--host-invoker",
            "x-sce-host",
        ],
        &invoking_the_host(
            r#"<invoke type="x-sce-host" id="h"><content expr="'report ' + count"/></invoke>"#,
        ),
    );
    assert!(ok, "operands the model sizes have a C11 lowering:\n{out}");
    let source = generated_c(out_dir.path());
    assert!(
        joins_into_the_machine(&source, 18, r#"sce_forge_wire_string("report ")"#),
        "the join is a part of 7 + 10 + 1 bytes of the machine's buffer:\n{source}"
    );
}

/// [`invoking_the_host`] over a machine that also holds the string `place`,
/// which a `srcexpr` can read.
fn invoking_the_host_from_a_place(invoke: &str) -> String {
    invoking_the_host(invoke).replace(
        r#"<data id="ready" sce:type="bool" expr="false"/>"#,
        r#"<data id="ready" sce:type="bool" expr="false"/>
    <data id="place" sce:type="string" sce:capacity="16" expr="'job://report'"/>"#,
    )
}

/// A `sce-static` machine whose first state holds `invoke` on line 9.
fn invoking_the_host(invoke: &str) -> String {
    machine(&format!(
        "<state id=\"s\">\n    {invoke}\n    <transition event=\"done.invoke.h\" target=\"done\"/>\n  </state>"
    ))
}

/// What `language` generates from `document` for a host that runs
/// `x-sce-host` invokes, by file name, and the run's own output. Left out is
/// what says where the document was read from and what is not code — its hash
/// and path, comments, includes and the source map — so two documents that mean
/// one machine compare equal and two that do not, do not. The hash is a header's
/// `source-hash` in code and a member `source_hash` in a file of JSON (the name
/// table of a Rust machine, docs/adr/0244).
fn generated_code(
    language: &str,
    document: &str,
) -> (String, std::collections::BTreeMap<String, String>) {
    let out_dir = tempdir().expect("tempdir");
    let (ok, out) = run(
        &[
            "generate",
            "-l",
            language,
            "-o",
            out_dir.path().to_str().expect("a path"),
            "--host-invoker",
            "x-sce-host",
        ],
        document,
    );
    assert!(ok, "{language}: the machine generates:\n{out}");
    let mut files = std::collections::BTreeMap::new();
    for entry in std::fs::read_dir(out_dir.path()).expect("the output directory") {
        let path = entry.expect("an entry").path();
        let name = path
            .file_name()
            .expect("a file name")
            .to_string_lossy()
            .into_owned();
        if name == "sce_sourcemap.json" {
            continue;
        }
        let text = std::fs::read_to_string(&path).expect("a generated file");
        let code: Vec<&str> = text
            .lines()
            .filter(|line| {
                let line = line.trim_start();
                !(line.contains("source-hash")
                    || line.contains("source_hash")
                    || line.starts_with("//")
                    || line.starts_with("# ")
                    || line.starts_with("#include"))
            })
            .collect();
        files.insert(name, code.join("\n"));
    }
    (out, files)
}

#[test]
fn a_host_run_invoke_namelist_names_variables_the_machine_holds() {
    let (ok, out) = run(
        &["check"],
        &invoking_the_host(r#"<invoke type="x-sce-host" id="h" namelist="count ready"/>"#),
    );
    assert!(ok, "a namelist of variables is typed values:\n{out}");
}

#[test]
fn a_host_run_invoke_namelist_is_the_params_it_abbreviates_and_needs_no_engine() {
    // The host is handed the pairs of a `namelist` beside the `<param>`s, so
    // `namelist="count ready"` is `<param name="count" expr="count"/>` and
    // `<param name="ready" expr="ready"/>` after them: every backend generates
    // the same code for the two spellings, and none of it asks an engine.
    let short = invoking_the_host(
        r#"<invoke type="x-sce-host" id="h" namelist="count ready"><param name="k" expr="count * 2"/></invoke>"#,
    );
    let written = invoking_the_host(
        r#"<invoke type="x-sce-host" id="h"><param name="k" expr="count * 2"/><param name="count" expr="count"/><param name="ready" expr="ready"/></invoke>"#,
    );
    for language in emitting(ForgeKind::Statechart).map(|language| language.canonical_name()) {
        let (out, from_short) = generated_code(language, &short);
        let (_, from_written) = generated_code(language, &written);
        assert!(
            out.contains("\"needs_script_engine\":false"),
            "{language}: a namelist of variables needs no script engine:\n{out}"
        );
        assert!(
            from_short.values().any(|text| text.contains("ready")),
            "{language}: the request carries the names: {from_short:?}"
        );
        assert_eq!(
            from_short, from_written,
            "{language}: a namelist and the params it abbreviates generate alike"
        );
    }
}

#[test]
fn a_host_run_invoke_namelist_name_is_held_to_the_rule_a_param_is() {
    // A name nothing declares reads no variable.
    let (ok, out) = run(
        &["check"],
        &invoking_the_host(r#"<invoke type="x-sce-host" id="h" namelist="count missing"/>"#),
    );
    assert!(!ok, "a name that is no variable is refused:\n{out}");
    assert!(out.contains("missing"), "it names the name:\n{out}");

    // A 64-bit variable crosses as the text of its digits.
    let document = invoking_the_host(r#"<invoke type="x-sce-host" id="h" namelist="big"/>"#)
        .replace(
            r#"<data id="ready" sce:type="bool" expr="false"/>"#,
            r#"<data id="big" sce:type="int64" expr="0"/>"#,
        );
    let (ok, out) = run(&["check"], &document);
    assert!(ok, "a 64-bit variable crosses as its digits:\n{out}");
}

#[test]
fn a_host_run_invoke_namelist_name_that_repeats_a_param_is_refused_for_c() {
    // C11 collects the `<param>`s of one name into one array, as every engine
    // does, but where a `namelist` name stands among the `<param>`s that share it
    // is not a document order the engines were held to, so a `namelist` name that
    // a `<param>` of the same invoke already names is refused by name there. The
    // other backends carry it as they carry any name written twice.
    let document = invoking_the_host(
        r#"<invoke type="x-sce-host" id="h" namelist="count"><param name="count" expr="1"/></invoke>"#,
    );
    let out_dir = tempdir().expect("tempdir");
    let (ok, out) = run(
        &[
            "generate",
            "-l",
            "c",
            "-o",
            out_dir.path().to_str().expect("a path"),
            "--host-invoker",
            "x-sce-host",
        ],
        &document,
    );
    assert!(!ok, "a name carried twice has no C11 lowering:\n{out}");
    assert!(
        out.contains("whose namelist names `count`, which a <param> or the namelist already does"),
        "it says why:\n{out}"
    );
}

#[test]
fn a_host_run_invoke_srcexpr_is_a_string_the_machine_computes() {
    // The `src` the host is handed is a string, written out or joined from the
    // machine's fields, read when the invocation starts.
    for expr in ["'job://report'", "'job://' + count"] {
        let (ok, out) = run(
            &["check"],
            &invoking_the_host(&format!(
                r#"<invoke type="x-sce-host" id="h" srcexpr="{expr}"/>"#
            )),
        );
        assert!(ok, "`{expr}` is a string:\n{out}");
    }
}

#[test]
fn a_host_run_invoke_srcexpr_that_is_no_string_or_is_doubled_is_refused_on_its_line() {
    for (what, invoke, code) in [
        (
            "a number, which is no source",
            r#"<invoke type="x-sce-host" id="h" srcexpr="count"/>"#,
            "expression/type-mismatch",
        ),
        (
            "a src beside it",
            r#"<invoke type="x-sce-host" id="h" src="a" srcexpr="'b'"/>"#,
            "scxml/static-datamodel-rule",
        ),
    ] {
        let (ok, out) = run(&["check"], &invoking_the_host(invoke));
        assert!(!ok, "{what}: no source is named by it:\n{out}");
        assert_refused_at(&out, code, 9);
    }
    let (ok, out) = run(
        &["check"],
        &invoking_the_host(r#"<invoke type="x-sce-host" id="h" srcexpr="missing + 'x'"/>"#),
    );
    assert!(!ok, "a name no variable declares is refused:\n{out}");
    assert!(out.contains("missing"), "it names the name:\n{out}");
}

#[test]
fn a_host_run_invoke_srcexpr_is_lowered_to_the_string_it_computes_and_needs_no_engine() {
    // Read from the machine's fields when the invocation starts, so no engine
    // evaluates it and the manifest says so, in every backend that runs one.
    let document = invoking_the_host_from_a_place(
        r#"<invoke type="x-sce-host" id="h" srcexpr="place"><param name="k" expr="count"/></invoke>"#,
    );
    // Each backend's assignment of the source from the variable, and the
    // assignment it makes of the source when an engine evaluates the attribute,
    // which this machine must not carry: the helpers an engine's machines hold
    // are in every generated machine, so only that assignment tells the two apart.
    for (language, read, engine_call) in [
        (
            "rust",
            "host_invoke_src = self.v_place",
            "host_invoke_src = ::sce_rust_runtime",
        ),
        (
            "kotlin",
            "val hostInvokeSrc: String = vPlace",
            "val hostInvokeSrc = try",
        ),
        (
            "go",
            "hostInvokeSrc = p.vPlace",
            "hostInvokeSrc = sce.ToWireString",
        ),
        (
            "python",
            "_host_src = self.v_place",
            "_host_src = engine._script_engine",
        ),
        (
            "c",
            "_host_inv_src_native = sm->policy.v_place",
            "char _host_inv_src[",
        ),
        (
            "cpp",
            "std::string computedSrc = std::string(v_place",
            "hostInvoke.src = ::SCE::ScriptResultUtils",
        ),
    ] {
        let (out, code) = generated_code(language, &document);
        assert!(
            out.contains("\"needs_script_engine\":false"),
            "{language}: a source computed from the fields needs no engine:\n{out}"
        );
        let text: String = code.values().cloned().collect();
        assert!(
            text.contains(read),
            "{language}: the source the host is handed is read from the variable (`{read}`)"
        );
        assert!(
            !text.contains(engine_call),
            "{language}: no engine evaluates the source (`{engine_call}`)"
        );
    }
}

#[test]
fn a_host_run_invoke_srcexpr_that_joins_text_is_written_for_c_into_a_buffer_the_model_sizes() {
    // The join of a literal and a `uint32` is a buffer of 6 + 10 + 1 bytes.
    let out_dir = tempdir().expect("tempdir");
    let (ok, out) = run(
        &[
            "generate",
            "-l",
            "c",
            "-o",
            out_dir.path().to_str().expect("a path"),
            "--host-invoker",
            "x-sce-host",
        ],
        &invoking_the_host(r#"<invoke type="x-sce-host" id="h" srcexpr="'job://' + count"/>"#),
    );
    assert!(ok, "operands the model sizes have a C11 lowering:\n{out}");
    let source = generated_c(out_dir.path());
    assert!(
        joins_into_the_machine(&source, 17, r#"sce_forge_wire_string("job://")"#),
        "the join is a part of 6 + 10 + 1 bytes of the machine's buffer:\n{source}"
    );
}

#[test]
fn a_static_machine_that_sends_and_invokes_the_host_needs_no_script_engine() {
    // The manifest says which backends need an engine to run the machine. The
    // `<param>`s are lowered to native code, so this one needs none; the same
    // document under `ecmascript` evaluates them in an engine and still does.
    let document = machine(
        r#"<state id="s">
    <onentry><send type="x-sce-host" event="notify"><param name="k" expr="count"/></send></onentry>
    <invoke type="x-sce-host" id="h"><param name="k" expr="count"/></invoke>
    <transition event="done.invoke.h" target="done"/>
  </state>"#,
    );
    let generate = |language: &str, document: &str| {
        let out_dir = tempdir().expect("tempdir");
        run(
            &[
                "generate",
                "-l",
                language,
                "-o",
                out_dir.path().to_str().expect("a path"),
                "--host-processor",
                "x-sce-host",
                "--host-invoker",
                "x-sce-host",
            ],
            document,
        )
    };
    for language in ["rust", "kotlin"] {
        let (ok, out) = generate(language, &document);
        assert!(ok, "{language}: the machine generates:\n{out}");
        assert!(
            out.contains("\"needs_script_engine\":false"),
            "{language}: a sce-static machine's params are read from its fields:\n{out}"
        );
    }
    let ecmascript = document
        .replace(r#"datamodel="sce-static""#, r#"datamodel="ecmascript""#)
        .replace(r#" sce:type="uint32""#, "")
        .replace(r#" sce:type="bool""#, "");
    let (ok, out) = generate("kotlin", &ecmascript);
    assert!(ok, "the same document under ecmascript generates:\n{out}");
    assert!(
        out.contains("\"needs_script_engine\":true"),
        "under ecmascript a param is evaluated by an engine:\n{out}"
    );
}

// ── A variable is published by sce:direction="out" ──────────────────────

#[test]
fn an_input_given_a_value_of_the_documents_is_refused() {
    // `out` publishes a variable and `internal` keeps it the machine's own;
    // `in` declares an input, whose value is its host's and no other
    // (docs/adr/0172, D1), so an `expr` on it is refused.
    let (ok, out) = run(
        &["check"],
        &doc(
            "sce-static",
            r#"<data id="count" sce:type="uint32" expr="0" sce:direction="in"/>"#,
        ),
    );
    assert!(!ok, "an input takes no value of the document's:\n{out}");
    assert_refused_at(&out, "validation/input-initialized", 5);
}

#[test]
fn a_published_and_an_internal_variable_are_accepted() {
    let (ok, out) = run(
        &["check", "-l", "kotlin"],
        &doc(
            "sce-static",
            r#"<data id="count" sce:type="uint32" expr="0" sce:direction="out"/>
    <data id="step" sce:type="uint32" expr="1" sce:direction="internal"/>"#,
        ),
    );
    assert!(ok, "out and internal both mean something here:\n{out}");
}

// ── A list variable starts empty, is appended to and cleared ────────────

/// A list variable, `days: list<uint8>` of capacity 4, on line 5.
const DAYS: &str = r#"<data id="days" sce:type="list&lt;uint8&gt;" sce:capacity="4"/>"#;

/// A machine under `datamodel` whose first variable is `data` (line 5),
/// followed by `ready: bool` (line 6), and whose `states` open on line 8.
fn list_doc(datamodel: &str, data: &str, states: &str) -> String {
    format!(
        r##"<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" initial="s" datamodel="{datamodel}">
  <datamodel>
    {data}
    <data id="ready" sce:type="bool" expr="false"/>
  </datamodel>
  {states}
</scxml>
"##
    )
}

#[test]
fn a_list_is_appended_to_and_cleared() {
    let (ok, out) = run(
        &["check", "-l", "kotlin"],
        &list_doc(
            "sce-static",
            DAYS,
            r#"<state id="s"><onentry><sce:append target="days" expr="7"/><sce:clear target="days"/></onentry></state>"#,
        ),
    );
    assert!(
        ok,
        "a list filled and emptied by its two statements:\n{out}"
    );
}

#[test]
fn a_list_without_a_capacity_is_refused() {
    let (ok, out) = run(
        &["check"],
        &list_doc(
            "sce-static",
            r#"<data id="days" sce:type="list&lt;uint8&gt;"/>"#,
            r#"<state id="s"/>"#,
        ),
    );
    assert!(!ok, "a list declares its bound:\n{out}");
    assert_refused_at(&out, "scxml/static-datamodel-rule", 5);
}

#[test]
fn a_list_capacity_that_is_not_a_positive_count_is_refused_by_its_rule() {
    // `sce:capacity` is untyped in the schema — the event queue's bound on
    // `<scxml>` shares the name — so this rule is the list's only guard.
    for written in ["0", "many"] {
        let (ok, out) = run(
            &["check"],
            &list_doc(
                "sce-static",
                &format!(
                    r#"<data id="days" sce:type="list&lt;uint8&gt;" sce:capacity="{written}"/>"#
                ),
                r#"<state id="s"/>"#,
            ),
        );
        assert!(!ok, "sce:capacity=\"{written}\" is no count:\n{out}");
        assert_refused_at(&out, "scxml/static-datamodel-rule", 5);
    }
}

#[test]
fn a_list_with_an_initial_value_is_refused() {
    let (ok, out) = run(
        &["check"],
        &list_doc(
            "sce-static",
            r#"<data id="days" sce:type="list&lt;uint8&gt;" sce:capacity="4" expr="0"/>"#,
            r#"<state id="s"/>"#,
        ),
    );
    assert!(!ok, "a list starts empty:\n{out}");
    assert_refused_at(&out, "scxml/static-datamodel-rule", 5);
}

#[test]
fn a_capacity_on_a_variable_that_is_not_a_list_is_refused() {
    let (ok, out) = run(
        &["check"],
        &list_doc(
            "sce-static",
            r#"<data id="days" sce:type="uint8" sce:capacity="4" expr="0"/>"#,
            r#"<state id="s"/>"#,
        ),
    );
    assert!(!ok, "only a list or a string has a capacity:\n{out}");
    assert_refused_at(&out, "scxml/static-datamodel-rule", 5);
}

// ── A string is bounded as a list is ─────────────────────────────────────

#[test]
fn a_string_without_a_capacity_is_refused() {
    let (ok, out) = run(
        &["check"],
        &list_doc(
            "sce-static",
            r#"<data id="label" sce:type="string" expr="'ab'"/>"#,
            r#"<state id="s"/>"#,
        ),
    );
    assert!(!ok, "a string declares its bound:\n{out}");
    assert_refused_at(&out, "scxml/static-datamodel-rule", 5);
    assert!(
        out.contains("UTF-8 bytes"),
        "the refusal says what the bound counts:\n{out}"
    );
}

#[test]
fn a_string_capacity_that_is_not_a_positive_count_is_refused() {
    for written in ["0", "many", "-1"] {
        let (ok, out) = run(
            &["check"],
            &list_doc(
                "sce-static",
                &format!(
                    r#"<data id="label" sce:type="string" sce:capacity="{written}" expr="''"/>"#
                ),
                r#"<state id="s"/>"#,
            ),
        );
        assert!(!ok, "sce:capacity=\"{written}\" is no count:\n{out}");
        assert_refused_at(&out, "scxml/static-datamodel-rule", 5);
    }
}

#[test]
fn a_string_that_fits_its_capacity_in_bytes_is_accepted() {
    // `é` is two bytes and `€` three: the bound counts bytes, so two characters
    // of two bytes fit four, and a literal as long as the bound fits it.
    for (written, capacity) in [("abcd", 4), ("\u{e9}\u{e9}", 4), ("", 1)] {
        let (ok, out) = run(
            &["check"],
            &list_doc(
                "sce-static",
                &format!(
                    r#"<data id="label" sce:type="string" sce:capacity="{capacity}" expr="'{written}'"/>"#
                ),
                r#"<state id="s"/>"#,
            ),
        );
        assert!(ok, "'{written}' fits {capacity} bytes:\n{out}");
    }
}

#[test]
fn a_string_that_starts_past_its_capacity_is_refused_in_bytes() {
    // Two characters, five bytes: a count of characters would accept it.
    for (written, capacity) in [("abcde", 4), ("\u{e9}\u{20ac}", 4)] {
        let (ok, out) = run(
            &["check"],
            &list_doc(
                "sce-static",
                &format!(
                    r#"<data id="label" sce:type="string" sce:capacity="{capacity}" expr="'{written}'"/>"#
                ),
                r#"<state id="s"/>"#,
            ),
        );
        assert!(!ok, "'{written}' is past {capacity} bytes:\n{out}");
        assert_refused_at(&out, "scxml/static-datamodel-rule", 5);
        assert!(
            out.contains("past the sce:capacity"),
            "the refusal names the bound:\n{out}"
        );
    }
}

#[test]
fn a_string_starts_at_a_literal_and_not_at_another_variable() {
    // The machine is built with no error to raise, so a value that could fail
    // to fit is refused where it is written rather than copied at run time.
    let (ok, out) = run(
        &["check"],
        &list_doc(
            "sce-static",
            r#"<data id="first" sce:type="string" sce:capacity="8" expr="'ab'"/>
    <data id="second" sce:type="string" sce:capacity="4" expr="first"/>"#,
            r#"<state id="s"/>"#,
        ),
    );
    assert!(!ok, "a string starts at a literal:\n{out}");
    assert_refused_at(&out, "scxml/static-datamodel-rule", 6);
}

#[test]
fn a_list_of_an_element_with_a_length_is_refused() {
    let (ok, out) = run(
        &["check"],
        &list_doc(
            "sce-static",
            r#"<data id="days" sce:type="list&lt;string&gt;" sce:capacity="4"/>"#,
            r#"<state id="s"/>"#,
        ),
    );
    assert!(!ok, "a list element has a fixed width:\n{out}");
    assert_refused_at(&out, "validation/attribute-rule-violated", 5);
}

// ── A list of texts (docs/adr/0086, section 7.3) ─────────────────────────

/// The machine of `static_list_text.json`: a `list<string[4]>[3]` appended to
/// from a text variable and a literal, read by `len`, an index and a
/// `<foreach>`, and emptied.
fn list_of_texts() -> String {
    std::fs::read_to_string(
        repo_root().join("sce-build/tests/fixtures/static_datamodel/static_list_text.scxml"),
    )
    .expect("the fixture")
}

/// Every file `generate` wrote into `dir` whose extension is one of
/// `extensions`, joined in the order of their names.
fn generated_files(dir: &Path, extensions: &[&str]) -> String {
    let mut paths: Vec<PathBuf> = std::fs::read_dir(dir)
        .expect("the output directory")
        .map(|entry| entry.expect("an entry").path())
        .filter(|path| {
            path.extension()
                .and_then(|e| e.to_str())
                .is_some_and(|e| extensions.contains(&e))
        })
        .collect();
    paths.sort();
    paths
        .iter()
        .map(|path| std::fs::read_to_string(path).expect("a generated file"))
        .collect()
}

/// docs/adr/0086, section 7.3: a statechart's variable of `list<string[N]>[M]`
/// is judged by `check` (an append of a text, `len`, an index, a `<foreach>`
/// whose item is a text, a clear), held by the lanes whose row of the composed
/// lowering holds a list of texts, Rust and C11, and refused by every other
/// generated lane by name, at the variable and by its element.
#[test]
fn a_list_of_texts_is_judged_and_held_where_its_lane_holds_one() {
    let document = list_of_texts();
    let (ok, out) = run(&["check"], &document);
    assert!(ok, "check judges a list of texts:\n{out}");
    for language in Language::ALL {
        let lang = language.canonical_name();
        let (ok, out) = check_in(lang, &document, &[]);
        if matches!(language, Language::Rust | Language::C11) {
            assert!(ok, "{lang} holds a list of texts:\n{out}");
            continue;
        }
        assert!(!ok, "{lang} holds no list of texts yet:\n{out}");
        assert!(
            out.contains("\"code\":\"generate/unsupported-feature\"")
                && out.contains("names")
                && out.contains("string[4]"),
            "{lang} refuses the list of texts by name, at its element:\n{out}"
        );
    }
}

/// An element of a list of texts is a text: a number appended to one is refused
/// as a number assigned to a `string[4]` is.
#[test]
fn an_element_of_a_list_of_texts_is_a_text() {
    let document = list_of_texts().replacen(
        r#"<sce:append target="names" expr="'xy'"/>"#,
        r#"<sce:append target="names" expr="7"/>"#,
        1,
    );
    assert!(document.contains(r#"expr="7""#), "the append was edited");
    let (ok, out) = run(&["check"], &document);
    assert!(!ok, "a number is no element of a list of texts:\n{out}");
    assert!(
        out.contains("\"code\":\"expression/type-mismatch\""),
        "the append is refused as a mismatch:\n{out}"
    );
}

/// docs/adr/0086, section 7.3: what holds a list of texts on each lane that
/// holds one. Rust holds it in the portable list of its bounded text, and an
/// append builds the element by the text's checked constructor; C11 in the
/// machine's list layout over the buffer of the element's bound, an append
/// filling the buffer from the text held to that bound, and a restore reading
/// each element held to it; the Interpreter in an array, empty where it is
/// declared, an append held to the element's bound by the library.
#[test]
fn each_lane_holds_a_list_of_texts_in_its_own_type() {
    let document = list_of_texts();

    let dir = tempdir().expect("an output directory");
    let out = dir.path().to_str().expect("a utf-8 path").to_string();
    let (ok, printed) = run(&["generate", "-l", "rust", "-o", out.as_str()], &document);
    assert!(ok, "Rust generates the list of texts:\n{printed}");
    let rust = generated_files(dir.path(), &["rs"]);
    assert!(
        rust.contains(
            "::sce_rust_runtime::portable::BoundedList<::sce_rust_runtime::portable::SceString<4, SceStorage>, 3, SceStorage>"
        ),
        "Rust holds the list in the portable list of its bounded text:\n{rust}"
    );
    assert!(
        rust.contains("::sce_rust_runtime::portable::SceString::<4, SceStorage>::from_text("),
        "an appended text is built by the element's checked constructor:\n{rust}"
    );

    let dir = tempdir().expect("an output directory");
    let out = dir.path().to_str().expect("a utf-8 path").to_string();
    let (ok, printed) = run(&["generate", "-l", "c11", "-o", out.as_str()], &document);
    assert!(ok, "C11 generates the list of texts:\n{printed}");
    let c = generated_files(dir.path(), &["h", "c"]);
    for held in [
        "sce_static_string_4_list_3_t",
        "sce_static_string_4_t data[3];",
        // An appended text is held to its bound and written where the list
        // holds its next element, never made in a frame and copied
        // (docs/adr/0175, D11).
        "{ const char *const sce_text_ = sce_forge_bounded_string(&sce_failure_, ",
        "(sm->policy.v_names.data[sm->policy.v_names.len]).data[sce_at_] = sce_text_[sce_at_];",
        "sce_saved_read_string_bounded(item, element_what, (element).data, 4u, err)",
    ] {
        assert!(c.contains(held), "C11 holds `{held}`:\n{c}");
    }

    let (ok, lowered) = run(&["lower"], &document);
    assert!(ok, "the Interpreter lowers the list of texts:\n{lowered}");
    for held in [
        r#"<data id="names" expr="[]"/>"#,
        "$SceStatic.append(names, 3, $SceStatic.bounded(",
        "$SceStatic.bounded(&apos;xy&apos;, 4))",
    ] {
        assert!(
            lowered.contains(held),
            "the Interpreter holds `{held}`:\n{lowered}"
        );
    }
}

#[test]
fn an_append_to_a_variable_that_is_not_a_list_is_refused_at_its_target() {
    let (ok, out) = run(
        &["check"],
        &list_doc(
            "sce-static",
            DAYS,
            r#"<state id="s"><onentry><sce:append target="ready" expr="1"/></onentry></state>"#,
        ),
    );
    assert!(!ok, "`ready` is a bool:\n{out}");
    assert_refused_at(&out, "scxml/static-datamodel-rule", 8);
    assert!(
        out.contains("one of days"),
        "the refusal names the lists:\n{out}"
    );
}

#[test]
fn an_element_of_another_kind_is_refused() {
    let (ok, out) = run(
        &["check"],
        &list_doc(
            "sce-static",
            DAYS,
            r#"<state id="s"><onentry><sce:append target="days" expr="true"/></onentry></state>"#,
        ),
    );
    assert!(!ok, "a bool is not a uint8 element:\n{out}");
    assert_refused_at(&out, "expression/type-mismatch", 8);
}

#[test]
fn a_list_read_as_a_value_is_refused() {
    let (ok, out) = run(
        &["check"],
        &list_doc(
            "sce-static",
            DAYS,
            r#"<state id="s"><transition event="go" cond="days" target="s"/></state>"#,
        ),
    );
    assert!(
        !ok,
        "a list is read by the host, not by an expression:\n{out}"
    );
    assert_refused_at(&out, "expression/unsupported-construct", 8);
}

#[test]
fn a_list_is_measured_by_len() {
    let (ok, out) = run(
        &["check", "-l", "kotlin"],
        &list_doc(
            "sce-static",
            &format!("{DAYS}\n    <data id=\"n\" sce:type=\"uint32\" expr=\"0\"/>"),
            r#"<state id="s">
    <onentry><assign location="n" expr="len(days)"/></onentry>
    <transition event="go" cond="len(days) &gt; 2" target="s"/>
  </state>"#,
        ),
    );
    assert!(
        ok,
        "len(days) reads a list's length, in a value and in a guard:\n{out}"
    );
}

#[test]
fn a_list_passed_to_a_host_action_is_refused() {
    // A host method takes values, and a list is not one — refused with the
    // same wording as in any other expression, not as an undeclared name.
    let (ok, out) = run(
        &["check"],
        &list_doc(
            "sce-static",
            DAYS,
            r#"<state id="s"><onentry><sce:action name="show" effect="notice"><sce:arg name="d" expr="days"/></sce:action></onentry></state>"#,
        ),
    );
    assert!(!ok, "a list is no host-method argument:\n{out}");
    assert!(
        out.contains("expression/unsupported-construct") && out.contains("reading the list `days`"),
        "{out}"
    );
}

#[test]
fn an_assignment_to_a_whole_list_is_refused() {
    let (ok, out) = run(
        &["check"],
        &list_doc(
            "sce-static",
            DAYS,
            r#"<state id="s"><onentry><assign location="days" expr="0"/></onentry></state>"#,
        ),
    );
    assert!(
        !ok,
        "a list is filled by append and emptied by clear:\n{out}"
    );
    assert_refused_at(&out, "expression/unsupported-construct", 8);
}

#[test]
fn a_list_statement_under_another_data_model_is_refused() {
    // Before, the parser skipped an `sce:` element it did not know, so this
    // statement was dropped without a word.
    let (ok, out) = run(
        &["check"],
        &list_doc(
            "ecmascript",
            r#"<data id="n" expr="0"/>"#,
            r#"<state id="s"><onentry><sce:append target="n" expr="1"/></onentry></state>"#,
        ),
    );
    assert!(!ok, "a list exists only under sce-static:\n{out}");
    assert_refused_at(&out, "scxml/static-datamodel-rule", 8);
}

// ── An imported algorithm is called as `Alias(args)` ────────────────────

/// A scalar algorithm: `clamp(n, top)`.
const ALGORITHM_CLAMP: &str = r#"<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="algorithm" name="clamp" version="1.0">
  <sce:signature>
    <sce:param name="n" type="uint32"/>
    <sce:param name="top" type="uint32"/>
    <sce:return type="uint32"/>
  </sce:signature>
  <sce:body>
    <sce:var name="r" type="uint32" init="n"/>
    <sce:if cond="r &gt; top"><sce:assign target="r" expr="top"/></sce:if>
    <sce:return expr="r"/>
  </sce:body>
</scxml>
"#;

/// An algorithm returning a list — callable only by a host.
const ALGORITHM_LIST: &str = r#"<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="algorithm" name="upto" version="1.0">
  <sce:signature>
    <sce:param name="n" type="uint32"/>
    <sce:return type="list&lt;uint32&gt;" returns-max-size="4"/>
  </sce:signature>
  <sce:body>
    <sce:var name="out" type="list&lt;uint32&gt;" capacity="4"/>
    <sce:append target="out" expr="n"/>
    <sce:return expr="out"/>
  </sce:body>
</scxml>
"#;

/// A machine under `datamodel` importing `algorithm_clamp.scxml` as `Clamp`
/// on line 4 (and `algorithm_upto.scxml` as `Upto` on line 5), with
/// `count: uint32` and `states` from line 10.
fn calling_doc(datamodel: &str, states: &str) -> String {
    format!(
        r##"<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" initial="s" datamodel="{datamodel}">
  <sce:import kind="algorithm" src="algorithm_clamp.scxml" as="Clamp"/>
  <sce:import kind="algorithm" src="algorithm_upto.scxml" as="Upto"/>
  <datamodel>
    <data id="count" sce:type="uint32" expr="0"/>
  </datamodel>

  {states}
</scxml>
"##
    )
}

fn run_calling(args: &[&str], doc: &str) -> (bool, String) {
    run_beside(
        args,
        doc,
        &[
            ("algorithm_clamp.scxml", ALGORITHM_CLAMP),
            ("algorithm_upto.scxml", ALGORITHM_LIST),
        ],
    )
}

#[test]
fn an_imported_algorithm_is_called_in_a_guard_and_an_assignment() {
    let (ok, out) = run_calling(
        &["check", "-l", "kotlin"],
        &calling_doc(
            "sce-static",
            r#"<state id="s">
    <transition event="tick" cond="Clamp(count + 1, 5) &gt; count" type="internal">
      <assign location="count" expr="Clamp(count + 1, 5)"/>
    </transition>
    <transition event="list" type="internal"><sce:action name="show" effect="notice"><sce:arg name="n" expr="Clamp(count, 3)"/></sce:action></transition>
  </state>"#,
        )
        // Upto is imported to be refused below; here it is not in the file.
        .replace(
            r#"  <sce:import kind="algorithm" src="algorithm_upto.scxml" as="Upto"/>
"#,
            "",
        ),
    );
    assert!(ok, "a scalar algorithm is called like a function:\n{out}");
}

#[test]
fn an_imported_algorithm_nothing_calls_is_refused_at_its_import() {
    let (ok, out) = run_calling(
        &["check"],
        &calling_doc(
            "sce-static",
            r#"<state id="s"><transition event="tick" type="internal"><assign location="count" expr="Clamp(count, 5)"/></transition></state>"#,
        ),
    );
    assert!(!ok, "`Upto` is imported and never called:\n{out}");
    assert_refused_at(&out, "scxml/static-datamodel-rule", 5);
    assert!(out.contains("Upto"), "the refusal names the import:\n{out}");
}

#[test]
fn a_list_returning_algorithm_is_refused_where_it_is_called() {
    let (ok, out) = run_calling(
        &["check"],
        &calling_doc(
            "sce-static",
            r#"<state id="s"><transition event="tick" type="internal">
      <assign location="count" expr="Clamp(count, 5)"/>
      <log label="l" expr="Upto(count)"/>
    </transition></state>"#,
        ),
    );
    assert!(
        !ok,
        "only a host calls an algorithm returning a list:\n{out}"
    );
    assert!(
        out.contains("list<uint32>"),
        "the refusal names the slot:\n{out}"
    );
}

/// A `sce-static` machine receives the failures of what it runs (SCE
/// Accepted Subset §2.15, SCE_FORGE.md §3.4.1): a `may-fail` algorithm is
/// called, and its failure becomes `error.execution` in place of the
/// statement — on every backend that lowers the model.
///
/// ⚠ This test used to hold the opposite, that such a call is refused: the
/// machine had no failure channel, so the call could only be lowered as if
/// it returned a value. E12 D5 gave it one.
#[test]
fn a_may_fail_algorithm_is_received_where_a_static_machine_calls_it() {
    let may_fail_clamp = ALGORITHM_CLAMP.replace(
        r#"<sce:return type="uint32"/>"#,
        r#"<sce:return type="uint32" may-fail="true"/>"#,
    );
    let document = calling_doc(
        "sce-static",
        r#"<state id="s"><transition event="tick" type="internal"><assign location="count" expr="Clamp(count, 5)"/></transition></state>"#,
    )
    .replace(
        r#"  <sce:import kind="algorithm" src="algorithm_upto.scxml" as="Upto"/>
"#,
        "",
    );
    for lang in ["kotlin", "rust", "python"] {
        let (ok, out) = run_beside(
            &["check", "-l", lang],
            &document,
            &[("algorithm_clamp.scxml", may_fail_clamp.as_str())],
        );
        assert!(
            ok,
            "--lang {lang}: the machine receives Clamp's failure:\n{out}"
        );
    }
}

/// A machine calling `Clamp`, importing it alone: the document the tests below
/// generate for the backends whose imports are written by the machine.
fn calling_clamp_alone() -> String {
    calling_doc(
        "sce-static",
        r#"<state id="s"><transition event="tick" type="internal"><assign location="count" expr="Clamp(count, 5)"/></transition></state>"#,
    )
    .replace(
        r#"  <sce:import kind="algorithm" src="algorithm_upto.scxml" as="Upto"/>
"#,
        "",
    )
}

#[test]
fn a_go_machine_calls_the_package_its_algorithms_generation_put_it_in() {
    // The call is the package's name and the algorithm's exported symbol, and
    // the import is the module path the packages live under: the identity a forge
    // kind importing the same algorithm derives, so the two agree on where it is.
    // A prefix's trailing slash is the same prefix.
    let out_dir = tempdir().expect("tempdir");
    let (ok, out) = run_beside(
        &[
            "generate",
            "-l",
            "go",
            "-o",
            out_dir.path().to_str().expect("a path"),
            "--go-module-prefix",
            "github.com/acme/gen/",
        ],
        &calling_clamp_alone(),
        &[("algorithm_clamp.scxml", ALGORITHM_CLAMP)],
    );
    assert!(ok, "the machine generates:\n{out}");
    let generated: Vec<_> = std::fs::read_dir(out_dir.path())
        .expect("the output directory")
        .map(|entry| entry.expect("an entry").path())
        .filter(|path| path.extension().is_some_and(|e| e == "go"))
        .collect();
    assert_eq!(generated.len(), 1, "one machine: {generated:?}");
    let source = std::fs::read_to_string(&generated[0]).expect("a generated machine");
    // The package is imported under the alias a forge kind importing the same
    // algorithm uses (a name no author's local can be), and the call carries it.
    assert!(
        source.contains("\tsce_clamp \"github.com/acme/gen/clamp\"\n"),
        "the machine imports the algorithm's package by the module path"
    );
    assert!(
        source.contains("sce_clamp.Clamp(p.vCount, 5)"),
        "the call names the package's alias and the exported function"
    );
}

#[test]
fn a_python_machine_calls_the_module_its_algorithms_generation_put_it_in() {
    // The call is the module's name and the algorithm's function, and the import
    // is the sibling-module one a forge kind importing the same algorithm
    // writes: the two agree on where the algorithm is.
    let out_dir = tempdir().expect("tempdir");
    let (ok, out) = run_beside(
        &[
            "generate",
            "-l",
            "python",
            "-o",
            out_dir.path().to_str().expect("a path"),
        ],
        &calling_clamp_alone(),
        &[("algorithm_clamp.scxml", ALGORITHM_CLAMP)],
    );
    assert!(ok, "the machine generates:\n{out}");
    let generated: Vec<_> = std::fs::read_dir(out_dir.path())
        .expect("the output directory")
        .map(|entry| entry.expect("an entry").path())
        .filter(|path| path.extension().is_some_and(|e| e == "py"))
        .collect();
    assert_eq!(generated.len(), 1, "one machine: {generated:?}");
    let source = std::fs::read_to_string(&generated[0]).expect("a generated machine");
    // The module is imported under the alias a forge kind importing the same
    // algorithm uses (a name no author's local can be), and the call carries it.
    assert!(
        source.contains("\nfrom . import clamp as sce_clamp\n"),
        "the machine imports the algorithm's module as a sibling"
    );
    assert!(
        source.contains("sce_clamp.clamp(self.v_count, 5)"),
        "the call names the module's alias and the function"
    );
}

#[test]
fn a_go_machine_calling_an_algorithm_needs_the_module_its_packages_live_under() {
    // A Go import path has no valid bare form, so without the module path there
    // is nothing to write the import from. It is a configuration error naming the
    // flag, not a construct the backend lacks: the same refusal a forge kind
    // importing another gives.
    let (ok, out) = run_beside(
        &["check", "-l", "go"],
        &calling_clamp_alone(),
        &[("algorithm_clamp.scxml", ALGORITHM_CLAMP)],
    );
    assert!(!ok, "no module path was given:\n{out}");
    assert!(
        out.contains("generate/invalid-config") && out.contains("go_module_prefix"),
        "the refusal names what is missing:\n{out}"
    );
    let (ok, out) = run_beside(
        &[
            "check",
            "-l",
            "go",
            "--go-module-prefix",
            "github.com/acme/gen",
        ],
        &calling_clamp_alone(),
        &[("algorithm_clamp.scxml", ALGORITHM_CLAMP)],
    );
    assert!(ok, "given the module path, the machine lowers:\n{out}");
}

#[test]
fn an_algorithm_import_whose_file_is_missing_is_refused_at_its_import() {
    let (ok, out) = run_beside(
        &["check"],
        &calling_doc(
            "sce-static",
            r#"<state id="s"><transition event="tick" type="internal"><assign location="count" expr="Clamp(count, 5)"/></transition></state>"#,
        ),
        &[("algorithm_upto.scxml", ALGORITHM_LIST)],
    );
    assert!(
        !ok,
        "algorithm_clamp.scxml is not beside the document:\n{out}"
    );
    assert_refused_at(&out, "import/file-not-found", 4);
    assert!(out.contains("algorithm_clamp.scxml"), "{out}");
}

#[test]
fn an_algorithm_import_under_another_data_model_is_refused() {
    let (ok, out) = run_calling(
        &["check"],
        &calling_doc("ecmascript", r#"<state id="s"/>"#)
            .replace(r#"sce:type="uint32" expr="0""#, r#"expr="0""#),
    );
    assert!(!ok, "only sce-static lowers an algorithm call:\n{out}");
    assert_refused_at(&out, "scxml/static-datamodel-rule", 4);
}

// ── Every scenario is replayed on every backend that lowers the model ────

/// How a backend's driver reaches the scenarios.
enum Reach {
    /// It names each one: the text, with `{s}` the scenario file's own name (a
    /// machine can have several), is in the driver for every scenario it replays.
    Names(&'static str),
    /// It finds them by scanning the scenario directory, as the Interpreter does,
    /// so it replays every scenario with no line naming one, and a scenario added
    /// to the directory with no edit. The text is the scan, in the driver.
    Scans(&'static str),
}

/// The driver that replays scenarios on a backend, and how it reaches them. A
/// backend that lowers sce-static and is not listed here fails the test below
/// until it has one.
const SCENARIO_DRIVERS: &[(&str, &str, Reach)] = &[
    (
        "rust",
        // Included by tests/static_scenarios.rs and tests/static_scenarios_ap.rs,
        // which replay it on the machines of each class (docs/adr/0086,
        // section 16.3).
        "backends/rust/tests/tests/static_scenarios/replay.rs",
        Reach::Names("static_datamodel/scenarios/{s}.json"),
    ),
    (
        "kotlin",
        "backends/kotlin/tests/src/test/kotlin/com/sce/integration/StaticScenarioTest.kt",
        Reach::Names("scenario(\"{s}\")"),
    ),
    // One unit per machine, made by the build from the scenario directory
    // (tests/integration/static_scenarios/StaticScenarioMachineTest.cpp.in).
    (
        "cpp",
        "tests/CMakeLists.txt",
        Reach::Scans(
            "sce_add_static_scenario_suite(\n    TARGET static_datamodel_generated_cpp_test\n    \
             SCENARIOS ${CMAKE_SOURCE_DIR}/sce-build/tests/fixtures/static_datamodel/scenarios\n",
        ),
    ),
    (
        "go",
        "backends/go/tests/integration/static_datamodel/static_scenarios_test.go",
        Reach::Names("replay(t, \"{s}\""),
    ),
    (
        "python",
        "backends/python/tests/integration/static_datamodel/test_static_scenarios.py",
        Reach::Names("replay(\"{s}\")"),
    ),
    // Built by CMake from the fixtures, so there is no machine to commit.
    (
        "c11",
        "backends/c/tests/integration/test_static_scalars.c",
        Reach::Names("_scenario(\"{s}\""),
    ),
    // A backend that lowers the model in part replays every scenario of the machines
    // it lowers, and is asked about each machine (`check -l swift`), so a construct it
    // gains joins the list by itself.
    (
        "swift",
        "backends/swift/tests/Tests/StaticDatamodelTests/ScalarScenarioTests.swift",
        Reach::Names("replay(\"{s}\""),
    ),
];

/// The engine a scenario is replayed on beside the six of [`SCENARIO_DRIVERS`]:
/// the Interpreter, which runs the machine `sce-codegen lower` makes of it and
/// finds the scenarios by scanning their directory.
const INTERPRETER: &str = "interpreter";

/// The scenarios an engine does not replay yet because it does not lower their
/// machine yet, an engine to a line, with why: the machine is refused there by
/// name (`generate/unsupported-feature`). The step that lowers the construct on
/// an engine takes that engine's line off and replays the scenario in its driver;
/// the test below fails for a line whose engine lowers the machine, and for a
/// machine no engine lowers that does not name every engine here.
/// Emptied once by step 5 of docs/adr/0055 and again by its step 9; the scenario of
/// a union (docs/adr/0092, step 4) is replayed on every engine, and the scenario of a lift
/// into a record that holds a list (docs/adr/0087, Landing order item 8) on every engine
/// since the Interpreter's slice of that item, which emptied it a third time.
/// The table a router keeps by key expression and peer (`linkstate_interest`,
/// docs/adr/0108, D12), lowered by no engine while no lane held its list of
/// texts, is replayed on the Interpreter, Rust and C11 since they hold one
/// (docs/adr/0086, section 7.3), which emptied it a fourth time.
const NOT_YET_LOWERED: &[(&str, &str, &str)] = &[];

/// Where each backend's static datamodel tree places a machine: the file that
/// exists only if it did. No checkout commits one (the Rust tree is a build
/// output of its crate, the Kotlin tree of its module, the Go tree of its
/// module's `go generate`, and the Swift tree of its package's build tool
/// plugin, docs/adr/0097), so each is read where `sce-codegen materialize`
/// writes it.
const PLACED_MACHINES: &[(&str, Placed, &str)] = &[
    (
        "rust",
        Placed::Materialized("rust-static-datamodel"),
        "backends/rust/scenarios/src/integration/static_datamodel/{m}_sm.rs",
    ),
    (
        "kotlin",
        Placed::Materialized("kotlin-static-datamodel"),
        "backends/kotlin/tests/src/main/kotlin/com/sce/integration/static_datamodel/{m}/{m}Sm.kt",
    ),
    (
        "go",
        Placed::Materialized("go-static-datamodel"),
        "backends/go/tests/integration/static_datamodel/{m}/{m}_sm.go",
    ),
    (
        "swift",
        Placed::Materialized("swift-static-datamodel"),
        "backends/swift/tests/Generated/Sources/StaticDatamodelMachines/{m}_sm.swift",
    ),
];

/// Where a backend's static datamodel tree is read.
enum Placed {
    /// In the materialization of the named tree.
    Materialized(&'static str),
}

/// The Go mutation casefile declares the machines `go-static-datamodel`
/// writes as targets, because a mutated template reaches the tests only through
/// them. A machine the tree writes and the casefile does not declare is one the
/// round would regenerate and never restore.
///
/// The casefile does not type that list: it derives it from the tree with one
/// `mutation_targets_glob` pattern over the tree (`<tree>:<pattern>`), which
/// the round expands once it has written the tree, so a machine added to the
/// fixtures owes the casefile nothing. What is held here is the derivation,
/// asked of the harness that owns the casefile vocabulary (`scripts/mutate
/// --declares`) and not read out of the casefile's text: the pattern over the
/// tree is declared, every machine the tree writes is a file the pattern
/// matches, and the casefile types no machine of its own, which would be the
/// hand-kept second list again.
///
/// A directory the tree writes holds a machine (`<m>_sm.go`, with one
/// `<m>__sce_synth_invoke__<id>_sm.go` beside it for each child an `<invoke>`
/// declares in place, and one `<stem>_sm.go` for each document a hybrid
/// `<invoke>` declares in `sce:candidates`) or an imported algorithm's package
/// (`<m>.go`). Every
/// `*_sm.go` is a target, the children included: a child is generated from the
/// same templates as its parent, and one the casefile left out is one the round
/// would regenerate and never restore. An algorithm's package is not: its
/// generation reads neither a statechart template nor a lowering spelling, so it
/// comes back from the regeneration as it was.
#[test]
fn the_go_mutation_casefile_names_every_go_machine() {
    const PATTERN: &str =
        "go-static-datamodel:backends/go/tests/integration/static_datamodel/*/*_sm.go";
    let root = repo_root();
    let casefile_path =
        "sce-build/tests/mutations/a_static_go_machine_ends_its_block_at_a_failure_go.cases";
    let casefile = std::fs::read_to_string(root.join(casefile_path)).expect("the Go casefile");
    let typed_machine = casefile.lines().find(|line| {
        line.starts_with("mutation_targets ")
            && line.contains("backends/go/tests/integration/static_datamodel/")
    });
    assert!(
        typed_machine.is_none(),
        "the Go casefile types a machine as a mutation target ({typed_machine:?}); the machines \
         are derived by its `mutation_targets_glob` pattern, and a typed line is a second list \
         that the next machine will owe a line to"
    );
    let declared = std::process::Command::new(root.join("scripts/mutate"))
        .arg("--declares")
        .arg(casefile_path)
        .current_dir(&root)
        .output()
        .expect("run scripts/mutate --declares");
    assert!(
        declared.status.success(),
        "`scripts/mutate --declares` failed over the Go casefile:\n{}",
        String::from_utf8_lossy(&declared.stderr)
    );
    let declared_targets: std::collections::BTreeSet<String> =
        String::from_utf8_lossy(&declared.stdout)
            .lines()
            .filter_map(|line| line.strip_prefix("target\t"))
            .map(str::to_owned)
            .collect();
    assert!(
        declared_targets.contains(PATTERN),
        "the Go casefile does not declare the pattern {PATTERN} over the tree; it declares \
         {declared_targets:?}"
    );
    let written = common::materialized::file(
        env!("CARGO_BIN_EXE_sce-codegen"),
        "go-static-datamodel",
        "backends/go/tests/integration/static_datamodel",
    );
    let mut directories: Vec<String> = std::fs::read_dir(&written)
        .expect("the Go machines the tree writes")
        .map(|entry| entry.expect("an entry").path())
        .filter(|path| path.is_dir())
        .map(|path| path.file_name().unwrap().to_string_lossy().into_owned())
        .collect();
    directories.sort();
    assert!(!directories.is_empty(), "no Go machine to judge");
    let mut machines = 0;
    for directory in directories {
        let entries: Vec<std::path::PathBuf> = std::fs::read_dir(written.join(&directory))
            .expect("a Go package directory")
            .map(|entry| entry.expect("an entry").path())
            .collect();
        assert!(
            entries.iter().all(|path| path.is_file()),
            "{directory} holds a directory, which the pattern {PATTERN} does not reach"
        );
        let mut generated: Vec<String> = entries
            .iter()
            .map(|path| path.file_name().unwrap().to_string_lossy().into_owned())
            .filter(|name| name.ends_with("_sm.go"))
            .collect();
        generated.sort();
        if generated.is_empty() {
            let algorithm_file = written.join(&directory).join(format!("{directory}.go"));
            assert!(
                algorithm_file.exists(),
                "{directory} holds neither a machine nor an algorithm's package"
            );
            continue;
        }
        assert!(
            generated.contains(&format!("{directory}_sm.go")),
            "{directory} holds machine files {generated:?} and not the machine it is named for"
        );
        machines += generated.len();
    }
    assert!(machines > 0, "no Go machine to judge");
}

/// The tree of each backend's static datamodel machines, as
/// `tools/codegen/trees/<tree>.toml` declares it (ADR 0097).
const STATIC_DATAMODEL_TREES: [&str; 5] = [
    "rust-static-datamodel",
    "kotlin-static-datamodel",
    "go-static-datamodel",
    "python-static-datamodel",
    "swift-static-datamodel",
];

/// The fixtures a static datamodel tree derives its machines from: every file
/// of the directory holding this text.
const STATIC_FIXTURES: &str = "sce-build/tests/fixtures/static_datamodel/*.scxml";
const STATIC_DATAMODEL: &str = r#"datamodel="sce-static""#;

/// Whether a rule of `manifest` derives its members from the fixture
/// directory, by the datamodel each declares, rather than from a list.
fn derives_its_machines(manifest: &sce_build::action::tree::TreeManifest) -> bool {
    use sce_build::action::tree::Containing;
    manifest.generation.iter().any(|rule| {
        rule.each.as_ref().is_some_and(|each| {
            each.files.as_deref() == Some(STATIC_FIXTURES)
                && matches!(&each.containing, Some(Containing::One(text)) if text == STATIC_DATAMODEL)
        })
    })
}

/// Whether a generation of `manifest` names the document `document`.
fn names_document(manifest: &sce_build::action::tree::TreeManifest, document: &str) -> bool {
    manifest
        .generation
        .iter()
        .any(|rule| rule.arguments.iter().any(|argument| argument == document))
}

/// The Swift numerical conformance harness (`generate-conformance --language
/// swift`) is a file of the swift-static-datamodel tree, compiled in the
/// target beside the units the tree's other generations write, and it calls
/// the unit of every fixture it holds (`conformance::lang_supports_fixture`).
/// So every fixture it holds has its document named by a generation of the
/// tree, as a catalog sweep names it: its path relative to the root, `.` and
/// `..` read as written. Red if a kind Swift lowers is left out of the kinds
/// the tree sweeps the catalog for, which leaves the harness calling a unit
/// the target does not hold.
#[test]
fn the_swift_tree_writes_the_unit_of_every_fixture_its_harness_holds() {
    use sce_build::conformance::{lang_supports_fixture, Manifest, FORGE_CATALOG_RELATIVE_PATH};
    let root = repo_root();
    let manifest = Manifest::load(&root.join(FORGE_CATALOG_RELATIVE_PATH))
        .unwrap_or_else(|e| panic!("the conformance catalog loads: {e}"));
    // The resources directory beside the catalog's, as a catalog sweep reads it.
    let resources = Path::new(FORGE_CATALOG_RELATIVE_PATH)
        .parent()
        .and_then(Path::parent)
        .expect("the catalog lies two directories below the root")
        .join("resources");
    let tree = sce_build::action::tree::tree(&root, "swift-static-datamodel")
        .and_then(|manifest| manifest.expand(&root))
        .unwrap_or_else(|e| panic!("the Swift tree expands: {e}"));
    let named: std::collections::BTreeSet<&str> = tree
        .generations
        .iter()
        .flat_map(|placed| placed.generation.arguments.iter().map(String::as_str))
        .collect();
    let mut held = 0;
    let mut unwritten = Vec::new();
    for fixture in &manifest.fixtures {
        let holds = lang_supports_fixture(fixture, Language::Swift, &root.join(&resources))
            .unwrap_or_else(|e| panic!("{}: {e}", fixture.name));
        if !holds {
            continue;
        }
        held += 1;
        let document = as_written(&fixture.document_path(&resources));
        if !named.contains(document.as_str()) {
            unwritten.push(format!("{} ({document})", fixture.name));
        }
    }
    // Held to something: the harness holds well over a hundred fixtures.
    assert!(held > 100, "the Swift harness holds only {held} fixtures");
    assert!(
        unwritten.is_empty(),
        "the Swift harness holds {} fixtures whose unit no generation of \
         swift-static-datamodel writes:\n{}",
        unwritten.len(),
        unwritten.join("\n")
    );
}

/// `path` with `.` and `..` read as they are written, a `..` with nothing
/// before it to take back kept, as a catalog sweep names a fixture's document.
fn as_written(path: &Path) -> String {
    let mut out = PathBuf::new();
    for part in path.components() {
        match part {
            std::path::Component::CurDir => {}
            std::path::Component::ParentDir if out.file_name().is_some() => {
                out.pop();
            }
            other => out.push(other.as_os_str()),
        }
    }
    out.display().to_string()
}

/// A document of a test's own is laid with the fixtures it reaches, through each other, and with
/// no other: the codec names a record and a union, and the cases of the union are named by the
/// union alone. The record names the codec, and the document given stands there. Red if a fixture
/// reached is left out, if the one of the given name is laid over it, or if the whole directory is
/// copied again.
#[test]
fn a_document_is_laid_with_the_fixtures_it_reaches_and_no_others() {
    let own = "codec_semver_text.scxml";
    let text = std::fs::read_to_string(static_fixtures::document(own)).expect("a fixture")
        + "<!-- the test's own -->\n";
    let dir = static_fixtures::laid(&[(own, &text)], &["static_counter.scxml"]);
    let laid: BTreeSet<String> = std::fs::read_dir(dir.path())
        .expect("the directory laid out")
        .map(|entry| entry.expect("an entry").file_name())
        .map(|name| name.to_string_lossy().into_owned())
        .collect();
    let reached = [
        own,
        "enum_semver_identifier_kind.scxml",
        "semver_alphanumeric.scxml",
        "semver_numeric.scxml",
        "semver_version.scxml",
        "static_counter.scxml",
        "union_semver_identifier.scxml",
    ];
    assert_eq!(laid, BTreeSet::from(reached.map(String::from)));
    let path = dir.path().join(own);
    assert_eq!(std::fs::read_to_string(&path).expect("it is laid"), text);
    let (ok, out) = run_at(&check_args("rust"), &path);
    assert!(ok, "it is read with all it reaches beside it:\n{out}");
}

/// A scenario file: its name, and the machine it says it is a run of.
struct Scenario {
    stem: String,
    machine: String,
}

/// Every scenario of `fixtures/static_datamodel/scenarios`, in the order of their names.
fn scenarios() -> Vec<Scenario> {
    let mut files: Vec<PathBuf> = std::fs::read_dir(static_fixtures::directory().join("scenarios"))
        .expect("the scenarios directory")
        .map(|entry| entry.expect("an entry").path())
        .filter(|path| path.extension().is_some_and(|e| e == "json"))
        .collect();
    files.sort();
    files
        .iter()
        .map(|file| {
            let text = std::fs::read_to_string(file).expect("a scenario");
            let value: serde_json::Value = serde_json::from_str(&text).expect("a scenario is JSON");
            Scenario {
                stem: file
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .expect("a scenario file has a name")
                    .to_string(),
                machine: value["machine"]
                    .as_str()
                    .expect("a scenario names its machine")
                    .to_string(),
            }
        })
        .collect()
}

/// The engines a machine is asked about: every language, and the Interpreter.
fn engines() -> impl Iterator<Item = &'static str> {
    Language::ALL
        .iter()
        .map(|language| language.canonical_name())
        .chain([INTERPRETER])
}

/// Whether `machine` is a statechart of the standard library, which a scenario names by its library
/// name (`sce:std/shared/record_list`): it is read from the library this generator embeds and
/// committed under the stem of that name. Any other is a fixture, named by its stem.
fn is_standard(machine: &str) -> bool {
    machine.starts_with(sce_build::forge::stdlib::SCHEME)
}

/// Which engines lower each machine a scenario names, as the generator answers.
struct Lowering {
    engines_of: BTreeMap<String, BTreeSet<&'static str>>,
    /// How many times the generator was started to answer.
    starts: usize,
}

impl Lowering {
    /// The engines that lower `machine`, named as a scenario names it.
    fn of(&self, machine: &str) -> &BTreeSet<&'static str> {
        &self.engines_of[machine]
    }
}

/// Whether `engine` lowers `machine`, asked of the document where it lies: a fixture beside what
/// it imports, a statechart of the standard library in the library.
///
/// Each language is asked with what it needs to read the machine's imports ([`check_args`]): Go
/// asked with no module path is refused for the path, whatever the machine holds, and would be
/// read as a backend that does not lower it, so its driver would be held to no scenario of a
/// machine that imports a document which imports another.
///
/// The Interpreter is no language `check` names, and it finds the scenarios by scanning their
/// directory (`AStaticDatamodelRunsLoweredUnderTheInterpreterTest`), so a machine only it lowers
/// is replayed all the same: a construct lands in one engine first, and the others are refused by
/// name until their turn (docs/adr/0005).
fn is_lowered(engine: &str, machine: &str) -> bool {
    let file_name = format!("{machine}.scxml");
    let document = if is_standard(machine) {
        PathBuf::from(file_name)
    } else {
        static_fixtures::document(&file_name)
    };
    let args = if engine == INTERPRETER {
        vec!["lower"]
    } else {
        check_args(engine)
    };
    run_at(&args, &document).0
}

/// [`Lowering`] of every machine the scenarios name. The generator is started once for a machine
/// and an engine, however many scenarios are a run of the machine and whichever test of this
/// process asks first, and the starts run side by side ([`common::materialized::cores`]).
fn lowering() -> &'static Lowering {
    static ANSWERED: OnceLock<Lowering> = OnceLock::new();
    ANSWERED.get_or_init(|| {
        let mut engines_of: BTreeMap<String, BTreeSet<&'static str>> = scenarios()
            .into_iter()
            .map(|scenario| (scenario.machine, BTreeSet::new()))
            .collect();
        let questions: Vec<(String, &'static str)> = engines_of
            .keys()
            .flat_map(|machine| engines().map(move |engine| (machine.clone(), engine)))
            .collect();
        let next = AtomicUsize::new(0);
        let ask = || {
            let before = STARTS.get();
            let mut lowered = Vec::new();
            while let Some((machine, engine)) = questions.get(next.fetch_add(1, Ordering::Relaxed))
            {
                if is_lowered(engine, machine) {
                    lowered.push((machine, *engine));
                }
            }
            (lowered, STARTS.get() - before)
        };
        let mut starts = 0;
        std::thread::scope(|scope| {
            let askers: Vec<_> = (0..common::materialized::cores().get())
                .map(|_| scope.spawn(ask))
                .collect();
            for asker in askers {
                let (lowered, started) = asker.join().expect("a thread asks its questions");
                starts += started;
                for (machine, engine) in lowered {
                    engines_of
                        .get_mut(machine)
                        .expect("a question is of a machine")
                        .insert(engine);
                }
            }
        });
        Lowering { engines_of, starts }
    })
}

/// A scenario (`fixtures/static_datamodel/scenarios/<name>.json`) is the
/// behaviour of a sce-static machine, stated once and replayed by every
/// backend that lowers the model. Which backends those are is ASKED of the
/// generator — each scenario's machine is checked in every language — not
/// written here, so a backend that starts lowering the model is held to
/// every scenario at once. Each backend's tree manifest derives its machines
/// from the fixture directory, and names each standard statechart a scenario
/// names by its library name, so what is held is that it does, and that the
/// machine is committed where each driver builds it from — or the driver would
/// replay a machine nobody regenerates.
#[test]
fn every_scenario_is_replayed_on_every_backend_that_lowers_its_machine() {
    let root = repo_root();
    let scenarios = scenarios();
    assert!(!scenarios.is_empty(), "no scenario to judge");
    let trees: Vec<sce_build::action::tree::TreeManifest> = STATIC_DATAMODEL_TREES
        .iter()
        .map(|name| {
            sce_build::action::tree::tree(&root, name)
                .unwrap_or_else(|e| panic!("the tree {name} is declared: {e}"))
        })
        .collect();
    for Scenario { stem, machine } in &scenarios {
        let file_name = format!("{machine}.scxml");
        if is_standard(machine) {
            assert!(
                sce_build::forge::stdlib::lookup(Path::new(&file_name)).is_some(),
                "{stem}: the standard library holds no {file_name}"
            );
        } else {
            assert!(
                static_fixtures::file_names().contains(&file_name),
                "{stem}: no fixture {file_name}"
            );
        }
    }
    let started_here = STARTS.get();
    let lowering = lowering();
    for Scenario {
        stem,
        machine: machine_name,
    } in &scenarios
    {
        let standard = is_standard(machine_name);
        let machine = machine_name.rsplit('/').next().expect("a name");
        for tree in &trees {
            let name = &tree.tree.name;
            assert!(
                derives_its_machines(tree),
                "{stem}: {name} lists its machines by hand, so {machine} is one it may not commit"
            );
            // A standard statechart a scenario names is a document of the tree's own.
            assert!(
                !standard || names_document(tree, &format!("{machine_name}.scxml")),
                "{stem}: {name} does not generate {machine_name}, which the scenario names, so its \
                 driver would replay a machine nobody regenerates"
            );
        }
        let lowered_on = lowering.of(machine_name);
        // An engine listed as not lowering the machine yet does not: a line its
        // step forgot to take off would excuse a driver from a scenario it can run.
        let listed: Vec<(&str, &str)> = NOT_YET_LOWERED
            .iter()
            .filter(|(s, _, _)| *s == stem)
            .map(|(_, engine, why)| (*engine, *why))
            .collect();
        for (engine, why) in &listed {
            assert!(
                !lowered_on.contains(engine),
                "{stem}: {engine} lowers {machine} now, and NOT_YET_LOWERED still says \
                 \"{why}\": replay the scenario in its driver and take the line off"
            );
        }
        // A machine no engine lowers yet is a scenario nothing runs, which is
        // admitted only while every engine says why it does not.
        let unlisted: Vec<&str> = SCENARIO_DRIVERS
            .iter()
            .map(|(lang, _, _)| *lang)
            .chain([INTERPRETER])
            .filter(|engine| !listed.iter().any(|(named, _)| named == engine))
            .collect();
        assert!(
            !lowered_on.is_empty() || unlisted.is_empty(),
            "{stem}: {machine}: no backend lowers it, so no scenario runs it, and NOT_YET_LOWERED \
             does not say why for {unlisted:?}"
        );
        // A backend that lowers the machine places it where its driver builds
        // it from; one that refuses it has nothing to place.
        for (lang, placed, at) in PLACED_MACHINES {
            if !lowered_on.contains(lang) {
                continue;
            }
            let relative = at.replace("{m}", machine);
            let Placed::Materialized(tree) = placed;
            let path =
                common::materialized::file(env!("CARGO_BIN_EXE_sce-codegen"), tree, &relative);
            assert!(
                path.exists(),
                "{stem}: {machine}: its {lang} tree has not placed {}",
                path.display()
            );
        }
        for lang in lowered_on.iter().filter(|engine| **engine != INTERPRETER) {
            let (_, driver, reach) = SCENARIO_DRIVERS
                .iter()
                .find(|(l, _, _)| l == lang)
                .unwrap_or_else(|| {
                    panic!("{stem}: {lang} lowers {machine} but has no scenario driver")
                });
            let source = std::fs::read_to_string(root.join(driver)).expect("a driver");
            match reach {
                Reach::Names(marker) => assert!(
                    source.contains(&marker.replace("{s}", stem)),
                    "{lang}: {driver} does not replay the scenario {stem}"
                ),
                Reach::Scans(scan) => assert!(
                    source.contains(scan),
                    "{lang}: {driver} no longer scans the scenario directory, so nothing \
                     replays {stem} there"
                ),
            }
        }
    }
    // The generator answers of a machine and an engine, so it is started once for each, and not
    // once more for every scenario of a machine that has several.
    assert_eq!(
        lowering.starts,
        lowering.engines_of.len() * engines().count(),
        "the generator is started once for each of {} machines and each engine",
        lowering.engines_of.len()
    );
    assert_eq!(
        STARTS.get(),
        started_here,
        "judging the scenarios starts the generator again"
    );
}

/// The namespace of SCE's elements and attributes.
const SCE_NS: &str = "http://sce.dev/ext";

/// What the type grammar's census asks of a constructor.
enum Standing {
    /// Every lane holds a value of it: it is in the refusal table, in the size
    /// table and in an event schema of a scenario every lane replays.
    EveryLane,
    /// Not every lane holds one yet, by the decision named, so it is missing
    /// from one of the three; a constructor found in all of them is
    /// [`Standing::EveryLane`], and says so.
    NotYet(&'static str),
}

/// The constructor at the top of `ty`, as the census names it, and what the
/// census asks of it. The match names every constructor of the grammar, so one
/// added to it does not compile here until its row is written, beside a type
/// of it in [`ONE_OF_EACH`].
fn standing(ty: &WrittenType) -> (&'static str, Standing) {
    match ty {
        TypeOf::Scalar(SceType::Enum(_)) => ("enum", Standing::EveryLane),
        TypeOf::Scalar(_) => ("scalar", Standing::EveryLane),
        TypeOf::Text { .. } => ("string", Standing::EveryLane),
        TypeOf::Bytes { .. } => ("bytes", Standing::EveryLane),
        TypeOf::Regexp { .. } => ("regexp", Standing::EveryLane),
        TypeOf::Optional { .. } => ("optional", Standing::EveryLane),
        TypeOf::Record { .. } => ("record", Standing::EveryLane),
        TypeOf::Union { .. } => ("union", Standing::EveryLane),
        TypeOf::List { .. } => ("list", Standing::EveryLane),
        TypeOf::Map { .. } => ("map", Standing::NotYet(MAP_LANDING)),
        TypeOf::Set { .. } => ("set", Standing::NotYet(MAP_LANDING)),
        TypeOf::Decimal(_) => ("decimal", Standing::NotYet(DECIMAL_LANDING)),
        // Each instance writes its argument in a parameter's place, so no lane
        // is ever handed one.
        TypeOf::Param { .. } => ("parameter", Standing::NotYet("docs/adr/0166, D5")),
        TypeOf::Inductive { .. } => ("inductive", Standing::NotYet(INDUCTIVE_LANDING)),
        TypeOf::JsonObject(_) => ("json_object", Standing::NotYet(JSON_OBJECT_LANDING)),
    }
}

/// A type of each constructor of the grammar, in the order [`standing`] names
/// them.
const ONE_OF_EACH: &[&str] = &[
    "enum:Level",
    "uint8",
    "string[8]",
    "bytes[8]",
    "regexp[8]",
    "optional<uint8>",
    "record:Item",
    "union:Shape",
    "list<uint8>[2]",
    "map<uint8, uint8>[2]",
    "set<uint8>[2]",
    "decimal(9, 2)",
    "$T",
    "record:Tree[3]",
    "json_object[8, depth 1, members 1]",
];

/// The constructors of a written type at every depth, as [`standing`] names
/// them.
fn constructors_of_type(ty: &WrittenType, found: &mut BTreeSet<&'static str>) {
    found.insert(standing(ty).0);
    match ty {
        TypeOf::Optional { elem } | TypeOf::List { elem, .. } => constructors_of_type(elem, found),
        TypeOf::Map { key, value, .. } => {
            constructors_of_type(key, found);
            constructors_of_type(value, found);
        }
        TypeOf::Set { key, .. } => constructors_of_type(key, found),
        TypeOf::Scalar(_)
        | TypeOf::Text { .. }
        | TypeOf::Bytes { .. }
        | TypeOf::Regexp { .. }
        | TypeOf::Record { .. }
        | TypeOf::Union { .. }
        | TypeOf::Decimal(_)
        | TypeOf::Param { .. }
        | TypeOf::JsonObject(_)
        | TypeOf::Inductive { .. } => {}
    }
}

/// The constructors of a type as `tests/json_text/payload_refusal.json` spells
/// one, at every depth, as [`standing`] names them.
fn constructors_of_descriptor(descriptor: &serde_json::Value, found: &mut BTreeSet<&'static str>) {
    // A text with no bound is its name alone, and an enum the list of its names.
    if let Some(name) = descriptor.as_str() {
        found.insert(if name == "string" { "string" } else { "scalar" });
        return;
    }
    if descriptor.is_array() {
        found.insert("enum");
        return;
    }
    if let Some(elem) = descriptor.get("optional") {
        found.insert("optional");
        constructors_of_descriptor(elem, found);
    } else if let Some(elem) = descriptor.get("list") {
        found.insert("list");
        constructors_of_descriptor(elem, found);
    } else if let Some(fields) = descriptor.get("record") {
        found.insert("record");
        for field in fields.as_object().expect("a record's fields").values() {
            constructors_of_descriptor(field, found);
        }
    } else if let Some(union) = descriptor.get("union") {
        found.insert("union");
        for case in union["cases"]
            .as_object()
            .expect("a union's cases")
            .values()
        {
            if !case.is_null() {
                constructors_of_descriptor(case, found);
            }
        }
    } else {
        let leaf = ["string", "bytes", "regexp"]
            .into_iter()
            .find(|leaf| descriptor.get(leaf).is_some())
            .unwrap_or_else(|| panic!("the refusal table spells a type as {descriptor}"));
        found.insert(leaf);
    }
}

/// A constructor of the type grammar is the whole language's: every runtime
/// refuses what is no value of it (the shared refusal table), its size is
/// written out by hand (the size table), and a scenario every lane replays
/// receives or sends one in an event's data (docs/adr/0092, section 12 item 7).
/// A constructor added without its cases fails here and not in a consumer, and
/// one a lane does not hold yet is named with the decision that lands it, until
/// it is in all three.
///
/// That a lane replays the scenarios of each machine it lowers is
/// `every_scenario_is_replayed_on_every_backend_that_lowers_its_machine`, so what
/// is asked here is whether every lane lowers the machine.
#[test]
fn every_constructor_of_the_type_grammar_is_held_on_every_lane() {
    let root = repo_root();
    let json = |path: &Path| -> serde_json::Value {
        let text = std::fs::read_to_string(path)
            .unwrap_or_else(|e| panic!("{} is read: {e}", path.display()));
        serde_json::from_str(&text).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
    };

    let mut refused = BTreeSet::new();
    let table = json(&root.join("tests/json_text/payload_refusal.json"));
    for case in table["cases"].as_array().expect("the refusal cases") {
        constructors_of_descriptor(&case["type"], &mut refused);
    }

    let mut sized = BTreeSet::new();
    let table = json(&root.join("sce-build/tests/fixtures/value_type_sizes.json"));
    for row in table["sizes"].as_array().expect("the sizes") {
        let text = row["type"].as_str().expect("a row names its type");
        let ty = WrittenType::read(text).unwrap_or_else(|e| panic!("{text}: {e:?}"));
        // The row's own constructor alone: a list of numbers sizes a list.
        sized.insert(standing(&ty).0);
    }

    // The constructors the event schemas of each scenario's machine hold. A
    // standard statechart's schemas are the library's, and the fixtures state
    // each constructor without them.
    let fixtures = root.join("sce-build/tests/fixtures/static_datamodel");
    let mut scenarios: Vec<PathBuf> = std::fs::read_dir(fixtures.join("scenarios"))
        .expect("the scenarios directory")
        .map(|entry| entry.expect("an entry").path())
        .filter(|path| path.extension().is_some_and(|e| e == "json"))
        .collect();
    scenarios.sort();
    let mut carried: BTreeMap<String, BTreeSet<&'static str>> = BTreeMap::new();
    for scenario in &scenarios {
        let value = json(scenario);
        let machine = value["machine"]
            .as_str()
            .expect("a scenario names its machine");
        if machine.starts_with(sce_build::forge::stdlib::SCHEME) || carried.contains_key(machine) {
            continue;
        }
        let text = std::fs::read_to_string(fixtures.join(format!("{machine}.scxml")))
            .unwrap_or_else(|e| panic!("{machine}.scxml: {e}"));
        let document = roxmltree::Document::parse(&text).expect("a fixture is XML");
        let mut found = BTreeSet::new();
        for import in document.descendants().filter(|node| {
            node.has_tag_name((SCE_NS, "import")) && node.attribute("kind") == Some("event-schema")
        }) {
            let source = import.attribute("src").expect("an import names its file");
            if source.starts_with(sce_build::forge::stdlib::SCHEME) {
                continue;
            }
            let text = std::fs::read_to_string(fixtures.join(source))
                .unwrap_or_else(|e| panic!("{machine} imports {source}: {e}"));
            let schema = roxmltree::Document::parse(&text).expect("a schema is XML");
            for spelling in schema
                .descendants()
                .filter(|node| node.tag_name().name() == "data")
                .filter_map(|data| data.attribute((SCE_NS, "type")))
            {
                let ty = WrittenType::read(spelling)
                    .unwrap_or_else(|e| panic!("{source}: {spelling}: {e:?}"));
                constructors_of_type(&ty, &mut found);
            }
        }
        carried.insert(machine.to_string(), found);
    }

    let on_every_lane = |machine: &str| -> bool {
        let lowered_on = lowering().of(machine);
        engines().all(|engine| lowered_on.contains(engine))
    };

    let mut named = BTreeSet::new();
    for text in ONE_OF_EACH {
        let ty = WrittenType::read(text).unwrap_or_else(|e| panic!("{text}: {e:?}"));
        let (constructor, standing) = standing(&ty);
        assert!(
            named.insert(constructor),
            "{text} is a second type of {constructor}, and each constructor has one"
        );
        let in_refusals = refused.contains(constructor);
        let in_sizes = sized.contains(constructor);
        let in_scenario = || {
            carried
                .iter()
                .any(|(machine, found)| found.contains(constructor) && on_every_lane(machine))
        };
        match standing {
            Standing::EveryLane => {
                assert!(
                    in_refusals,
                    "{constructor}: no case of tests/json_text/payload_refusal.json reads one, \
                     so no runtime is held to what it refuses"
                );
                assert!(
                    in_sizes,
                    "{constructor}: sce-build/tests/fixtures/value_type_sizes.json states no \
                     size of one"
                );
                assert!(
                    in_scenario(),
                    "{constructor}: no scenario whose event schemas hold one is replayed on \
                     every lane"
                );
            }
            Standing::NotYet(decision) => assert!(
                !(in_refusals && in_sizes && in_scenario()),
                "{constructor} is refused, sized and replayed on every lane now, and the census \
                 still names {decision} for it: make it Standing::EveryLane"
            ),
        }
    }
    // What the tables and the schemas hold is among them, so a constructor
    // [`ONE_OF_EACH`] forgot is named by the first that writes it.
    for constructor in refused
        .iter()
        .chain(&sized)
        .chain(carried.values().flatten())
    {
        assert!(
            named.contains(constructor),
            "{constructor} is written in a table or a schema, and ONE_OF_EACH holds no type of it"
        );
    }
}

/// The C++ driver collects the machines of the scenarios itself, and not the
/// algorithms they call: a machine includes the header its own generation names and
/// does not generate it, so each algorithm a scenario's machine imports is registered
/// by hand in `tests/CMakeLists.txt`. One a machine imports and the list lacks is a
/// build that stops at the missing header, which two machines landed in unseen until a
/// hosted run read it. A machine the suite lists as not yet lowered on C++
/// (`NOT_YET_LOWERED` of `sce_add_static_scenario_suite`) is generated by no C++
/// driver, and nothing it imports is asked of it.
#[test]
fn every_algorithm_a_scenario_machine_imports_is_built_by_the_cpp_driver() {
    let root = repo_root();
    let fixtures = root.join("sce-build/tests/fixtures/static_datamodel");
    let cmake = std::fs::read_to_string(root.join("tests/CMakeLists.txt")).expect("tests/CMake");
    // A name the file spells alone, as a list's entry or as `algorithm_<name>.scxml`.
    let words: std::collections::HashSet<&str> = cmake
        .split(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
        .collect();
    // The machines each call of the suite lists after `NOT_YET_LOWERED`, read from
    // the lines that are no comment. A list misread is an empty one, which excuses
    // no machine, so the misreading fails below rather than passing.
    let code: String = cmake
        .lines()
        .filter(|line| !line.trim_start().starts_with('#'))
        .collect::<Vec<_>>()
        .join("\n");
    let pending: std::collections::HashSet<&str> = code
        .split("sce_add_static_scenario_suite(")
        .skip(1)
        .filter_map(|call| call.split(')').next())
        .filter_map(|call| call.split("NOT_YET_LOWERED").nth(1))
        .flat_map(str::split_whitespace)
        .collect();
    let mut checked = 0;
    for entry in std::fs::read_dir(fixtures.join("scenarios")).expect("the scenarios directory") {
        let scenario = entry.expect("an entry").path();
        if scenario.extension().is_none_or(|e| e != "json") {
            continue;
        }
        let value: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(&scenario).expect("a scenario"))
                .expect("a scenario is JSON");
        let machine = value["machine"]
            .as_str()
            .expect("a scenario names its machine");
        // A statechart of the standard library has no fixture to read imports from,
        // and a machine C++ does not lower yet is built by no C++ driver.
        if machine.starts_with(sce_build::forge::stdlib::SCHEME) || pending.contains(machine) {
            continue;
        }
        let text = std::fs::read_to_string(fixtures.join(format!("{machine}.scxml")))
            .unwrap_or_else(|_| panic!("{}: no fixture {machine}.scxml", scenario.display()));
        for line in text.lines().filter(|l| l.contains(r#"kind="algorithm""#)) {
            let Some(source) = line
                .split(r#"src=""#)
                .nth(1)
                .and_then(|rest| rest.split('"').next())
            else {
                continue;
            };
            // A library algorithm is built into the generated unit, not beside it.
            let Some(name) = source
                .strip_prefix("algorithm_")
                .and_then(|n| n.strip_suffix(".scxml"))
            else {
                continue;
            };
            checked += 1;
            assert!(
                words.contains(name) || words.contains(format!("algorithm_{name}").as_str()),
                "{machine} imports {source}, which tests/CMakeLists.txt does not build for \
                 the C++ driver: add `{name}` to the algorithms registered beside its siblings"
            );
        }
    }
    assert!(checked > 0, "no imported algorithm to judge");
}

/// The generated Kotlin machine extends the engine, so a variable held under the
/// author's bare name hides whatever the engine already calls by it: a variable
/// named `clock` was a machine that did not compile, in a document every other
/// backend built. The field is the machine's own under a prefixed name, a
/// published variable is read through a property of the author's spelling, and
/// a name the class already holds a property by is given none, while the
/// snapshot and the saved state carry it under the author's name all the same.
#[test]
fn a_kotlin_variable_does_not_meet_a_member_of_the_engine_it_extends() {
    let out_dir = tempdir().expect("tempdir");
    let (ok, out) = run(
        &[
            "generate",
            "-l",
            "kotlin",
            "-o",
            out_dir.path().to_str().expect("a path"),
        ],
        &doc(
            "sce-static",
            r#"<data id="clock" sce:type="uint32" expr="7" sce:direction="out"/>
    <data id="count" sce:type="uint32" expr="0" sce:direction="out"/>
    <data id="terminalState" sce:type="bool" expr="false"/>"#,
        ),
    );
    assert!(ok, "the machine generates:\n{out}");
    let generated: Vec<_> = std::fs::read_dir(out_dir.path())
        .expect("the output directory")
        .map(|entry| entry.expect("an entry").path())
        .filter(|path| path.extension().is_some_and(|e| e == "kt"))
        .collect();
    assert_eq!(generated.len(), 1, "one machine: {generated:?}");
    let source = std::fs::read_to_string(&generated[0]).expect("a generated machine");
    for field in [
        "    private var vClock: UInt",
        "    private var vCount: UInt",
        "    private var vTerminalState: Boolean",
    ] {
        assert!(
            source.contains(field),
            "`{field}` is the machine's own:\n{source}"
        );
    }
    assert!(
        source.contains("    val count: UInt get() = vCount"),
        "a published variable is read by the author's name:\n{source}"
    );
    // Indented as a member of the class: the snapshot's `Data` declares a `clock`
    // of its own, one level in, and that one is no member of the engine's subclass.
    for hidden in ["    val clock", "    var clock", "    private var clock"] {
        assert!(
            !source
                .lines()
                .any(|line| line.starts_with(hidden) && !line.starts_with("     ")),
            "the machine declares `{hidden}` over the engine's:\n{source}"
        );
    }
    assert!(
        source.contains("        val clock: UInt,") && source.contains("clock = vClock,"),
        "the snapshot carries the variable under the author's name:\n{source}"
    );
    assert!(
        source.contains("\"clock\" to SavedValues.of(vClock)"),
        "and so does a saved state:\n{source}"
    );
}

/// Every backend that reads a published variable through a function of the
/// author's spelling keeps that function from the members the generated types
/// already carry. A variable called `initial_state` was a Go policy that
/// declared `InitialState` twice, a Python policy whose `initial_state` was
/// silently the variable's and not the engine's (so the machine started from a
/// number), and a C++ machine whose `initialize` hid the engine's own; the
/// document generated in all three without a word.
#[test]
fn a_variable_does_not_meet_a_member_of_the_type_that_reads_it() {
    let data = r#"<data id="initial_state" sce:type="uint32" expr="2" sce:direction="out"/>
    <data id="accept_params" sce:type="uint32" expr="3" sce:direction="out"/>
    <data id="initialize" sce:type="uint32" expr="4" sce:direction="out"/>
    <data id="count" sce:type="uint32" expr="0" sce:direction="out"/>"#;
    let generate = |language: &str, extension: &str| -> String {
        let out_dir = tempdir().expect("tempdir");
        let (ok, out) = run(
            &[
                "generate",
                "-l",
                language,
                "-o",
                out_dir.path().to_str().expect("a path"),
            ],
            &doc("sce-static", data),
        );
        assert!(ok, "the machine generates in {language}:\n{out}");
        std::fs::read_dir(out_dir.path())
            .expect("the output directory")
            .map(|entry| entry.expect("an entry").path())
            .filter(|path| path.extension().is_some_and(|e| e == extension))
            .map(|path| std::fs::read_to_string(path).expect("a generated file"))
            .collect::<Vec<_>>()
            .join("\n")
    };
    let times = |source: &str, member: &str| source.matches(member).count();

    let go = generate("go", "go");
    for member in ["Policy) InitialState(", "Policy) AcceptParams("] {
        assert_eq!(
            times(&go, member),
            1,
            "`{member}` is declared once, by the policy:\n{go}"
        );
    }
    assert_eq!(
        times(&go, "Policy) Count("),
        1,
        "a free name is read:\n{go}"
    );

    let python = generate("python", "py");
    for member in ["    def initial_state(", "    def accept_params("] {
        assert_eq!(
            times(&python, member),
            1,
            "`{member}` is defined once, by the policy:\n{python}"
        );
    }
    assert_eq!(
        times(&python, "    def count("),
        1,
        "a free name is read:\n{python}"
    );

    let cpp = generate("cpp", "h");
    assert!(
        !cpp.contains("uint32_t initialize() const"),
        "a reader hides the engine's `initialize`:\n{cpp}"
    );
    assert!(
        cpp.contains("uint32_t count() const"),
        "a free name is read:\n{cpp}"
    );
}

// ── docs/adr/0213: a variable's names are not the generator's ───────────

/// How many variables one document of these tests declares.
const VARIABLES_A_DOCUMENT: usize = 64;

/// A machine that publishes one `uint32` variable for each of `ids` and
/// writes every one of them in its one transition.
fn machine_of_variables(ids: &[String]) -> String {
    let data: String = ids
        .iter()
        .map(|id| {
            format!(
                "    <data id=\"{id}\" sce:type=\"uint32\" expr=\"0\" sce:direction=\"out\"/>\n"
            )
        })
        .collect();
    let writes: String = ids
        .iter()
        .map(|id| format!("      <assign location=\"{id}\" expr=\"1\"/>\n"))
        .collect();
    format!(
        r##"<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" initial="s" datamodel="sce-static">
  <datamodel>
{data}  </datamodel>
  <state id="s">
    <transition event="go" type="internal">
{writes}    </transition>
  </state>
</scxml>
"##
    )
}

/// The names the generator of `language` gives the type that holds a machine's
/// variables (`sce_build::reader_names::machine_members`, read off its
/// templates and runtime), and one name built on each fixed half, as the ids a
/// document may declare. Left out are a spelling the grammar of a variable's
/// id refuses (a member that begins with `_` among them, a name SCXML keeps
/// for the system variables) and a reserved word of a language that spells
/// the name bare, the ECMAScript of the document the Interpreter runs among
/// them (`new`; refused for every backend where the document is read). Which
/// of them one
/// document may declare together is the rule of docs/adr/0213, D9
/// ([`documents_of_variables`], [`variables_the_folds_refuse`]).
fn generator_names_a_document_may_declare(language: Language) -> Vec<String> {
    let given = sce_build::reader_names::machine_members(language);
    given
        .names
        .iter()
        .cloned()
        .chain(given.prefixes.iter().map(|prefix| format!("{prefix}x")))
        .filter(|id| sce_build::scxml_identifier::is_variable_identifier(id))
        .filter(|id| {
            sce_build::reader_names::reserved_in(id, &sce_build::scxml_identifier::STATIC_DATA)
                .is_none()
        })
        .collect()
}

/// `ids` as the variables of as few documents as hold them all: each id once,
/// in the first document that has room for it and no variable the rule of
/// docs/adr/0213, D9 refuses it beside. The rule asked is the generator's own
/// (`sce_build::name_folds::Apart`), so no id is left out for a reason this
/// file gives: only an id the rule refuses alone is in no document.
fn documents_of_variables(ids: impl IntoIterator<Item = String>) -> Vec<Vec<String>> {
    use sce_build::name_folds::Apart;

    let mut seen = std::collections::BTreeSet::new();
    let mut documents: Vec<(Apart, Vec<String>)> = Vec::new();
    for id in ids {
        if !seen.insert(id.clone()) || Apart::default().take(&id).is_some() {
            continue;
        }
        let room = documents.iter_mut().position(|(apart, held)| {
            held.len() < VARIABLES_A_DOCUMENT && apart.take(&id).is_none()
        });
        match room {
            Some(at) => documents[at].1.push(id),
            None => {
                let mut apart = Apart::default();
                assert_eq!(apart.take(&id), None, "`{id}` is a name on its own");
                documents.push((apart, vec![id]));
            }
        }
    }
    documents.into_iter().map(|(_, held)| held).collect()
}

/// The ids of `ids` the rule of docs/adr/0213, D9 refuses, each with the
/// earlier id it is refused beside, or none for an id refused alone.
fn variables_the_folds_refuse(
    ids: impl IntoIterator<Item = String>,
) -> Vec<(String, Option<String>)> {
    let mut seen = std::collections::BTreeSet::new();
    let mut apart = sce_build::name_folds::Apart::default();
    ids.into_iter()
        .filter(|id| seen.insert(id.clone()))
        .filter_map(|id| apart.take(&id).map(|found| (id, found.other)))
        .collect()
}

/// Every file with `extension` that `generate -l <language>` writes for
/// `document`.
fn generated_sources(language: &str, extension: &str, document: &str) -> Vec<String> {
    let out_dir = tempdir().expect("tempdir");
    let (ok, out) = run(
        &[
            "generate",
            "-l",
            language,
            "-o",
            out_dir.path().to_str().expect("a path"),
        ],
        document,
    );
    assert!(
        ok,
        "the machine generates in {language}:\n{out}\n{document}"
    );
    std::fs::read_dir(out_dir.path())
        .expect("the output directory")
        .map(|entry| entry.expect("an entry").path())
        .filter(|path| path.extension().is_some_and(|e| e == extension))
        .map(|path| std::fs::read_to_string(path).expect("a generated file"))
        .collect()
}

/// What a document may name does not depend on the backend that generates it.
/// Every name any backend's generator gives the type that holds a machine's
/// variables is declared as a variable, and each backend passes the document:
/// none refuses a name for being its own, or another backend's. The names are
/// read off the generators, so a member one of them gains is asked by this
/// test without an edit to it. Turns red where a backend refuses a variable
/// for its name, or stops on one.
#[test]
fn every_backend_takes_a_variable_named_as_a_member_any_generator_gives() {
    let documents = documents_of_variables(
        Language::ALL
            .iter()
            .flat_map(|&language| generator_names_a_document_may_declare(language)),
    );
    for wanted in ["session_id", "actions", "initial_state"] {
        assert!(
            documents.iter().flatten().any(|id| id == wanted),
            "`{wanted}` is a member a generator gives: {documents:?}"
        );
    }
    for chunk in &documents {
        let document = machine_of_variables(chunk);
        for lang in emitting(ForgeKind::Statechart).map(|language| language.canonical_name()) {
            let (ok, out) = check_in(lang, &document, &[]);
            assert!(
                ok,
                "--lang {lang} takes variables named as the generators' members:\n{out}\n{document}"
            );
        }
    }
}

/// [`machine_of_variables`], each variable counted up where it is written, so
/// the Interpreter's lowering holds every write to its width through the
/// library.
fn machine_counting_variables(ids: &[String]) -> String {
    ids.iter().fold(machine_of_variables(ids), |document, id| {
        document.replace(
            &format!("<assign location=\"{id}\" expr=\"1\"/>"),
            &format!("<assign location=\"{id}\" expr=\"{id} + 1\"/>"),
        )
    })
}

/// Names the Interpreter's lowering, its library and its engine wrote in the
/// script's scope beside a document's variables, and refused or hid a variable
/// for, before docs/adr/0213, D11 gave each a `$`.
const NAMES_THE_INTERPRETER_ONCE_KEPT: [&str; 9] = [
    "SceStatic",
    "SceStaticInstalled",
    "SceTurn",
    "SceTurnInputs",
    "sceWrote",
    "sceOutcome",
    "sceLift",
    "sceAt0",
    "scePresent",
];

/// docs/adr/0213, D11: the Interpreter is no exception to what a document may
/// name. It holds a variable as a global of the script's scope under its id,
/// and what the lowering writes there beside the variables holds a `$`, which
/// no id does. Every name any backend's generator gives a machine, and every
/// name the lowering once kept, is declared as a variable and counted up: the
/// document lowers, the library is installed as `$SceStatic` by a `<data>`
/// whose id is none of the variables, and each write calls the library by that
/// name and reads the variable by its own. Turns red where the lowering refuses
/// a variable for its name, installs the library under a name a variable can
/// take, or gives the installing `<data>` a variable's id.
#[test]
fn the_interpreter_takes_a_variable_named_as_anything_a_generator_or_its_lowering_names() {
    let documents = documents_of_variables(
        NAMES_THE_INTERPRETER_ONCE_KEPT
            .iter()
            .map(|name| (*name).to_string())
            .chain(
                Language::ALL
                    .iter()
                    .flat_map(|&language| generator_names_a_document_may_declare(language)),
            ),
    );
    for wanted in NAMES_THE_INTERPRETER_ONCE_KEPT {
        assert!(
            documents.iter().flatten().any(|id| id == wanted),
            "`{wanted}` is a name a document may declare: {documents:?}"
        );
    }
    for chunk in &documents {
        let document = machine_counting_variables(chunk);
        let (ok, lowered) = run(&["lower"], &document);
        assert!(
            ok,
            "the Interpreter takes variables named as the generators' members and as its \
             lowering's names:\n{lowered}\n{document}"
        );
        assert!(
            lowered.contains("globalThis.$SceStatic = "),
            "the library is installed under a name no id is:\n{lowered}"
        );
        let ids: Vec<&str> = lowered
            .split("<data id=\"")
            .skip(1)
            .filter_map(|rest| rest.split('"').next())
            .collect();
        let (installer, variables) = ids.split_first().expect("the installing <data>");
        assert!(
            variables.iter().eq(chunk.iter()),
            "the variables keep their ids, behind the <data> that installs the library: \
             {ids:?}\n{chunk:?}"
        );
        assert!(
            !chunk.iter().any(|id| id == installer),
            "the installing <data> takes no variable's id: `{installer}`"
        );
        for id in chunk {
            let write = format!("<assign location=\"{id}\" expr=\"$SceStatic.U32.add({id}, 1)\"/>");
            assert!(
                lowered.contains(&write),
                "`{id}` is written through the library and read by its own name:\n{lowered}"
            );
        }
    }
}

/// docs/adr/0213, D9: which two variables one document may declare does not
/// depend on the backend either. The generators' members, taken over every
/// backend, hold the same name in more than one convention (`session_id`,
/// `sessionId`, `SessionID`); each one the rule refuses is declared after the
/// name it is refused beside, and the document is refused under one code, on
/// the later declaration, with both names said, by `check` alone and by every
/// backend. Turns red where a backend that tells the two apart (C++ reads a
/// variable by its author's spelling) takes the document, or where one that
/// does not refuses it in words of its own.
#[test]
fn every_backend_refuses_the_same_two_variables_for_their_folds() {
    let mut refused = variables_the_folds_refuse(
        Language::ALL
            .iter()
            .flat_map(|&language| generator_names_a_document_may_declare(language)),
    );
    assert!(
        refused.iter().any(|(_, beside)| beside.is_some()),
        "the generators give one name in two conventions: {refused:?}"
    );
    // The pair the rule is named for. No variable is refused alone: its id
    // begins with a letter, so every fold of it is a name.
    refused.push(("count_max".to_string(), Some("countMax".to_string())));
    for (id, beside) in &refused {
        // The later declaration is the last `<data>`: line 5, or line 6 after
        // the id it is refused beside.
        let (ids, line) = match beside {
            Some(beside) => (vec![beside.clone(), id.clone()], 6),
            None => (vec![id.clone()], 5),
        };
        let document = machine_of_variables(&ids);
        let mut outputs = vec![("check".to_string(), run(&["check"], &document).1)];
        for lang in emitting(ForgeKind::Statechart).map(|language| language.canonical_name()) {
            outputs.push((format!("check -l {lang}"), check_in(lang, &document, &[]).1));
        }
        for (asked, out) in &outputs {
            assert_refused_at(out, "validation/folded-code-identifier", line);
            let record = out
                .lines()
                .find(|l| l.contains("\"code\":\"validation/folded-code-identifier\""))
                .expect("asserted above");
            let fix = format!(
                "\"fix\":{{\"kind\":\"rename_duplicate\",\"what\":\"variable\",\"id\":\"{id}\"}}"
            );
            assert!(
                record.contains(&fix),
                "{asked}: the repair renames `{id}`:\n{record}"
            );
            if let Some(beside) = beside {
                assert!(
                    record.contains(&format!("variable '{id}' and variable '{beside}'")),
                    "{asked}: both names are said:\n{record}"
                );
            }
        }
    }
}

/// docs/adr/0213, D11: a name that begins with `_` is SCXML's, for the system
/// variables of a session, and a static document declares no variable under
/// one: the five the specification names, the two the script engine keeps
/// beside them, and any other. The answer is the document's and not a
/// backend's: `check` alone, `check` for every backend and the Interpreter's
/// lowering refuse it under one code on the variable's own line. Turns red
/// where a backend, or the lowering, takes such a variable.
#[test]
fn a_variable_named_as_the_system_names_is_refused_the_same_for_every_backend() {
    for id in [
        "_event",
        "_sessionid",
        "_name",
        "_ioprocessors",
        "_x",
        "__eventData",
        "_queueErrorEvent",
        "_count",
        "_",
    ] {
        let document = machine_of_variables(&[id.to_string()]);
        let mut outputs = vec![
            ("check".to_string(), run(&["check"], &document)),
            ("lower".to_string(), run(&["lower"], &document)),
        ];
        for lang in emitting(ForgeKind::Statechart).map(|language| language.canonical_name()) {
            outputs.push((format!("check -l {lang}"), check_in(lang, &document, &[])));
        }
        for (asked, (ok, out)) in &outputs {
            assert!(!ok, "{asked} takes a variable named `{id}`:\n{out}");
            assert_refused_at(out, "validation/malformed-code-identifier", 5);
            assert!(
                out.contains(&format!("'{id}' is not a valid variable identifier")),
                "{asked}: the variable's own rule is the one said:\n{out}"
            );
        }
    }
    // The same spelling is a script engine's own name under a script data
    // model, where the id is W3C's.
    let (_, out) = run(
        &["check"],
        &doc("ecmascript", r#"<data id="_private" expr="0"/>"#),
    );
    assert!(
        !out.contains("validation/malformed-code-identifier"),
        "a script data model's id is not this rule's:\n{out}"
    );
}

/// docs/adr/0213, D11: the Interpreter is a lane a document runs on, and the
/// ECMAScript document it runs holds a variable under its id as written, so
/// a word ECMAScript reserves is a name no variable takes, as a word a
/// backend reserves is none. The answer is the document's: `check` alone,
/// `check` for every backend and the Interpreter's lowering refuse it under
/// one code on the variable's own line, naming the language. Turns red where
/// the reserved words are asked of the seven backends alone.
#[test]
fn a_variable_named_as_a_word_ecmascript_reserves_is_refused_the_same_for_every_backend() {
    for id in [
        "function",
        "instanceof",
        "new",
        "debugger",
        "arguments",
        "undefined",
        "NaN",
        "Infinity",
    ] {
        let document = machine_of_variables(&[id.to_string()]);
        let mut outputs = vec![
            ("check".to_string(), run(&["check"], &document)),
            ("lower".to_string(), run(&["lower"], &document)),
        ];
        for lang in emitting(ForgeKind::Statechart).map(|language| language.canonical_name()) {
            outputs.push((format!("check -l {lang}"), check_in(lang, &document, &[])));
        }
        for (asked, (ok, out)) in &outputs {
            assert!(!ok, "{asked} takes a variable named `{id}`:\n{out}");
            assert_refused_at(out, "validation/reserved-code-identifier", 5);
            assert!(
                out.contains(&format!("'{id}' is a reserved word in ecmascript")),
                "{asked}: the language that reserves it is the one said:\n{out}"
            );
        }
    }
    // An object of the language a script can write over is no reserved word.
    let (_, out) = run(&["check"], &machine_of_variables(&["Math".to_string()]));
    assert!(
        !out.contains("validation/reserved-code-identifier"),
        "`Math` is a name a variable may take:\n{out}"
    );
    // Under a script data model the id is the script engine's own matter.
    let (_, out) = run(
        &["check"],
        &doc("ecmascript", r#"<data id="function" expr="0"/>"#),
    );
    assert!(
        !out.contains("validation/reserved-code-identifier"),
        "a script data model's id is not this rule's:\n{out}"
    );
}

/// The rule is the static data model's: under a script data model a
/// `<data id>` is a name of the script engine's, which tells `countMax` from
/// `count_max`. Turns red where the rule is asked of every `<data id>`.
#[test]
fn two_ids_a_fold_spells_alike_are_two_variables_of_a_script_data_model() {
    let (_, out) = run(
        &["check"],
        &doc(
            "ecmascript",
            "<data id=\"countMax\" expr=\"0\"/>\n    <data id=\"count_max\" expr=\"0\"/>",
        ),
    );
    assert!(
        !out.contains("validation/folded-code-identifier"),
        "a script engine's names are told apart as written:\n{out}"
    );
}

/// The structs and the `impl` blocks of generated Rust, read off its syntax
/// tree: for each type by name, how many times each field and each function
/// is declared. A struct that names a field twice parses, and so does a type
/// that declares a function in two blocks, which is what is counted.
#[derive(Default)]
struct RustMembers {
    fields: std::collections::BTreeMap<String, std::collections::BTreeMap<String, usize>>,
    functions: std::collections::BTreeMap<String, std::collections::BTreeMap<String, usize>>,
}

impl<'ast> syn::visit::Visit<'ast> for RustMembers {
    fn visit_item_struct(&mut self, item: &'ast syn::ItemStruct) {
        let held = self.fields.entry(item.ident.to_string()).or_default();
        for field in &item.fields {
            if let Some(name) = &field.ident {
                *held.entry(name.to_string()).or_default() += 1;
            }
        }
        syn::visit::visit_item_struct(self, item);
    }
    fn visit_item_impl(&mut self, item: &'ast syn::ItemImpl) {
        let of = match item.self_ty.as_ref() {
            syn::Type::Path(path) => path.path.segments.last().map(|last| last.ident.to_string()),
            _ => None,
        };
        if let Some(of) = of {
            let held = self.functions.entry(of).or_default();
            for member in &item.items {
                if let syn::ImplItem::Fn(function) = member {
                    *held.entry(function.sig.ident.to_string()).or_default() += 1;
                }
            }
        }
        syn::visit::visit_item_impl(self, item);
    }
}

impl RustMembers {
    /// What the Rust machine generated for `document` declares.
    fn of(document: &str) -> RustMembers {
        let mut members = RustMembers::default();
        for source in generated_sources("rust", "rs", document) {
            let tree = syn::parse_file(&source).expect("the generated machine parses as Rust");
            syn::visit::Visit::visit_file(&mut members, &tree);
        }
        members
    }

    /// The policy: the one struct named `…Policy` that holds the session's
    /// own id.
    fn policy(&self) -> &str {
        let mut policies = self
            .fields
            .iter()
            .filter(|(name, fields)| name.ends_with("Policy") && fields.contains_key("session_id"))
            .map(|(name, _)| name.as_str());
        let policy = policies.next().expect("the machine declares its policy");
        assert_eq!(policies.next(), None, "one policy holds the session's id");
        policy
    }
}

/// The variables of a Rust machine share no name with the members the
/// generator gives its policy. Each document declares a run of the names the
/// generator gives (read off its templates and runtime, so a member it gains
/// is asked here), and is generated beside a twin that declares as many
/// variables under names nothing else has. The policy of the one is the policy
/// of the other with the twin's names replaced: every field and function the
/// generator gives is declared as many times, every variable adds one field,
/// and a published variable adds one function, its reader, unless the policy
/// has a function of that name already. A name declared twice in one type is
/// what the claim reported (`session_id`, two fields).
///
/// Turns red where a variable's field is spelled as the variable is named, and
/// where a reader is given a name the policy's templates or the runtime trait
/// declare.
#[test]
fn a_rust_policy_declares_each_member_once_whatever_the_variables_are_named() {
    use sce_build::reader_names::Case;
    use std::collections::BTreeMap;

    let documents = documents_of_variables(generator_names_a_document_may_declare(Language::Rust));
    for wanted in ["session_id", "actions", "build", "initial_state"] {
        assert!(
            documents.iter().flatten().any(|id| id == wanted),
            "`{wanted}` is a member the generator gives a Rust policy: {documents:?}"
        );
    }
    // A function the policy has, or one of the shape the generator builds
    // beside its templates, is no reader's name.
    let policy_has = |name: &str| {
        name.starts_with("sce_") || sce_build::reader_names::rust_policy_methods().covers(name, "")
    };
    let mut readers = 0usize;
    for chunk in &documents {
        // Fixed-width names of letters alone: none is the start of another,
        // and each folds to itself.
        let twins: Vec<String> = (0..chunk.len())
            .map(|at| {
                let letter = |n: usize| char::from(b'a' + (n % 26) as u8);
                format!("zq{}{}", letter(at / 26), letter(at))
            })
            .collect();
        let named = RustMembers::of(&machine_of_variables(chunk));
        let twin = RustMembers::of(&machine_of_variables(&twins));
        let policy = twin.policy().to_string();
        assert_eq!(named.policy(), policy, "both documents are one machine");
        // A name of the twin's policy, as the other document spells it.
        let renamed = |name: &str| {
            twins
                .iter()
                .zip(chunk)
                .fold(name.to_string(), |name, (from, id)| {
                    name.replace(from.as_str(), &Case::Snake.spell(id))
                })
        };

        let mut fields = BTreeMap::new();
        for (name, times) in &twin.fields[&policy] {
            assert_eq!(*times, 1, "the twin's policy declares `{name}` once");
            assert!(
                fields.insert(renamed(name), 1usize).is_none(),
                "a variable's field is a field the generator gives the policy: `{}`",
                renamed(name)
            );
        }
        assert_eq!(
            named.fields[&policy], fields,
            "the policy's fields, for the variables {chunk:?}"
        );
        for id in chunk {
            let field = format!("v_{}", Case::Snake.spell(id));
            assert_eq!(
                named.fields[&policy].get(&field),
                Some(&1),
                "the variable `{id}` is held in `{field}`"
            );
        }

        let mut functions = BTreeMap::new();
        for (name, times) in &twin.functions[&policy] {
            let spelled = renamed(name);
            if twins.contains(name) {
                if policy_has(&spelled) {
                    continue;
                }
                readers += 1;
            }
            assert!(
                functions.insert(spelled.clone(), *times).is_none(),
                "a variable's reader is a function the generator gives the policy: `{spelled}`"
            );
        }
        assert_eq!(
            named.functions[&policy], functions,
            "the policy's functions, for the variables {chunk:?}"
        );
    }
    assert!(
        readers > 0,
        "a variable named as a field of the policy is read by its name"
    );

    // The claim's document: the policy holds the session's id and the
    // variable of that name, and reads the variable where a host asked.
    let claimed = RustMembers::of(
        &std::fs::read_to_string(
            repo_root()
                .join("sce-build/tests/fixtures/static_datamodel/static_session_named.scxml"),
        )
        .expect("the fixture"),
    );
    let policy = claimed.policy().to_string();
    for (field, of) in [
        ("session_id", "the session"),
        ("v_session_id", "the variable"),
    ] {
        assert_eq!(
            claimed.fields[&policy].get(field),
            Some(&1),
            "the policy holds the id of {of} in `{field}`"
        );
    }
    assert_eq!(
        claimed.functions[&policy].get("session_id"),
        Some(&1),
        "a host reads the variable through `session_id()`"
    );
}

/// A Rust machine writes a location only to the member of its variable. Two
/// variables named as fields the policy has of its own (`session_id`,
/// `actions`) are written by a `<send idlocation>` and by an `<assign>`, beside
/// a twin whose variables are named for nothing: the machine writes the
/// policy's own two fields exactly as often as the twin does, and each
/// variable's member as often as the twin writes its. The arms that wrote
/// `self.<snake_case location>` for a machine with neither a script engine nor
/// a lowered statement are gone with nothing to reach them (docs/adr/0213).
///
/// Turns red where a write to a location is spelled as the location is named.
#[test]
fn a_rust_machine_writes_a_location_only_to_the_member_of_its_variable() {
    let machine = |held: &str, counted: &str| {
        format!(
            r##"<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" initial="s" datamodel="sce-static">
  <datamodel>
    <data id="{held}" sce:type="string" sce:capacity="32" expr="''"/>
    <data id="{counted}" sce:type="uint32" expr="0"/>
  </datamodel>
  <state id="s">
    <onentry><send idlocation="{held}" event="e" delay="1s"/></onentry>
    <transition event="go" type="internal">
      <assign location="{counted}" expr="1"/>
    </transition>
  </state>
  <final id="done"/>
</scxml>
"##
        )
    };
    let named = generated_sources("rust", "rs", &machine("session_id", "actions")).join("\n");
    let twin = generated_sources("rust", "rs", &machine("zqa", "zqb")).join("\n");
    let writes = |source: &str, place: &str| source.matches(&format!("self.{place} = ")).count();
    for (id, twin_id) in [("session_id", "zqa"), ("actions", "zqb")] {
        assert_eq!(
            writes(&named, id),
            writes(&twin, id),
            "the policy's own `{id}` is written as often as in a machine with no variable of the \
             name:\n{named}"
        );
        assert_eq!(
            writes(&named, &format!("v_{id}")),
            writes(&twin, &format!("v_{twin_id}")),
            "the variable `{id}` is written through its member as the twin's is:\n{named}"
        );
        assert!(
            named.contains(&format!("self.v_{id}")),
            "the variable `{id}` is held in `v_{id}`:\n{named}"
        );
    }
    assert!(
        writes(&named, "v_actions") > 0,
        "the <assign> writes the variable's member:\n{named}"
    );
}

/// docs/adr/0213: what a C11 machine holds for an `<invoke>` is named with the
/// invoke's id last. Four invokes stand in one state, their ids one id and
/// that id with a word the generator writes about a child behind it (`kid`,
/// `kid_active`, `kid_invoke_id`, `kid_directory`), and the machine's struct
/// declares each member of each once. With the word behind the id,
/// `child_kid_active` was the flag of `kid` and the slot of `kid_active`.
///
/// Turns red where a member held for an invoke is named with more behind the
/// invoke's id.
#[test]
fn a_c11_machine_holds_invokes_whose_ids_differ_by_a_word_the_generator_writes() {
    let ids = ["kid", "kid_active", "kid_invoke_id", "kid_directory"];
    let invokes: String = ids
        .iter()
        .map(|id| {
            format!(
                r#"<invoke type="scxml" id="{id}"><content><scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" version="1.0" initial="k" datamodel="sce-static"><state id="k"><transition event="end" target="over"/></state><final id="over"/></scxml></content></invoke>"#
            )
        })
        .collect();
    let document = format!(
        r##"<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" version="1.0" initial="s" datamodel="sce-static">
  <state id="s">{invokes}</state>
  <final id="done"/>
</scxml>
"##
    );
    let header = generated_sources("c11", "h", &document).join("\n");
    // The lines that declare `member`: a declaration ends in the member's
    // name, or in the bound of its array.
    let declared = |member: &str| {
        header
            .lines()
            .filter_map(|line| line.trim().strip_suffix(';'))
            .map(|declaration| declaration.split('[').next().unwrap_or(declaration))
            .filter(|declaration| declaration.ends_with(&format!(" {member}")))
            .count()
    };
    for id in ids {
        for held in [
            "child_",
            "active_child_",
            "invoke_id_of_child_",
            "invoke_starts_",
        ] {
            let member = format!("{held}{id}");
            assert_eq!(
                declared(&member),
                1,
                "`{member}` is declared once for `<invoke id=\"{id}\">`:\n{header}"
            );
        }
    }
}

/// docs/adr/0213, D7: a variable spelled as the member another is held in has
/// no reader on a backend where the two would be one name. `v_gauge` is where
/// C++ and Python hold `gauge`, and its camelCase, `vGauge`, where Kotlin and
/// Swift do: beside `gauge` the Kotlin and Swift machines declared the
/// property twice and the Python policy's attribute hid its method. Rust reads
/// it, a function being no field.
#[test]
fn a_variable_spelled_as_another_variables_member_is_read_only_where_they_are_apart() {
    let document = machine_of_variables(&["gauge".to_string(), "v_gauge".to_string()]);
    let generated = |language: &str, extension: &str| -> String {
        generated_sources(language, extension, &document).join("\n")
    };
    for (language, extension, read, withheld) in [
        // The whole head of a reader: the snapshot's data and the values a
        // parent hands hold a property of each variable under these names.
        (
            "kotlin",
            "kt",
            "val gauge: UInt get()",
            "val vGauge: UInt get()",
        ),
        (
            "swift",
            "swift",
            "public var gauge: UInt32 {",
            "public var vGauge: UInt32 {",
        ),
        (
            "python",
            "py",
            "    def gauge(self)",
            "    def v_gauge(self)",
        ),
        (
            "cpp",
            "h",
            "uint32_t gauge() const",
            "uint32_t v_gauge() const",
        ),
    ] {
        let source = generated(language, extension);
        assert!(
            source.contains(read),
            "{language}: `gauge` is read through `{read}`:\n{source}"
        );
        assert!(
            !source.contains(withheld),
            "{language}: `{withheld}` would be the member `gauge` is held in:\n{source}"
        );
    }
    let rust = generated("rust", "rs");
    for reader in ["pub fn gauge(&self)", "pub fn v_gauge(&self)"] {
        assert!(
            rust.contains(reader),
            "rust: a function meets no field, so `{reader}` is written:\n{rust}"
        );
    }
}
