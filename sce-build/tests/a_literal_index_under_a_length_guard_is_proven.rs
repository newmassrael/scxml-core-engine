// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A literal index under a guard on its collection's length is read inside the
//! collection (SCE_FORGE.md §3.4.1; docs/adr/0187, the amendment of
//! 2026-12-07): the range analysis keeps the bound each condition proves of a
//! difference, so `len(frame) > 0` proves `frame[0]` as `i < len(frame)`
//! proves `frame[i]`, whichever way the comparison is written, past an early
//! return, inside a nested initialiser and beside a `&&`.
//!
//! * No backend refuses such a body as one that can read outside its
//!   collection: the analysis judges it once, before any backend renders.
//! * Rust prints each read through the proved read, and the algorithm declares
//!   no failure.
//! * A guard that does not hold the read inside, on another collection, in the
//!   other branch, or one element short, is refused on every backend.

use std::path::{Path, PathBuf};

use sce_build::forge::diagnostic::{DiagnosticCode, ToDiagnostics};
use sce_build::forge::error::{ForgeError, Located};
use sce_build::generator::{GeneratedOutput, Language};
use sce_build::ForgeCompileOptions;

/// An algorithm named `name` of two byte strings, `frame` and `other`,
/// returning a `uint8`, whose body is `body`.
fn framed(name: &str, body: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="algorithm" name="{name}" version="1.0">
  <sce:signature>
    <sce:param name="frame" type="bytes[256]"/>
    <sce:param name="other" type="bytes[256]"/>
    <sce:return type="uint8"/>
  </sce:signature>
  <sce:body>
    {body}
  </sce:body>
</scxml>
"#
    )
}

/// Each form a length guard is written in, as `(name, body)`: every read in
/// it is proven.
const PROVEN: &[(&str, &str)] = &[
    (
        "above_zero",
        r#"<sce:if cond="len(frame) &gt; 0"><sce:return expr="frame[0]"/></sce:if>
    <sce:return expr="0"/>"#,
    ),
    (
        "zero_below",
        r#"<sce:if cond="0 &lt; len(frame)"><sce:return expr="frame[0]"/></sce:if>
    <sce:return expr="0"/>"#,
    ),
    (
        "at_least_two",
        r#"<sce:if cond="len(frame) &gt;= 2"><sce:return expr="frame[0] ^ frame[1]"/></sce:if>
    <sce:return expr="0"/>"#,
    ),
    (
        "nested_initialiser",
        r#"<sce:if cond="len(frame) &gt;= 2">
      <sce:var name="second" type="uint8" init="frame[1]"/>
      <sce:return expr="second"/>
    </sce:if>
    <sce:return expr="0"/>"#,
    ),
    (
        "early_return",
        r#"<sce:if cond="len(frame) &lt; 2"><sce:return expr="0"/></sce:if>
    <sce:return expr="frame[1]"/>"#,
    ),
    (
        "conjunction",
        r#"<sce:if cond="len(frame) &gt; 1 &amp;&amp; frame[0] === 7"><sce:return expr="frame[1]"/></sce:if>
    <sce:return expr="0"/>"#,
    ),
];

/// Guards that do not hold the read inside, as `(name, body, read)`.
const REFUSED: &[(&str, &str, &str)] = &[
    (
        "another_collection",
        r#"<sce:if cond="len(other) &gt; 0"><sce:return expr="frame[0]"/></sce:if>
    <sce:return expr="0"/>"#,
        "frame[0]",
    ),
    (
        "other_branch",
        r#"<sce:if cond="len(frame) &gt; 0"><sce:return expr="0"/></sce:if>
    <sce:return expr="frame[0]"/>"#,
        "frame[0]",
    ),
    (
        "one_short",
        r#"<sce:if cond="len(frame) &gt; 1"><sce:return expr="frame[2]"/></sce:if>
    <sce:return expr="0"/>"#,
        "frame[2]",
    ),
];

/// A directory that holds `document` as `<name>.scxml`, and its path.
fn written(name: &str, document: &str) -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().expect("a scratch directory");
    let path = dir.path().join(format!("{name}.scxml"));
    std::fs::write(&path, document).expect("write the algorithm");
    (dir, path)
}

/// What `language` generates for the document at `path`. Go is handed the
/// module path its imports are under, which every other backend ignores.
fn generated(path: &Path, language: Language) -> Result<GeneratedOutput, Located<ForgeError>> {
    let options = ForgeCompileOptions {
        go_module_prefix: Some("example.com/probe".to_string()),
        ..ForgeCompileOptions::default()
    };
    sce_build::compile_forge_file(path, language, &[], &options)
}

fn compact(source: &str) -> String {
    source.chars().filter(|c| !c.is_whitespace()).collect()
}

/// No backend refuses a read a length guard holds inside as one that can read
/// outside its collection; whatever else a lane may lack, the analysis that
/// judges every lane at once proves the read.
#[test]
fn no_backend_refuses_a_read_a_length_guard_holds_inside() {
    let mut failures = Vec::new();
    for (name, body) in PROVEN {
        let (_dir, path) = written(name, &framed(name, body));
        for &language in Language::ALL {
            let Err(refusal) = generated(&path, language) else {
                continue;
            };
            let record = refusal.error.to_diagnostics().remove(0);
            if matches!(
                record.code,
                DiagnosticCode::AlgorithmUndeclaredIntegerFailure
            ) {
                failures.push(format!(
                    "{}: {name}: {}",
                    language.canonical_name(),
                    refusal.error
                ));
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// Rust generates each body, prints every read through the proved read, and
/// declares no failure.
#[test]
fn rust_reads_each_guarded_byte_through_the_proved_read() {
    for (name, body) in PROVEN {
        let (_dir, path) = written(name, &framed(name, body));
        let output = generated(&path, Language::Rust)
            .unwrap_or_else(|e| panic!("Rust generates {name}: {}", e.error));
        let source = output
            .files
            .iter()
            .find(|(file, _)| file.ends_with(".rs"))
            .map(|(_, text)| text.clone())
            .expect("a Rust unit");
        let code = compact(&source);
        assert!(
            code.contains("proven::at("),
            "{name}: the read is the proved read:\n{source}"
        );
        assert!(
            !code.contains("algorithm::checked::at("),
            "{name}: no read is checked where it runs:\n{source}"
        );
        assert!(
            !code.contains("AlgorithmError"),
            "{name}: the algorithm declares no failure:\n{source}"
        );
    }
}

/// A guard that does not hold the read inside proves nothing of it, and every
/// backend refuses the body at the read.
#[test]
fn every_backend_refuses_a_read_no_guard_holds_inside() {
    for (name, body, read) in REFUSED {
        let (_dir, path) = written(name, &framed(name, body));
        for &language in Language::ALL {
            let lane = language.canonical_name();
            let refusal = match generated(&path, language) {
                Ok(_) => panic!("{lane} generated {name}, whose {read} can miss"),
                Err(refusal) => refusal,
            };
            let record = refusal.error.to_diagnostics().remove(0);
            let why = refusal.error.to_string();
            assert!(
                matches!(
                    record.code,
                    DiagnosticCode::AlgorithmUndeclaredIntegerFailure
                ),
                "{lane}: {name}: {:?}: {why}",
                record.code
            );
            assert!(
                why.contains(read) && why.contains("can read outside its collection"),
                "{lane}: {name}: {why}"
            );
        }
    }
}
