// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! Every parameter of an algorithm of a list, a map, a set, a text or a byte
//! string states the most its argument holds (docs/adr/0169, D2.4), in the
//! outermost bracket of its type: `list<T>[N]`, `map<K, V>[N]`, `set<K>[N]`,
//! `string[N]`, `bytes[N]`, seen through every `optional<...>`. The parameter
//! stays a view of its argument, so the type it is passed as states no bound;
//! the bound is the precondition of every call, which a call from a document is
//! held to as a value's bound is held to a place's, and the range analysis
//! reads `len` of the parameter as at most it.
//!
//! A call from an algorithm is judged where the body is typed, on every backend
//! that generates it (`compile_forge_file`), and a statechart's call where the
//! statechart is parsed (`SCXMLParser::parse_file`), each from documents
//! written beside each other in a directory of their own.

use std::path::{Path, PathBuf};

use sce_build::forge::diagnostic::{DiagnosticCode, ToDiagnostics};
use sce_build::forge::error::{ForgeError, Located};
use sce_build::forge::model::{ForgeDocument, ParsedForge};
use sce_build::forge::parser::parse_forge_with_imports;
use sce_build::generator::{GeneratedOutput, Language};
use sce_build::parser::SCXMLParser;
use sce_build::{DocumentLabel, ForgeCompileOptions};
use tempfile::tempdir;

const LABEL: DocumentLabel<'static> = DocumentLabel {
    identifier: "probe",
    diagnostic_label: "probe.scxml",
};

/// An algorithm `name` whose root holds `declarations`, whose signature holds
/// `signature` and whose body holds `body`.
fn algorithm(name: &str, declarations: &str, signature: &str, body: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="algorithm" name="{name}">
{declarations}
  <sce:signature>
{signature}
  </sce:signature>
  <sce:body>
{body}
  </sce:body>
</scxml>
"#
    )
}

/// The code of a refusal, and its text.
fn refusal_of(err: &Located<ForgeError>) -> (DiagnosticCode, String) {
    (err.error.to_diagnostics()[0].code, err.error.to_string())
}

/// `documents` written into a directory of their own, and the path of the
/// last of them.
fn written(documents: &[(&str, String)]) -> (tempfile::TempDir, PathBuf) {
    let dir = tempdir().expect("tempdir");
    for (name, text) in documents {
        std::fs::write(dir.path().join(name), text).unwrap_or_else(|e| panic!("write {name}: {e}"));
    }
    let last = documents.last().expect("a document").0;
    let path = dir.path().join(last);
    (dir, path)
}

/// What `language` generates for the document at `path`.
fn generated(path: &Path, language: Language) -> Result<GeneratedOutput, Located<ForgeError>> {
    let options = ForgeCompileOptions {
        go_module_prefix: Some("example.com/generated".to_string()),
        ..ForgeCompileOptions::default()
    };
    sce_build::compile_forge_file(path, language, &[], &options)
}

/// A list, a set and an optional text parameter hold the bound each states
/// beside a type that states none, and a map's bound is read as a list's.
/// Red without the parameter's reading of a collection's bound: a list
/// parameter that wrote one was refused as no place a call reads.
#[test]
fn a_collection_parameter_holds_the_bound_it_states_beside_a_view() {
    let text = algorithm(
        "probe",
        "",
        r#"    <sce:param name="xs" type="list&lt;uint8&gt;[4]"/>
    <sce:param name="keys" type="set&lt;uint16&gt;[2]"/>
    <sce:param name="label" type="optional&lt;string[8]&gt;"/>
    <sce:param name="m" type="map&lt;uint32, uint64&gt;[8]"/>
    <sce:return type="uint32"/>"#,
        r#"    <sce:return expr="len(xs)"/>"#,
    );
    let parsed: ParsedForge = parse_forge_with_imports(&text, LABEL)
        .unwrap_or_else(|e| panic!("the algorithm parses: {e:?}"))
        .expect("a forge document");
    let ForgeDocument::Algorithm(model) = &parsed.document else {
        panic!("an algorithm, got {:?}", parsed.document.kind());
    };
    let read: Vec<(String, Option<u32>)> = model
        .signature
        .params
        .iter()
        .map(|param| {
            (
                param.name.clone(),
                param.bound.as_ref().map(|bound| bound.max),
            )
        })
        .collect();
    let expected: Vec<(String, Option<u32>)> = [
        ("xs", Some(4)),
        ("keys", Some(2)),
        ("label", Some(8)),
        ("m", Some(8)),
    ]
    .into_iter()
    .map(|(name, bound)| (name.to_string(), bound))
    .collect();
    assert_eq!(read, expected);
    let xs = &model.signature.params[0];
    assert_eq!(xs.sce_type.to_string(), "list<uint8>");
    assert_eq!(xs.written_type().to_string(), "list<uint8>[4]");
}

/// An algorithm `probe_count` that answers the length of the list of
/// `uint16` it takes, of at most `most` elements.
fn count(most: u32) -> String {
    algorithm(
        "probe_count",
        "",
        &format!(
            r#"    <sce:param name="xs" type="list&lt;uint16&gt;[{most}]"/>
    <sce:return type="uint32"/>"#
        ),
        r#"    <sce:return expr="len(xs)"/>"#,
    )
}

/// An algorithm `probe_caller` that imports `probe_count` as `Count` and
/// hands it its local `held`, a list of at most `held` elements, in `call`.
fn caller(held: u32, call: &str) -> String {
    algorithm(
        "probe_caller",
        r#"  <sce:import kind="algorithm" src="probe_count.scxml" as="Count"/>"#,
        r#"    <sce:return type="uint32"/>"#,
        &format!(
            r#"    <sce:var name="held" type="list&lt;uint16&gt;[{held}]"/>
{call}"#
        ),
    )
}

/// The call in an expression and as a `<sce:call>` statement.
const CALLS: [&str; 2] = [
    r#"    <sce:return expr="Count(held)"/>"#,
    r#"    <sce:call target="Count" args="held"/>
    <sce:return expr="0"/>"#,
];

/// A list of at most the bound its parameter states is lent, in both forms of
/// the call; one that may hold more is refused where the call is judged,
/// naming both bounds. Red without `judge_held_bound` in
/// `judge_list_argument` (`sce-build/src/forge/expr.rs`): the list is held
/// to its element alone and lent whatever its bound.
#[test]
fn a_list_lent_to_a_parameter_is_held_to_the_bound_it_states() {
    for call in CALLS {
        for held in [2, 4] {
            let (_dir, path) = written(&[
                ("probe_count.scxml", count(4)),
                ("probe_caller.scxml", caller(held, call)),
            ]);
            generated(&path, Language::Rust)
                .unwrap_or_else(|e| panic!("a list of at most {held} is lent: {e}\n{call}"));
        }
        let (_dir, path) = written(&[
            ("probe_count.scxml", count(4)),
            ("probe_caller.scxml", caller(8, call)),
        ]);
        let err = generated(&path, Language::Rust).expect_err("a list of at most 8 is refused");
        let (code, why) = refusal_of(&err);
        assert!(
            matches!(code, DiagnosticCode::ExpressionTypeMismatch),
            "{code:?}: {why}\n{call}"
        );
        assert!(
            why.contains("at most 4 elements, the most the parameter of `Count` takes"),
            "{why}"
        );
        assert!(
            why.contains("whose place holds at most 8 elements"),
            "{why}"
        );
    }
}

/// The range analysis reads `len` of a list parameter as at most the bound it
/// states: a length of at most 255 fits a `uint8`, so the store is proven
/// safe, and one of at most 256 is an operation that can fail, which an
/// algorithm that declares no `may-fail` is refused for. Red without the
/// bound beside the list parameter's type (`AlgorithmParam::written_type`,
/// read by `int_ranges::judge_algorithm`).
#[test]
fn the_length_of_a_list_parameter_is_at_most_the_bound_it_states() {
    let narrow = |most: u32| {
        algorithm(
            "probe_narrow",
            "",
            &format!(
                r#"    <sce:param name="xs" type="list&lt;uint16&gt;[{most}]"/>
    <sce:return type="uint8"/>"#
            ),
            r#"    <sce:var name="n" type="uint8" init="len(xs)"/>
    <sce:return expr="n"/>"#,
        )
    };
    let (_dir, path) = written(&[("probe_narrow.scxml", narrow(255))]);
    generated(&path, Language::Rust)
        .unwrap_or_else(|e| panic!("len(xs) is at most 255 and fits a uint8: {e}"));
    let (_dir, path) = written(&[("probe_narrow.scxml", narrow(256))]);
    let err = generated(&path, Language::Rust).expect_err("len(xs) may be 256");
    let (code, why) = refusal_of(&err);
    assert!(
        matches!(code, DiagnosticCode::AlgorithmUndeclaredIntegerFailure),
        "{code:?}: {why}"
    );
}

/// A statechart that imports `probe_count` and hands it `xs`, a variable of
/// at most `held` elements.
fn statechart(held: u32) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" datamodel="sce-static" name="probe" initial="idle">
  <sce:import kind="algorithm" src="probe_count.scxml" as="Count"/>
  <datamodel>
    <data id="xs" sce:type="list&lt;uint16&gt;[{held}]"/>
    <data id="out" sce:type="uint32" expr="0"/>
  </datamodel>
  <state id="idle">
    <transition event="go"><assign location="out" expr="Count(xs)"/></transition>
  </state>
</scxml>
"#
    )
}

/// A statechart lends a list variable that holds at most the bound the
/// parameter states, and is refused one that may hold more where it is
/// parsed, naming both bounds. Red without `StaticScope::state_arg_within`
/// (`sce-build/src/forge/type_ctx.rs`): the variable is lent whatever its
/// bound.
#[test]
fn a_statechart_lends_a_list_held_to_the_bound_its_parameter_states() {
    let (_dir, path) = written(&[
        ("probe_count.scxml", count(4)),
        ("probe.scxml", statechart(4)),
    ]);
    SCXMLParser::new()
        .parse_file(&path.to_string_lossy())
        .unwrap_or_else(|e| panic!("a variable of at most 4 is lent: {e}"));
    let (_dir, path) = written(&[
        ("probe_count.scxml", count(4)),
        ("probe.scxml", statechart(8)),
    ]);
    let err = SCXMLParser::new()
        .parse_file(&path.to_string_lossy())
        .expect_err("a variable of at most 8 is refused");
    let (code, why) = refusal_of(&err);
    assert!(
        matches!(code, DiagnosticCode::ExpressionUnsupportedConstruct),
        "{code:?}: {why}"
    );
    assert!(
        why.contains("`xs` holds at most 8 elements, and the algorithm takes at most 4"),
        "{why}"
    );
}
