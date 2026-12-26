// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! What stands inside a total operation (`wrappingAdd(a, b)`, `max(a, b)`,
//! docs/adr/0063) or a checked one (`a + b` in a `may-fail` body, SCE_FORGE.md
//! §3.4.1) is read as it is anywhere else: a name nothing declares is refused, a
//! sibling output and a `previous()` are read as what they are, a comparison of
//! singles compares singles, and every form a lowering spells for the target is
//! spelled.
//!
//! # What was wrong
//!
//! The expression tree had two walks: `TypedExpr::children`, which names the
//! children of every node kind, and a second one whose last arm answered no
//! children for any kind it did not know. The total and the checked operations came
//! after it, so the eighteen passes that walked by it stopped there. A transform's
//! `max(scaled, 0)` over the output `scaled` was generated with exit 0 and named a
//! variable no function declares, two outputs that read each other inside one were
//! no cycle, and `(level + step > level ? 1 : 0) + n` in a `may-fail` body compared
//! doubles on the languages that hold every real in one, so a document answered 6
//! in Python where it answers 5 in Rust. There is one walk now, whose match is
//! exhaustive, so a node kind that names no children does not compile.

use std::path::{Path, PathBuf};
use std::process::Command;

use sce_build::forge::codegen_matrix::emitting;
use sce_build::forge::diagnostic::{DiagnosticCode, ToDiagnostics};
use sce_build::forge::model::ForgeKind;
use sce_build::generator::Language;
use sce_build::{toolchain, ForgeCompileOptions};

/// The enum the algorithms import, under the alias `Tint`, which no backend spells
/// in what it generates.
const HUE: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" version="1.0" sce:kind="enum" name="probe_hue" sce:underlying-type="uint8">
  <datamodel>
    <data id="variants">
      <sce:variant name="pale" value="2"/>
      <sce:variant name="deep" value="7"/>
    </data>
  </datamodel>
</scxml>
"#;

/// An algorithm of one parameter that never fails.
const HALVED: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" sce:kind="algorithm" name="probe_halved" version="1.0">
  <sce:signature>
    <sce:param name="n" type="uint32"/>
    <sce:return type="uint32"/>
  </sce:signature>
  <sce:body>
    <sce:return expr="n / 2"/>
  </sce:body>
</scxml>
"#;

/// An algorithm that may fail, whose failure a body that declares none does not
/// receive.
const RAISED: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" sce:kind="algorithm" name="probe_raised" version="1.0">
  <sce:signature>
    <sce:param name="n" type="uint32"/>
    <sce:return type="uint32" may-fail="true"/>
  </sce:signature>
  <sce:body>
    <sce:return expr="n + 1"/>
  </sce:body>
</scxml>
"#;

/// An algorithm of every parameter the probes read, that returns `expr`, a
/// `uint32`, and declares `may-fail` where `fails` says so.
fn algorithm(expr: &str, fails: bool) -> String {
    let fails = if fails { r#" may-fail="true""# } else { "" };
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" sce:kind="algorithm" name="probe" version="1.0">
  <sce:import kind="enum" src="probe_hue.scxml" as="Tint"/>
  <sce:import kind="algorithm" src="probe_halved.scxml" as="halved"/>
  <sce:import kind="algorithm" src="probe_raised.scxml" as="raised"/>
  <sce:signature>
    <sce:param name="n" type="uint32"/>
    <sce:param name="hue" type="enum:Tint"/>
    <sce:param name="text" type="string[8]"/>
    <sce:param name="frame" type="bytes[8]"/>
    <sce:param name="expect" type="bytes[8]"/>
    <sce:param name="level" type="float32"/>
    <sce:param name="step" type="float32"/>
    <sce:return type="uint32"{fails}/>
  </sce:signature>
  <sce:body>
    <sce:return expr="{expr}"/>
  </sce:body>
</scxml>
"#
    )
}

/// A transform of the fields `fields`.
fn transform(fields: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="transform" name="probe">
  <datamodel>
{fields}
  </datamodel>
</scxml>
"#
    )
}

/// A directory that holds `document` as `probe.scxml` beside what it may import.
fn written(document: &str) -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().expect("a scratch directory");
    for (name, text) in [
        ("probe_hue.scxml", HUE),
        ("probe_halved.scxml", HALVED),
        ("probe_raised.scxml", RAISED),
        ("probe.scxml", document),
    ] {
        std::fs::write(dir.path().join(name), text).expect("write a document");
    }
    let path = dir.path().join("probe.scxml");
    (dir, path)
}

/// The files `language` generates for `document`, or the code of its first refusal
/// and its text.
fn generated(
    document: &str,
    language: Language,
) -> Result<Vec<(String, String)>, (DiagnosticCode, String)> {
    let (_dir, path) = written(document);
    let options = ForgeCompileOptions {
        go_module_prefix: Some("example.com/probe".to_string()),
        ..ForgeCompileOptions::default()
    };
    sce_build::compile_forge_file(&path, language, &[], &options)
        .map(|output| output.files)
        .map_err(|refusal| {
            let record = refusal.error.to_diagnostics().remove(0);
            (record.code, refusal.error.to_string())
        })
}

/// The lines of code of `files`: a comment may quote the expression as the author
/// wrote it.
fn code_of(files: &[(String, String)]) -> String {
    files
        .iter()
        .flat_map(|(_, text)| text.lines())
        .filter(|line| {
            let line = line.trim_start();
            !["//", "#", "*", "/*"]
                .iter()
                .any(|comment| line.starts_with(comment))
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// The code of `document` on `language`, which accepts it.
fn accepted(document: &str, language: Language) -> String {
    match generated(document, language) {
        Ok(files) => code_of(&files),
        Err((code, text)) => panic!("{language:?} refused with {code:?}: {text}\n{document}"),
    }
}

/// Every refusal of an expression is made of the same text inside `max(.., n)`: the
/// operand of a total operation is an expression like any other. Red where a pass
/// that judges an expression walks past a total operation without what it holds.
#[test]
fn what_an_expression_is_refused_for_it_is_refused_for_inside_a_total_operation() {
    let mut wrong = Vec::new();
    for (expr, expected) in [
        (
            "absent &gt; 1 ? 1 : 0",
            DiagnosticCode::ExpressionUnknownIdentifier,
        ),
        (
            "halved(n, 1) &gt; 1 ? 1 : 0",
            DiagnosticCode::ExpressionArgumentCountMismatch,
        ),
        (
            "halved(text) &gt; 1 ? 1 : 0",
            DiagnosticCode::ExpressionTypeMismatch,
        ),
        (
            "raised(n) &gt; 1 ? 1 : 0",
            DiagnosticCode::ExpressionUnsupportedConstruct,
        ),
        (
            "hue === Tint.faded ? 1 : 0",
            DiagnosticCode::ExpressionUnknownEnumVariant,
        ),
    ] {
        for language in emitting(ForgeKind::Algorithm) {
            for document in [
                algorithm(expr, false),
                algorithm(&format!("max({expr}, n)"), false),
            ] {
                match generated(&document, language) {
                    Err((code, _)) if code == expected => {}
                    Err((code, text)) => wrong.push(format!(
                        "{language:?}: `{expr}` refused as {code:?} and not {expected:?}: {text}"
                    )),
                    Ok(_) => wrong.push(format!("{language:?}: accepted `{expr}` in\n{document}")),
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// A test of a text a lane does not serve is refused by name on that lane inside a
/// total operation as outside one, and served on the lane that does. Red where
/// `reject_unserved_text_tests` does not reach it.
#[test]
fn a_text_test_is_served_or_refused_by_its_lane_inside_a_total_operation() {
    let test = "matches(text, '[a-f]+') ? 1 : 0";
    let mut wrong = Vec::new();
    for language in emitting(ForgeKind::Algorithm) {
        let outside = generated(&algorithm(test, false), language);
        let inside = generated(&algorithm(&format!("max({test}, n)"), false), language);
        match (outside, inside) {
            (Ok(_), Ok(_)) if language == Language::Rust => {}
            (Err((outside, _)), Err((inside, _)))
                if language != Language::Rust && outside == inside => {}
            (outside, inside) => wrong.push(format!(
                "{language:?}: outside {:?}, inside {:?}",
                outside.map(|files| files.len()),
                inside.map(|files| files.len())
            )),
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// What a lowering spells for the target is spelled inside a total operation: an
/// enum's variant by the name the target's enum gives it, and `eq`, which no target
/// has a function for, as its comparison. Red where `lower_enum_variant_refs` or
/// `lower_bytes_eq` does not reach it, and the author's own spelling is printed.
#[test]
fn a_variant_and_a_byte_comparison_are_spelled_inside_a_total_operation() {
    let mut wrong = Vec::new();
    for language in emitting(ForgeKind::Algorithm) {
        for (expr, unspelled) in [
            ("max(hue === Tint.deep ? 1 : 0, n)", "Tint."),
            ("max(eq(frame, expect) ? 1 : 0, n)", "eq(frame"),
        ] {
            let code = accepted(&algorithm(expr, false), language);
            if code.contains(unspelled) {
                wrong.push(format!(
                    "{language:?}: `{unspelled}` is printed as it was written:\n{code}"
                ));
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// `scaled` read inside `max`: a transform's output read by another.
const CLAMPED: &str = r#"    <data id="raw" sce:type="int32" sce:direction="in"/>
    <data id="scaled" sce:type="int32" sce:direction="out" expr="raw * 2"/>
    <data id="shown" sce:type="int32" sce:direction="out" expr="max(scaled, 0)"/>"#;

/// A counter that wraps, which reads its own previous value inside
/// `wrappingAdd`.
const WRAPPING: &str = r#"    <data id="step" sce:type="uint8" sce:direction="in"/>
    <data id="count" sce:type="uint8" sce:direction="out" sce:initial="250"
          expr="wrappingAdd(previous(count), step)"/>"#;

/// Two outputs that read each other, each inside a total operation.
const CIRCULAR: &str = r#"    <data id="raw" sce:type="int32" sce:direction="in"/>
    <data id="low" sce:type="int32" sce:direction="out" expr="max(high, raw)"/>
    <data id="high" sce:type="int32" sce:direction="out" expr="min(low, raw)"/>"#;

/// Two outputs that read each other are a cycle wherever the read stands. Red
/// where the walk that finds what an output reads stops at a total operation: the
/// functions generated call each other until the stack ends.
#[test]
fn a_cycle_between_outputs_is_found_inside_a_total_operation() {
    for language in emitting(ForgeKind::Transform) {
        match generated(&transform(CIRCULAR), language) {
            Err((code, _)) => assert_eq!(
                code,
                DiagnosticCode::ValidationTransformOutputCycle,
                "{language:?}"
            ),
            Ok(files) => panic!("{language:?} accepted a cycle:\n{}", code_of(&files)),
        }
    }
}

/// A sibling output read inside a total operation is the call of its function, and a
/// previous value the holder's cell, on every backend. Red where
/// `lower_output_reads`, `lower_previous` or `previous_value::reads` does not
/// reach it: the first is generated naming an undeclared variable, the second is
/// refused for an initial value nothing reads.
#[test]
fn an_output_and_a_previous_value_are_read_inside_a_total_operation() {
    let mut wrong = Vec::new();
    for language in emitting(ForgeKind::Transform) {
        match generated(&transform(CLAMPED), language) {
            Ok(files) => {
                // The function's name, as the target cases it, with its opening
                // parenthesis: once where it is declared and once where it is read.
                let code = code_of(&files).to_lowercase().replace('_', "");
                if code.matches("computescaled(").count() < 2 {
                    wrong.push(format!("{language:?}: `scaled` is not called:\n{code}"));
                }
            }
            Err((code, text)) => wrong.push(format!("{language:?}: {code:?}: {text}")),
        }
        match generated(&transform(WRAPPING), language) {
            Ok(files) => {
                let code = code_of(&files);
                if code.contains("previous(count)") {
                    wrong.push(format!(
                        "{language:?}: `previous(count)` is printed as it was written:\n{code}"
                    ));
                }
            }
            Err((code, text)) => wrong.push(format!("{language:?}: {code:?}: {text}")),
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// What `script` prints over the Python generated for `document`, or `None` where no
/// Python is here and the test is skipped.
fn python_prints(document: &str, script: &str) -> Option<String> {
    let python = toolchain::require_or_skip("python3", "run a generated module")?;
    let files = match generated(document, Language::Python) {
        Ok(files) => files,
        Err((code, text)) => panic!("Python refused with {code:?}: {text}\n{document}"),
    };
    let dir = tempfile::tempdir().expect("a scratch directory");
    for (name, text) in &files {
        let at = dir.path().join(name);
        std::fs::create_dir_all(at.parent().expect("a file has a directory"))
            .expect("create the module's directory");
        std::fs::write(at, text).expect("write the module");
    }
    // The enum the module imports is a module beside it, which this probe reads
    // nothing of.
    let run = Command::new(&python)
        .args(["-c", script])
        .current_dir(dir.path())
        .env(
            "PYTHONPATH",
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../backends/python/forge-runtime"),
        )
        .output()
        .expect("run python3");
    assert!(
        run.status.success(),
        "the generated module does not run:\n{}\n{}",
        String::from_utf8_lossy(&run.stderr),
        code_of(&files)
    );
    Some(String::from_utf8_lossy(&run.stdout).trim().to_string())
}

/// The two transforms computed: a clamp of a sibling output, and a counter that
/// wraps from 253 to 0. Red with the test above, and where the module generated
/// raises for the name it does not know.
#[test]
fn a_transform_computes_through_a_total_operation() {
    let Some(printed) = python_prints(
        &transform(CLAMPED),
        "import probe\n\
         print([probe.compute_shown(raw) for raw in (-3, 0, 4)])",
    ) else {
        return;
    };
    assert_eq!(printed, "[0, 0, 8]");
    let printed = python_prints(
        &transform(WRAPPING),
        "import probe\n\
         counter = probe.Probe()\n\
         print([counter.update(3).count for _ in range(3)])",
    )
    .expect("python3 was here a moment ago");
    assert_eq!(printed, "[253, 0, 3]");
}

/// 2^24 + 1 is 2^24 where a single holds it, so `level + step > level` is false and
/// the body answers `n`: SCE_FORGE.md, "Single-precision reals". The addition of
/// `n` is a checked operation of the `may-fail` body, and the comparison stands
/// inside it. Red where `round_singles_in` stops at a checked operation: Python
/// compares doubles and answers 6.
#[test]
fn a_comparison_of_singles_inside_a_checked_operation_compares_singles() {
    // An algorithm of its own: the probe above imports modules this one does not
    // need.
    let document = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" sce:kind="algorithm" name="probe" version="1.0">
  <sce:signature>
    <sce:param name="level" type="float32"/>
    <sce:param name="step" type="float32"/>
    <sce:param name="n" type="uint32"/>
    <sce:return type="uint32" may-fail="true"/>
  </sce:signature>
  <sce:body>
    <sce:return expr="(level + step &gt; level ? 1 : 0) + n"/>
  </sce:body>
</scxml>
"#;
    let Some(printed) = python_prints(
        document,
        "import probe\n\
         print(probe.probe(16777216.0, 1.0, 5), probe.probe(16777216.0, 2.0, 5))",
    ) else {
        return;
    };
    assert_eq!(printed, "5 6");
}

/// A byte comparison inside a checked operation reads each side by the pointer and
/// the length a C11 body holds it as, and the header compiles. Red where
/// `views_for_bytes_equality` stops at a checked operation: the length is read from
/// a `frame_len` nothing declares.
#[test]
fn a_byte_comparison_inside_a_checked_operation_compiles_as_c11() {
    let document = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" sce:kind="algorithm" name="probe" version="1.0">
  <sce:signature>
    <sce:param name="frame" type="bytes[8]"/>
    <sce:param name="expect" type="bytes[8]"/>
    <sce:param name="n" type="uint32"/>
    <sce:return type="uint32" may-fail="true"/>
  </sce:signature>
  <sce:body>
    <sce:return expr="(eq(frame, expect) ? 1 : 0) + n"/>
  </sce:body>
</scxml>
"#;
    let files = match generated(document, Language::C11) {
        Ok(files) => files,
        Err((code, text)) => panic!("C11 refused with {code:?}: {text}"),
    };
    let Some(compiler) = toolchain::locate_any(&["gcc", "clang"]) else {
        toolchain::skipped("a_byte_comparison_inside_a_checked_operation: no C compiler on PATH");
        return;
    };
    let dir = tempfile::tempdir().expect("a scratch directory");
    let mut unit = String::new();
    for (name, text) in &files {
        std::fs::write(dir.path().join(name), text).expect("write a file");
        if name.ends_with(".h") {
            unit.push_str(&format!("#include \"{name}\"\n"));
        }
    }
    std::fs::write(dir.path().join("unit.c"), unit).expect("write the unit");
    let backends = Path::new(env!("CARGO_MANIFEST_DIR")).join("../backends/c");
    let run = Command::new(&compiler)
        .args(["-std=c11", "-fsyntax-only", "-I"])
        .arg(backends.join("forge-runtime/include"))
        .arg("-I")
        .arg(backends.join("runtime/include"))
        .arg("unit.c")
        .current_dir(dir.path())
        .output()
        .expect("run the compiler");
    assert!(
        run.status.success(),
        "the header does not compile:\n{}\n{}",
        String::from_utf8_lossy(&run.stderr),
        code_of(&files)
    );
}
