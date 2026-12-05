// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A parameter of an algorithm states the bound of the text or byte string it
//! takes (docs/adr/0192, D3): `<sce:param name="data" type="bytes[256]"/>`
//! takes an argument of at most 256 bytes, each call is held to it where the
//! call is judged, and the range analysis reads `len(data)` as at most 256. A
//! parameter that states no bound takes an argument of any bound, and either
//! way the parameter is a view of its argument (SCE_FORGE.md §4.12).
//!
//! A call is judged on every backend that generates algorithms before any
//! renders the body (`compile_forge_file`), a statechart's call where the
//! statechart is parsed (`SCXMLParser::parse_file`), and an algorithm handed
//! to a generic where the importer's imports are read
//! (`check_once::check_imports`), each from documents written beside each other
//! in a directory of their own.

use std::path::{Path, PathBuf};

use sce_build::forge::check_once::check_imports;
use sce_build::forge::codegen_matrix::emitting;
use sce_build::forge::diagnostic::{DiagnosticCode, ToDiagnostics};
use sce_build::forge::error::{ForgeError, Located};
use sce_build::forge::model::{ForgeDocument, ForgeKind, ParsedForge};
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

/// `documents` written into `dir`, each under its file name.
fn write_all(dir: &Path, documents: &[(&str, String)]) {
    for (name, text) in documents {
        std::fs::write(dir.join(name), text).unwrap_or_else(|e| panic!("write {name}: {e}"));
    }
}

/// What `language` generates for the document at `path`. Go is handed the
/// module path its imports are under, which every other backend ignores.
fn generated(path: &Path, language: Language) -> Result<GeneratedOutput, Located<ForgeError>> {
    let options = ForgeCompileOptions {
        go_module_prefix: Some("example.com/generated".to_string()),
        ..ForgeCompileOptions::default()
    };
    sce_build::compile_forge_file(path, language, &[], &options)
}

/// The refusal `language` gives the document at `path`.
fn refused_on(path: &Path, language: Language) -> (DiagnosticCode, String) {
    match generated(path, language) {
        Ok(_) => panic!("{language:?} generated {}", path.display()),
        Err(refusal) => refusal_of(&refusal),
    }
}

/// A bound written on a parameter is the most its argument holds; the type the
/// parameter is passed as states none, so a parameter is a view of its argument
/// whether it states a bound or not.
#[test]
fn a_parameter_is_a_view_whether_or_not_it_states_a_bound() {
    let text = algorithm(
        "probe",
        "",
        r#"    <sce:param name="free" type="string"/>
    <sce:param name="name" type="string[8]"/>
    <sce:param name="data" type="bytes[16]"/>
    <sce:return type="uint32"/>"#,
        r#"    <sce:return expr="len(data)"/>"#,
    );
    let parsed: ParsedForge = parse_forge_with_imports(&text, LABEL)
        .unwrap_or_else(|e| panic!("the algorithm parses: {e:?}"))
        .expect("a forge document");
    let ForgeDocument::Algorithm(model) = &parsed.document else {
        panic!("an algorithm, got {:?}", parsed.document.kind());
    };
    let read: Vec<(String, String, Option<u32>, String)> = model
        .signature
        .params
        .iter()
        .map(|param| {
            (
                param.name.clone(),
                param.sce_type.to_string(),
                param.bound.as_ref().map(|bound| bound.max),
                param.written_type().to_string(),
            )
        })
        .collect();
    let expected: Vec<(String, String, Option<u32>, String)> = [
        ("free", "string", None, "string"),
        ("name", "string", Some(8), "string[8]"),
        ("data", "bytes", Some(16), "bytes[16]"),
    ]
    .into_iter()
    .map(|(name, ty, bound, written)| {
        (name.to_string(), ty.to_string(), bound, written.to_string())
    })
    .collect();
    assert_eq!(read, expected);
    // A list, a map, a set or an optional value is handed by the place that
    // holds it, whose bound no call reads.
    let text = algorithm(
        "probe",
        "",
        r#"    <sce:param name="items" type="list&lt;uint8&gt;[4]"/>
    <sce:return type="uint32"/>"#,
        r#"    <sce:return expr="len(items)"/>"#,
    );
    let err = parse_forge_with_imports(&text, LABEL).expect_err("a list states no bound");
    let (code, why) = refusal_of(&err);
    assert!(
        matches!(code, DiagnosticCode::ValidationAttributeRuleViolated),
        "{code:?}: {why}"
    );
    assert!(
        why.contains("a parameter states the bound of a string or a bytes it takes"),
        "{why}"
    );
}

/// An algorithm `probe_label` whose one parameter is `s` of `ty`.
fn label(ty: &str) -> String {
    algorithm(
        "probe_label",
        "",
        &format!(
            r#"    <sce:param name="s" type="{ty}"/>
    <sce:return type="bool"/>"#
        ),
        r#"    <sce:return expr="s === 'ok'"/>"#,
    )
}

/// An algorithm `probe_caller` that imports `probe_label` as `Label` and
/// hands it its parameter `name` of `ty` in `body`.
fn caller(ty: &str, body: &str) -> String {
    algorithm(
        "probe_caller",
        r#"  <sce:import kind="algorithm" src="probe_label.scxml" as="Label"/>"#,
        &format!(
            r#"    <sce:param name="name" type="{ty}"/>
    <sce:return type="bool"/>"#
        ),
        body,
    )
}

/// The call in an expression and as a `<sce:call>` statement.
const CALLS: [&str; 2] = [
    r#"    <sce:return expr="Label(name)"/>"#,
    r#"    <sce:call target="Label" args="name"/>
    <sce:return expr="true"/>"#,
];

/// The caller of `probe_label` at `label_ty`, handing it `name` of
/// `name_ty` in `body`, written into a directory of its own, and its path.
fn call(label_ty: &str, name_ty: &str, body: &str) -> (tempfile::TempDir, PathBuf) {
    let dir = tempdir().expect("tempdir");
    write_all(
        dir.path(),
        &[
            ("probe_label.scxml", label(label_ty)),
            ("probe_caller.scxml", caller(name_ty, body)),
        ],
    );
    let path = dir.path().join("probe_caller.scxml");
    (dir, path)
}

/// An argument of at most the bound its parameter states is taken, in both
/// forms of the call; one that may be longer, or whose bound nothing states,
/// is refused where the call is judged, before any backend renders it, so
/// every backend refuses it alike, naming both bounds.
#[test]
fn a_call_is_held_to_the_bound_its_parameter_states() {
    for body in CALLS {
        let (_dir, path) = call("string[8]", "string[8]", body);
        generated(&path, Language::Rust)
            .unwrap_or_else(|e| panic!("a text of at most 8 bytes is taken: {e}\n{body}"));
        for (name_ty, held) in [
            ("string[16]", "`name`, a string[16],"),
            ("string", "`name`, a string of no bound the build knows,"),
        ] {
            let (_dir, path) = call("string[8]", name_ty, body);
            for language in emitting(ForgeKind::Algorithm) {
                let (code, why) = refused_on(&path, language);
                assert!(
                    matches!(code, DiagnosticCode::ExpressionTypeMismatch),
                    "{language:?}: {name_ty}: {code:?}: {why}\n{body}"
                );
                assert!(why.contains(held), "{language:?}: {why}");
                assert!(
                    why.contains("string[8], the most the parameter of `Label` takes"),
                    "{language:?}: {why}"
                );
            }
        }
    }
}

/// A parameter that states no bound takes an argument of any bound, as every
/// parameter did before one could state a bound.
#[test]
fn a_parameter_that_states_no_bound_takes_an_argument_of_any_bound() {
    for body in CALLS {
        for name_ty in ["string[16]", "string"] {
            let (_dir, path) = call("string", name_ty, body);
            generated(&path, Language::Rust)
                .unwrap_or_else(|e| panic!("{name_ty} is taken: {e}\n{body}"));
        }
    }
}

/// An algorithm that stores `len(data)`, `data` of `ty`, in a `uint8`, and
/// declares no `may-fail`.
fn count(ty: &str) -> String {
    algorithm(
        "probe_count",
        "",
        &format!(
            r#"    <sce:param name="data" type="{ty}"/>
    <sce:return type="uint8"/>"#
        ),
        r#"    <sce:var name="n" type="uint8" init="len(data)"/>
    <sce:return expr="n"/>"#,
    )
}

/// The range analysis reads `len` of a parameter as at most the bound it
/// states: a length of at most 255 bytes fits a `uint8`, so the store is
/// proven safe, and one of 256, or of no stated bound, is an operation that
/// can fail, which an algorithm that declares no `may-fail` is refused for.
#[test]
fn the_length_of_a_parameter_is_at_most_the_bound_it_states() {
    let written = |ty: &str| {
        let dir = tempdir().expect("tempdir");
        let path = dir.path().join("probe_count.scxml");
        std::fs::write(&path, count(ty)).expect("write the algorithm");
        (dir, path)
    };
    let (_dir, path) = written("bytes[255]");
    generated(&path, Language::Rust)
        .unwrap_or_else(|e| panic!("len(data) is at most 255 and fits a uint8: {e}"));
    for ty in ["bytes[256]", "bytes"] {
        let (_dir, path) = written(ty);
        for language in emitting(ForgeKind::Algorithm) {
            let (code, why) = refused_on(&path, language);
            assert!(
                matches!(code, DiagnosticCode::AlgorithmUndeclaredIntegerFailure),
                "{language:?}: {ty}: {code:?}: {why}"
            );
        }
    }
}

/// A generic algorithm whose parameter takes a byte string of at most `N`
/// bytes, and answers its length.
fn framed() -> String {
    algorithm(
        "framed",
        r#"  <sce:bound-param name="N"/>"#,
        r#"    <sce:param name="data" type="bytes[$N]"/>
    <sce:return type="uint32"/>"#,
        r#"    <sce:return expr="len(data)"/>"#,
    )
}

/// A statechart that imports `framed` at 256 and hands it `payload`, a
/// variable of `bytes[held]`.
fn statechart(held: u32) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" datamodel="sce-static" name="probe" initial="idle">
  <sce:import kind="algorithm" src="framed.scxml" as="Frame">
    <sce:bound-arg name="N" bound="256"/>
  </sce:import>
  <datamodel>
    <data id="payload" sce:type="bytes[{held}]" expr="''"/>
    <data id="out" sce:type="uint32" expr="0"/>
  </datamodel>
  <state id="idle">
    <transition event="go"><assign location="out" expr="Frame(payload)"/></transition>
  </state>
</scxml>
"#
    )
}

/// A statechart's call of an instance is held to the bound its parameter
/// states at the instance's arguments: `bytes[$N]` at 256 takes a variable of
/// 256 bytes, and refuses one of 300 where the statechart is parsed.
#[test]
fn a_statechart_is_held_to_the_bound_of_the_instance_it_calls() {
    let written = |held: u32| {
        let dir = tempdir().expect("tempdir");
        write_all(
            dir.path(),
            &[
                ("framed.scxml", framed()),
                ("probe.scxml", statechart(held)),
            ],
        );
        let path = dir.path().join("probe.scxml");
        (dir, path)
    };
    let (_dir, path) = written(256);
    SCXMLParser::new()
        .parse_file(&path.to_string_lossy())
        .unwrap_or_else(|e| panic!("a variable of 256 bytes is taken: {e}"));
    let (_dir, path) = written(300);
    let err = SCXMLParser::new()
        .parse_file(&path.to_string_lossy())
        .expect_err("a variable of 300 bytes is refused");
    let (code, why) = refusal_of(&err);
    assert!(
        matches!(code, DiagnosticCode::ExpressionTypeMismatch),
        "{code:?}: {why}"
    );
    assert!(why.contains("`payload`, a bytes[300],"), "{why}");
    assert!(
        why.contains("bytes[256], the most the parameter of `Frame` takes"),
        "{why}"
    );
}

/// A generic algorithm `apply` whose algorithm parameter `measure` takes
/// `x` of `declared`, as its own parameter `data` does.
fn apply(declared: &str) -> String {
    algorithm(
        "apply",
        &format!(
            r#"  <sce:algorithm-param name="measure">
    <sce:signature>
      <sce:param name="x" type="{declared}"/>
      <sce:return type="uint32"/>
    </sce:signature>
  </sce:algorithm-param>"#
        ),
        &format!(
            r#"    <sce:param name="data" type="{declared}"/>
    <sce:return type="uint32"/>"#
        ),
        r#"    <sce:return expr="measure(data)"/>"#,
    )
}

/// An algorithm handed to a generic whose parameter states a bound takes only
/// an argument that fits it, so the signature the generic declares states a
/// bound that fits it in turn: every argument a call of the declared signature
/// passes is then one the algorithm takes (docs/adr/0166, D3).
#[test]
fn an_algorithm_argument_is_held_to_the_bounds_its_parameters_state() {
    let dir = tempdir().expect("tempdir");
    // The importer of the generic written as `src`, handing it `size_of`.
    let importer = |src: &str| {
        parse_forge_with_imports(
            &algorithm(
                "probe",
                &format!(
                    r#"  <sce:import kind="algorithm" src="size_of.scxml" as="size_of"/>
  <sce:import kind="algorithm" src="{src}" as="apply">
    <sce:algorithm-arg name="measure" ref="size_of"/>
  </sce:import>"#
                ),
                r#"    <sce:param name="data" type="bytes[8]"/>
    <sce:return type="uint32"/>"#,
                r#"    <sce:return expr="apply(data)"/>"#,
            ),
            LABEL,
        )
        .unwrap_or_else(|e| panic!("the importer parses: {e:?}"))
        .expect("a forge document")
    };
    let size_of = algorithm(
        "size_of",
        "",
        r#"    <sce:param name="x" type="bytes[16]"/>
    <sce:return type="uint32"/>"#,
        r#"    <sce:return expr="len(x)"/>"#,
    );
    write_all(
        dir.path(),
        &[
            ("size_of.scxml", size_of),
            ("apply_8.scxml", apply("bytes[8]")),
            ("apply_free.scxml", apply("bytes")),
            ("apply_32.scxml", apply("bytes[32]")),
        ],
    );
    check_imports(&importer("apply_8.scxml"), dir.path(), "probe.scxml")
        .expect("an argument of at most 8 bytes is one of at most 16");
    for (src, declared, said) in [
        (
            "apply_free.scxml",
            "bytes",
            "and the declared signature's states no bound",
        ),
        (
            "apply_32.scxml",
            "bytes[32]",
            "and the declared signature's states `[32]`, which does not fit it",
        ),
    ] {
        let err = check_imports(&importer(src), dir.path(), "probe.scxml")
            .expect_err("a call of the declared signature may pass more");
        let (code, why) = refusal_of(&err);
        assert!(
            matches!(code, DiagnosticCode::TypeParamArgumentOutsideClass),
            "{declared}: {code:?}: {why}"
        );
        assert!(
            why.contains("its parameter `x` takes an argument of at most `[16]`"),
            "{declared}: {why}"
        );
        assert!(why.contains(said), "{declared}: {why}");
    }
}
