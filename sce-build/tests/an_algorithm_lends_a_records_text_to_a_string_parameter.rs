// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! An algorithm hands a record's text field to a `string` parameter of another
//! algorithm, in an expression and with `<sce:call>`, on every backend that
//! generates algorithms (SCE_FORGE.md section 4.12, "Records").
//!
//! The field is lent as the body reads it in a comparison: `t.label.as_str()` in
//! Rust (sliced whole in the expression form, as every text handed to a
//! `string` parameter is), the buffer's `data` in C, the language's own string elsewhere. The
//! parameter states the most it takes (docs/adr/0169, D2.4), which the field's
//! bound fits, as any text it is lent must. A record's text read as any other value (a local, a
//! concatenation handed to the parameter) stays refused.
//!
//! What was wrong: the field was admitted only as an operand of `===` or `!==`,
//! so `f(t.label)` was refused as a record's text read as a value, though every
//! backend lends that text to a `string` parameter as it compares it.

use std::path::{Path, PathBuf};

use sce_build::forge::codegen_matrix::emitting;
use sce_build::forge::diagnostic::{DiagnosticCode, ToDiagnostics};
use sce_build::forge::error::{ForgeError, Located};
use sce_build::forge::model::ForgeKind;
use sce_build::generator::{GeneratedOutput, Language};
use sce_build::ForgeCompileOptions;

/// A record of one text field of at most eight bytes.
const TEXT: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" version="1.0" sce:kind="event-schema" name="probe_text" sce:event-name="probe.text">
  <datamodel>
    <data id="label" sce:type="string" sce:max-size="8" sce:direction="in"/>
  </datamodel>
</scxml>
"#;

/// An algorithm that takes a text of at most 256 bytes.
const GREET: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" sce:kind="algorithm" name="probe_greet" version="1.0">
  <sce:signature>
    <sce:param name="s" type="string[256]"/>
    <sce:return type="bool"/>
  </sce:signature>
  <sce:body>
    <sce:return expr="s === 'ok'"/>
  </sce:body>
</scxml>
"#;

/// An algorithm `probe_lender` that takes a record of `probe_text`, whose body
/// is `body`.
fn lender(body: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" sce:kind="algorithm" name="probe_lender" version="1.0">
  <sce:import kind="event-schema" src="probe_text.scxml" as="Text"/>
  <sce:import kind="algorithm" src="probe_greet.scxml" as="Greet"/>
  <sce:signature>
    <sce:param name="t" type="record:Text"/>
    <sce:return type="bool"/>
  </sce:signature>
  <sce:body>
{body}
  </sce:body>
</scxml>
"#
    )
}

/// The text lent in an expression and with `<sce:call>`.
const LENT: &str = r#"    <sce:var name="greeted" type="bool" init="Greet(t.label)"/>
    <sce:call target="Greet" args="t.label"/>
    <sce:return expr="greeted &amp;&amp; t.label !== 'none'"/>"#;

/// The documents written into one directory, and the lender's path.
fn fixture(body: &str) -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().expect("a scratch directory");
    for (name, text) in [
        ("probe_text.scxml", TEXT.to_string()),
        ("probe_greet.scxml", GREET.to_string()),
        ("probe_lender.scxml", lender(body)),
    ] {
        std::fs::write(dir.path().join(name), text).expect("write a document");
    }
    let path = dir.path().join("probe_lender.scxml");
    (dir, path)
}

fn generated(path: &Path, language: Language) -> Result<GeneratedOutput, Located<ForgeError>> {
    let options = ForgeCompileOptions {
        go_module_prefix: Some("example.com/generated".to_string()),
        ..ForgeCompileOptions::default()
    };
    sce_build::compile_forge_file(path, language, &[], &options)
}

/// Every backend that generates algorithms lends the text in both forms, and the
/// Rust lends it as the `&str` it compares. Turns red where
/// `reject_record_text_misuse` admits no argument (the expression form) or where
/// `transpile_argument` lowers the argument as a value (the `<sce:call>`
/// form), each in `sce-build/src/forge/expr.rs`.
#[test]
fn every_backend_lends_a_records_text_to_a_string_parameter() {
    let (_dir, path) = fixture(LENT);
    let mut refused = Vec::new();
    for language in emitting(ForgeKind::Algorithm) {
        match generated(&path, language) {
            Ok(output) if language == Language::Rust => {
                let text: String = output.files.into_iter().map(|(_, text)| text).collect();
                // The expression form lends the `&str` as every text handed to a
                // `string` parameter is lent, sliced whole; the statement form
                // hands the rename as the body reads it.
                for lent in ["(&t.label.as_str()[..])", "(t.label.as_str())"] {
                    assert!(
                        text.contains(lent),
                        "the Rust does not lend the text as `{lent}`:\n{text}"
                    );
                }
            }
            Ok(_) => {}
            Err(refusal) => refused.push(format!("{language:?}: {}", refusal.error)),
        }
    }
    assert!(refused.is_empty(), "{}", refused.join("\n"));
}

/// The code and the text of the refusal `result` carries.
fn refused(result: Result<GeneratedOutput, Located<ForgeError>>) -> (DiagnosticCode, String) {
    let err = match result {
        Ok(_) => panic!("the document generated"),
        Err(refusal) => refusal,
    };
    let record = err.error.to_diagnostics().remove(0);
    (record.code, err.error.to_string())
}

/// A text joined to another and handed to the parameter is no text the record
/// holds, and is refused at the field, in both forms, on every backend.
#[test]
fn a_records_text_joined_to_another_is_no_argument() {
    for body in [
        r#"    <sce:return expr="Greet(t.label + 'x')"/>"#,
        r#"    <sce:call target="Greet" args="t.label + 'x'"/>
    <sce:return expr="true"/>"#,
    ] {
        let (_dir, path) = fixture(body);
        for language in emitting(ForgeKind::Algorithm) {
            let (code, why) = refused(generated(&path, language));
            assert!(
                matches!(code, DiagnosticCode::ExpressionUnsupportedConstruct),
                "{language:?}: {code:?}: {why}"
            );
            assert!(
                why.contains("a record's text field read as a value"),
                "{language:?}: {why}"
            );
        }
    }
}
