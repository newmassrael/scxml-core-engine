// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A parameter of an algorithm states the bound of the text or byte string it
//! takes (docs/adr/0192, D3): `<sce:param name="data" type="bytes[256]"/>`
//! takes an argument of at most 256 bytes, each call is held to it where the
//! call is judged, and the range analysis reads `len(data)` as at most 256. A
//! parameter that states no bound is refused at its type (docs/adr/0169,
//! D2.4), and the parameter is a view of its argument (SCE_FORGE.md §4.12).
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
use sce_build::forge::import_source::{imported, ImportFailure};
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
/// beside the bound it states.
#[test]
fn a_parameter_is_a_view_beside_the_bound_it_states() {
    let text = algorithm(
        "probe",
        "",
        r#"    <sce:param name="name" type="string[8]"/>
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
        ("name", "string", Some(8), "string[8]"),
        ("data", "bytes", Some(16), "bytes[16]"),
    ]
    .into_iter()
    .map(|(name, ty, bound, written)| {
        (name.to_string(), ty.to_string(), bound, written.to_string())
    })
    .collect();
    assert_eq!(read, expected);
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
/// forms of the call; one that may be longer is refused where the call is
/// judged, before any backend renders it, so every backend refuses it alike,
/// naming both bounds.
#[test]
fn a_call_is_held_to_the_bound_its_parameter_states() {
    for body in CALLS {
        let (_dir, path) = call("string[8]", "string[8]", body);
        generated(&path, Language::Rust)
            .unwrap_or_else(|e| panic!("a text of at most 8 bytes is taken: {e}\n{body}"));
        let (_dir, path) = call("string[8]", "string[16]", body);
        for language in emitting(ForgeKind::Algorithm) {
            let (code, why) = refused_on(&path, language);
            assert!(
                matches!(code, DiagnosticCode::ExpressionTypeMismatch),
                "{language:?}: {code:?}: {why}\n{body}"
            );
            assert!(why.contains("`name`, a string[16],"), "{language:?}: {why}");
            assert!(
                why.contains("string[8], the most the parameter of `Label` takes"),
                "{language:?}: {why}"
            );
        }
    }
}

/// A text lent from a parameter whose bound a name carries is refused naming
/// the limit, the number a build gives the name being what it is held to
/// (docs/adr/0050). Red where `text_bound::place_limit` reads the bound a
/// parameter states without its name (`TypeCtx::stated_lengths`).
#[test]
fn a_text_lent_under_a_named_bound_is_refused_naming_its_limit() {
    for body in CALLS {
        let (_dir, path) = call("string[8]", "string[title=16]", body);
        let (code, why) = refused_on(&path, Language::Rust);
        assert!(
            matches!(code, DiagnosticCode::ExpressionTypeMismatch),
            "{code:?}: {why}\n{body}"
        );
        assert!(
            why.contains(
                "`name`, a string[title=16] as this build bounds `title` (`--limit title=N` \
                 gives it another number),"
            ),
            "{why}"
        );
    }
}

/// An algorithm `probe_holder` that imports `probe_label` as `Label`,
/// declares the text local `tag` of `ty` and hands it to `Label` in `body`.
fn holder(ty: &str, body: &str) -> String {
    algorithm(
        "probe_holder",
        r#"  <sce:import kind="algorithm" src="probe_label.scxml" as="Label"/>"#,
        r#"    <sce:return type="bool"/>"#,
        &format!(
            r#"    <sce:var name="tag" type="{ty}" init="'ok'"/>
{body}"#
        ),
    )
}

/// The call of `Label` with the local `tag`, in an expression and as a
/// `<sce:call>` statement.
const LOCAL_CALLS: [&str; 2] = [
    r#"    <sce:return expr="Label(tag)"/>"#,
    r#"    <sce:call target="Label" args="tag"/>
    <sce:return expr="true"/>"#,
];

/// The holder of a local `tag` of `tag_ty` that lends it to `probe_label`
/// at `label_ty` in `body`, written into a directory of its own, and its
/// path.
fn hold(label_ty: &str, tag_ty: &str, body: &str) -> (tempfile::TempDir, PathBuf) {
    let dir = tempdir().expect("tempdir");
    write_all(
        dir.path(),
        &[
            ("probe_label.scxml", label(label_ty)),
            ("probe_holder.scxml", holder(tag_ty, body)),
        ],
    );
    let path = dir.path().join("probe_holder.scxml");
    (dir, path)
}

/// A text local holds at most the bound its type states, so it is lent to a
/// parameter that takes as much, in both forms of the call, and refused where
/// the parameter takes less, naming both bounds and the limit a name carries,
/// as a parameter that states its bound is. Red where
/// `AlgorithmTypes::type_ctx` (`sce-build/crates/emit/src/forge/generator.rs`) puts no
/// text local in `TypeCtx::stated_lengths`: every such call was refused as a
/// string of no bound the build knows.
#[test]
fn a_text_local_is_lent_within_the_bound_its_type_states() {
    for body in LOCAL_CALLS {
        let (_dir, path) = hold("string[8]", "string[8]", body);
        generated(&path, Language::Rust)
            .unwrap_or_else(|e| panic!("a local of at most 8 bytes is lent: {e}\n{body}"));
        let (_dir, path) = hold("string[8]", "string[16]", body);
        let (code, why) = refused_on(&path, Language::Rust);
        assert!(
            matches!(code, DiagnosticCode::ExpressionTypeMismatch),
            "{code:?}: {why}\n{body}"
        );
        assert!(why.contains("`tag`, a string[16],"), "{why}");
        assert!(
            why.contains("string[8], the most the parameter of `Label` takes"),
            "{why}"
        );
        let (_dir, path) = hold("string[8]", "string[title=16]", body);
        let (_, why) = refused_on(&path, Language::Rust);
        assert!(
            why.contains(
                "`tag`, a string[title=16] as this build bounds `title` (`--limit title=N` \
                 gives it another number),"
            ),
            "{why}"
        );
    }
}

/// A parameter that states no bound is refused at its type, on every backend
/// alike, before any call of it is judged: the bound is the precondition of
/// every call (docs/adr/0169, D2.4). Turns red if `parse_algorithm_signature`
/// takes a parameter of a text whose type states no bound.
#[test]
fn a_parameter_that_states_no_bound_is_refused_at_its_type() {
    let dir = tempdir().expect("tempdir");
    write_all(dir.path(), &[("probe_label.scxml", label("string"))]);
    let path = dir.path().join("probe_label.scxml");
    for language in emitting(ForgeKind::Algorithm) {
        let (code, why) = refused_on(&path, language);
        assert!(
            matches!(code, DiagnosticCode::AlgorithmParamUnbounded),
            "{language:?}: {code:?}: {why}"
        );
        assert!(
            why.contains("algorithm 'probe_label': <sce:param name=\"s\" type=\"string\">"),
            "{language:?}: {why}"
        );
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
/// proven safe, and one of 256 is an operation that can fail, which an
/// algorithm that declares no `may-fail` is refused for.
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
    let (_dir, path) = written("bytes[256]");
    for language in emitting(ForgeKind::Algorithm) {
        let (code, why) = refused_on(&path, language);
        assert!(
            matches!(code, DiagnosticCode::AlgorithmUndeclaredIntegerFailure),
            "{language:?}: {code:?}: {why}"
        );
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
            ("apply_32.scxml", apply("bytes[32]")),
        ],
    );
    check_imports(&importer("apply_8.scxml"), dir.path(), "probe.scxml")
        .expect("an argument of at most 8 bytes is one of at most 16");
    let err = check_imports(&importer("apply_32.scxml"), dir.path(), "probe.scxml")
        .expect_err("a call of the declared signature may pass more");
    let (code, why) = refusal_of(&err);
    assert!(
        matches!(code, DiagnosticCode::TypeParamArgumentOutsideClass),
        "{code:?}: {why}"
    );
    assert!(
        why.contains("its parameter `x` takes an argument of at most `[16]`"),
        "{why}"
    );
    assert!(
        why.contains("and the declared signature's states `[32]`, which does not fit it"),
        "{why}"
    );
}

/// A generic `apply_t` over a type `T`, whose algorithm parameter `measure`
/// takes `x` of `T`, as its own parameter `data` does.
fn apply_t() -> String {
    algorithm(
        "apply_t",
        r#"  <sce:type-param name="T"/>
  <sce:algorithm-param name="measure">
    <sce:signature>
      <sce:param name="x" type="$T"/>
      <sce:return type="uint32"/>
    </sce:signature>
  </sce:algorithm-param>"#,
        r#"    <sce:param name="data" type="$T"/>
    <sce:return type="uint32"/>"#,
        r#"    <sce:return expr="measure(data)"/>"#,
    )
}

/// A parameter of `$T` states the bound its argument brings (docs/adr/0169,
/// D2.4): the instance writes `T`'s argument whole on it, which the reader
/// reads as a view that takes at most that bound, and the signature the
/// generic declares at the arguments states it too, so an algorithm that takes
/// at most 16 bytes fits it at `bytes[8]` and not at `bytes[32]`. Turns red
/// if the instance writes the parameter as a view of no bound
/// (`instance::At::attribute`), or if `check_once::signature_at` leaves the
/// bound the argument brings out of the declared parameter.
#[test]
fn a_parameter_of_a_type_parameter_states_its_arguments_bound() {
    let dir = tempdir().expect("tempdir");
    let size_of = algorithm(
        "size_of",
        "",
        r#"    <sce:param name="x" type="bytes[16]"/>
    <sce:return type="uint32"/>"#,
        r#"    <sce:return expr="len(x)"/>"#,
    );
    write_all(
        dir.path(),
        &[("size_of.scxml", size_of), ("apply_t.scxml", apply_t())],
    );
    // The importer of `apply_t` at `T` = `held`, handing it `size_of`.
    let importer = |held: &str| {
        parse_forge_with_imports(
            &algorithm(
                "probe",
                &format!(
                    r#"  <sce:import kind="algorithm" src="size_of.scxml" as="size_of"/>
  <sce:import kind="algorithm" src="apply_t.scxml" as="apply">
    <sce:type-arg name="T" type="{held}"/>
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
    let at_8 = importer("bytes[8]");
    check_imports(&at_8, dir.path(), "probe.scxml")
        .expect("a call of the declared signature passes at most 8 bytes, which fits 16");
    let import = at_8
        .imports
        .iter()
        .find(|import| import.src == "apply_t.scxml")
        .expect("the import of the generic");
    let instance = match imported(dir.path(), import) {
        Ok(read) => read.parsed.expect("an instance is a forge document"),
        Err(ImportFailure::Refused(refusal)) => panic!("the instance is read: {refusal}"),
        Err(ImportFailure::Unread(error)) => panic!("the generic reads: {error}"),
    };
    let ForgeDocument::Algorithm(model) = &instance.document else {
        panic!("an algorithm, got {:?}", instance.document.kind());
    };
    let data = &model.signature.params[0];
    assert_eq!(
        (
            data.sce_type.to_string(),
            data.bound.as_ref().map(|bound| bound.max)
        ),
        ("bytes".to_string(), Some(8)),
        "the instance's parameter is a view that takes at most 8 bytes"
    );
    let err = check_imports(&importer("bytes[32]"), dir.path(), "probe.scxml")
        .expect_err("a call of the declared signature may pass 32 bytes");
    let (code, why) = refusal_of(&err);
    assert!(
        matches!(code, DiagnosticCode::TypeParamArgumentOutsideClass),
        "{code:?}: {why}"
    );
    assert!(
        why.contains("and the declared signature's states `[32]`, which does not fit it"),
        "{why}"
    );
}
