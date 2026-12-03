// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! An algorithm reads a variant whose name ECMAScript reserves, `Operation.delete`,
//! on every backend that generates algorithms (SCE_FORGE.md section 3.4).
//!
//! The name after `.` is an IdentifierName (ES5 §11.2.1), and an IdentifierName
//! takes a reserved word (ES5 §7.6): `Operation.delete` reads the member `delete`
//! and is no `delete` operator. Each backend spells the variant in a case or with
//! a prefix no keyword of it takes: `Delete` in Rust and C++, `DELETE` in Kotlin
//! and Python, `delete` in Swift, the type's name before it in Go and C.
//!
//! What was wrong: the expression lexer judged every word against the constructs
//! the subset refuses, the member's name included, so `Operation.delete` was
//! refused as the `delete` operator on every backend.

use std::path::Path;

use sce_build::forge::codegen_matrix::emitting_in_part;
use sce_build::forge::model::ForgeKind;
use sce_build::generator::Language;
use sce_build::ForgeCompileOptions;

/// An enum whose every variant is a word ECMAScript reserves and the Forge
/// dialect refuses where an expression begins.
const OPERATION: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" version="1.0" sce:kind="enum" name="probe_operation" sce:underlying-type="uint8">
  <datamodel>
    <data id="variants">
      <sce:variant name="delete" value="1"/>
      <sce:variant name="new" value="2"/>
      <sce:variant name="typeof" value="3"/>
      <sce:variant name="instanceof" value="4"/>
      <sce:variant name="this" value="5"/>
    </data>
  </datamodel>
</scxml>
"#;

/// An algorithm that compares its parameter with a variant, holds one in a
/// local and returns one.
const DESTRUCTIVE: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" sce:kind="algorithm" name="probe_destructive" version="1.0">
  <sce:import kind="enum" src="probe_operation.scxml" as="Operation"/>
  <sce:signature>
    <sce:param name="op" type="enum:Operation"/>
    <sce:return type="enum:Operation"/>
  </sce:signature>
  <sce:body>
    <sce:var name="kept" type="enum:Operation" init="Operation.typeof"/>
    <sce:if cond="op === Operation.delete || op === Operation.new">
      <sce:assign target="kept" expr="Operation.instanceof"/>
    </sce:if>
    <sce:if cond="op === Operation.this">
      <sce:return expr="Operation.this"/>
    </sce:if>
    <sce:return expr="kept"/>
  </sce:body>
</scxml>
"#;

fn write(dir: &Path, name: &str, text: &str) {
    std::fs::write(dir.join(name), text).expect("write a document");
}

/// Every backend that generates algorithms generates the algorithm; the Rust
/// reads each variant under its type. Turns red where the lexer judges the name
/// after `.` against the refused constructs (`tokenize_spanned`,
/// `sce-build/src/forge/expr.rs`).
#[test]
fn every_backend_reads_a_variant_a_reserved_word_names() {
    let dir = tempfile::tempdir().expect("a scratch directory");
    write(dir.path(), "probe_operation.scxml", OPERATION);
    write(dir.path(), "probe_destructive.scxml", DESTRUCTIVE);
    let path = dir.path().join("probe_destructive.scxml");
    let options = ForgeCompileOptions {
        go_module_prefix: Some("example.com/generated".to_string()),
        ..ForgeCompileOptions::default()
    };
    let mut refused = Vec::new();
    for language in emitting_in_part(ForgeKind::Algorithm) {
        match sce_build::compile_forge_file(&path, language, &[], &options) {
            Ok(output) if language == Language::Rust => {
                let text: String = output.files.into_iter().map(|(_, text)| text).collect();
                for variant in ["Delete", "New", "Typeof", "Instanceof", "This"] {
                    assert!(
                        text.contains(&format!("::{variant}")),
                        "the Rust reads `{variant}` under its type:\n{text}"
                    );
                }
            }
            Ok(_) => {}
            Err(refusal) => refused.push(format!("{language:?}: {}", refusal.error)),
        }
    }
    assert!(refused.is_empty(), "{}", refused.join("\n"));
}
