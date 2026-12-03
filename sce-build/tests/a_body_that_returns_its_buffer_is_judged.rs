// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The integer arithmetic contract (SCE_FORGE.md §3.4.1) judges the body of an
//! algorithm that returns the buffer it builds, as it judges any other: the
//! return names the buffer, which is no value, and the operations around it
//! are each proven safe or the algorithm, declaring no `may-fail`, is refused.
//! A byte, a list and a text buffer alike (SCE_FORGE.md §4.12; docs/adr/0184,
//! D3), on every backend, since the body is judged before any renders it.

use std::path::{Path, PathBuf};

use sce_build::forge::diagnostic::{DiagnosticCode, ToDiagnostics};
use sce_build::forge::error::{ForgeError, Located};
use sce_build::generator::{GeneratedOutput, Language};
use sce_build::ForgeCompileOptions;

/// An algorithm that builds the buffer `out` of `ty` and returns it, with one
/// increment of a `uint8` that nothing bounds, in a body that declares no
/// `may-fail`.
fn overflowing(name: &str, ty: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" sce:kind="algorithm" name="{name}" version="1.0">
  <sce:signature>
    <sce:param name="x" type="uint8"/>
    <sce:return type="{ty}"/>
  </sce:signature>
  <sce:body>
    <sce:var name="out" type="{ty}"/>
    <sce:var name="y" type="uint8" init="x + 1"/>
    <sce:append target="out" expr="y"/>
    <sce:return expr="out"/>
  </sce:body>
</scxml>
"#
    )
}

/// A directory that holds `document` as `<name>.scxml`, and its path.
fn written(name: &str, document: &str) -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().expect("a scratch directory");
    let path = dir.path().join(format!("{name}.scxml"));
    std::fs::write(&path, document).expect("write the document");
    (dir, path)
}

/// What `language` generates for the document at `path`. Go is handed the module
/// path its imports are under, which every other backend ignores.
fn generated(path: &Path, language: Language) -> Result<GeneratedOutput, Located<ForgeError>> {
    let options = ForgeCompileOptions {
        go_module_prefix: Some("example.com/probe".to_string()),
        ..ForgeCompileOptions::default()
    };
    sce_build::compile_forge_file(path, language, &[], &options)
}

/// Every backend refuses the unbounded increment of a body that returns its
/// buffer, at the increment, whichever kind of buffer the body builds.
#[test]
fn an_overflow_in_a_body_that_returns_its_buffer_is_refused() {
    for (name, ty) in [
        ("bytes_out", "bytes[4]"),
        ("list_out", "list&lt;uint8&gt;[4]"),
        ("text_out", "string[4]"),
    ] {
        let (_dir, path) = written(name, &overflowing(name, ty));
        for &language in Language::ALL {
            let lane = language.canonical_name();
            let err = match generated(&path, language) {
                Ok(_) => panic!("{lane} generated {name}, whose increment can overflow"),
                Err(refusal) => refusal,
            };
            let record = err.error.to_diagnostics().remove(0);
            let why = err.error.to_string();
            assert!(
                matches!(
                    record.code,
                    DiagnosticCode::AlgorithmUndeclaredIntegerFailure
                ),
                "{lane}: {name}: {:?}: {why}",
                record.code
            );
            assert!(
                why.contains("`x + 1` can overflow"),
                "{lane}: {name}: {why}"
            );
        }
    }
}
