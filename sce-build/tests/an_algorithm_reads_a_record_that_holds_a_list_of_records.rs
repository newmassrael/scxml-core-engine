// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! An algorithm takes a record whose schema holds a bounded list of records,
//! and reads the list as it reads a list parameter of records (SCE_FORGE.md
//! section 4.12, "A record that holds a list"; docs/adr/0086, section 7.3), on
//! the backends that hold a record that holds a list: Rust.
//!
//! * `probe_checker` takes `record:Request`, whose `grants` is a
//!   `list<record:Grant>[4]`, `Grant` being the request schema's own alias for
//!   `probe_permission`, which the algorithm imports as `Permission`. It walks
//!   `a.grants` with a `<sce:foreach>` whose item is a `Permission`, reads
//!   `len(a.grants)`, and lends `a.grants` to `probe_any`, which takes
//!   `list<record:Permission>`.
//! * The units compile under `rustc -D warnings`, and a program of them runs
//!   the checker over a request of two grants.
//! * An algorithm that does not import the element's schema has no name to
//!   read an element by, and is refused at the parameter; every other backend
//!   refuses the record by name.
//!
//! What was wrong: a record whose list held records, not numbers or `bool`s,
//! was refused on every backend as a list an algorithm does not lower yet.

use crate::common;

use std::path::{Path, PathBuf};
use std::process::Command;

use sce_build::forge::codegen_matrix::emitting_in_part;
use sce_build::forge::diagnostic::{DiagnosticCode, ToDiagnostics};
use sce_build::forge::error::{ForgeError, Located};
use sce_build::forge::model::ForgeKind;
use sce_build::generator::{GeneratedOutput, Language};
use sce_build::ForgeCompileOptions;

/// A permission: an action and whether it is allowed.
const PERMISSION: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="event-schema" name="probe_permission" sce:event-name="probe.permission">
  <datamodel>
    <data id="action" sce:type="uint8" sce:direction="in"/>
    <data id="allowed" sce:type="bool" sce:direction="in"/>
  </datamodel>
</scxml>
"#;

/// A request: a number and at most four permissions, named by the schema's own
/// alias for them.
const REQUEST: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="event-schema" name="probe_request" sce:event-name="probe.request">
  <sce:import kind="event-schema" src="probe_permission.scxml" as="Grant"/>
  <datamodel>
    <data id="id" sce:type="uint32" sce:direction="in"/>
    <data id="grants" sce:type="list&lt;record:Grant&gt;[4]" sce:direction="in"/>
  </datamodel>
</scxml>
"#;

/// Whether any permission of a list of any length is allowed.
const ANY: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="algorithm" name="probe_any" version="1.0">
  <sce:import kind="event-schema" src="probe_permission.scxml" as="Permission"/>
  <sce:signature>
    <sce:param name="ps" type="list&lt;record:Permission&gt;[64]"/>
    <sce:return type="bool"/>
  </sce:signature>
  <sce:body>
    <sce:foreach item="p" in="ps">
      <sce:if cond="p.allowed">
        <sce:return expr="true"/>
      </sce:if>
    </sce:foreach>
    <sce:return expr="false"/>
  </sce:body>
</scxml>
"#;

/// The checker: the list of the request walked, measured and lent.
const CHECKER_BODY: &str = r#"    <sce:foreach item="g" in="a.grants">
      <sce:if cond="g.action === action &amp;&amp; g.allowed">
        <sce:return expr="true"/>
      </sce:if>
    </sce:foreach>
    <sce:var name="some" type="bool" init="AnyGrant(a.grants)"/>
    <sce:return expr="some &amp;&amp; len(a.grants) &gt; 3"/>"#;

/// An algorithm `probe_checker` over the fixtures that imports `imports` beside
/// the request and `probe_any`, whose body is `body`.
fn checker(imports: &str, body: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="algorithm" name="probe_checker" version="1.0">
  <sce:import kind="event-schema" src="probe_request.scxml" as="Request"/>
  <sce:import kind="algorithm" src="probe_any.scxml" as="AnyGrant"/>
  {imports}
  <sce:signature>
    <sce:param name="a" type="record:Request"/>
    <sce:param name="action" type="uint8"/>
    <sce:return type="bool"/>
  </sce:signature>
  <sce:body>
{body}
  </sce:body>
</scxml>
"#
    )
}

/// The checker as the fixtures read it: importing the element's schema.
fn importing_checker() -> String {
    checker(
        r#"<sce:import kind="event-schema" src="probe_permission.scxml" as="Permission"/>"#,
        CHECKER_BODY,
    )
}

/// The fixtures and the checker written into one directory, and the checker's
/// path.
fn fixture(checker_text: &str) -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().expect("a scratch directory");
    for (name, text) in [
        ("probe_permission.scxml", PERMISSION),
        ("probe_request.scxml", REQUEST),
        ("probe_any.scxml", ANY),
        ("probe_checker.scxml", checker_text),
    ] {
        std::fs::write(dir.path().join(name), text).expect("write a document");
    }
    let path = dir.path().join("probe_checker.scxml");
    (dir, path)
}

fn generated(path: &Path, language: Language) -> Result<GeneratedOutput, Located<ForgeError>> {
    let options = ForgeCompileOptions {
        go_module_prefix: Some("example.com/generated".to_string()),
        ..ForgeCompileOptions::default()
    };
    sce_build::compile_forge_file(path, language, &[], &options)
}

/// The unit `language` writes for the document at `path`, named for its stem.
fn unit(path: &Path, language: Language) -> (String, String) {
    let output = generated(path, language)
        .unwrap_or_else(|e| panic!("{} does not generate: {}", path.display(), e.error));
    let stem = path
        .file_stem()
        .and_then(|stem| stem.to_str())
        .expect("a utf-8 stem");
    output
        .files
        .into_iter()
        .find(|(file, _)| file.strip_suffix(".rs") == Some(stem))
        .unwrap_or_else(|| panic!("{}: no unit named for it", path.display()))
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

/// What the Rust checker holds. Turns red where `listed_record_fields`
/// (`sce-build/crates/emit/src/lib.rs`) takes no list of records, where
/// `AlgorithmTypes::collect` types no item over one, and where the list field is
/// held to no element a list parameter of records fits
/// (`sce-build/crates/emit/src/forge/generator.rs`).
#[test]
fn a_rust_algorithm_walks_measures_and_lends_a_records_list_of_records() {
    let (_dir, path) = fixture(&importing_checker());
    let (_, text) = unit(&path, Language::Rust);
    for expected in [
        "a: &",
        "for &g in a.grants.iter() {",
        "(a.grants.as_slice())",
        "a.grants.len()",
    ] {
        assert!(
            text.contains(expected),
            "the Rust checker holds `{expected}`:\n{text}"
        );
    }
}

/// The units beside each other, compiled with every warning an error, and a
/// program of them that runs the checker over a request of two grants: action 2
/// is allowed, so the walk answers it; action 9 is not, and the request holds
/// fewer than four grants, so the lent list's answer does not decide it.
#[test]
fn the_rust_of_a_records_list_of_records_compiles_and_runs() {
    let Some(rustc) = sce_build::toolchain::require_any_or_skip(
        &["rustc"],
        "compile and run a generated algorithm that reads a record's list of records",
    ) else {
        return;
    };
    let (dir, _) = fixture(&importing_checker());
    let crate_dir = tempfile::tempdir().expect("a scratch directory");
    let mut modules = String::new();
    for name in [
        "probe_permission.scxml",
        "probe_request.scxml",
        "probe_any.scxml",
        "probe_checker.scxml",
    ] {
        let (file, text) = unit(&dir.path().join(name), Language::Rust);
        std::fs::write(crate_dir.path().join(&file), text).expect("write the unit");
        modules.push_str(&format!("pub mod {};\n", file.trim_end_matches(".rs")));
    }
    let runtime = tempfile::tempdir().expect("a scratch directory for the runtime");
    let flags = common::rust_runtime::rustc_flags(runtime.path());

    let lib = crate_dir.path().join("lib.rs");
    std::fs::write(&lib, &modules).expect("write the crate root");
    let checked = Command::new(&rustc)
        .args([
            "--edition=2021",
            "--crate-type=lib",
            "--emit=metadata",
            "-D",
            "warnings",
            "--out-dir",
        ])
        .arg(crate_dir.path().join("out"))
        .arg(&lib)
        .args(&flags)
        .output()
        .expect("rustc runs");
    assert!(
        checked.status.success(),
        "the generated Rust does not compile under -D warnings:\n{}",
        String::from_utf8_lossy(&checked.stderr)
    );

    // A program reads a few items of each unit, so it is built without the
    // lib's deny of warnings: an item no program reads is dead code there.
    let main = crate_dir.path().join("main.rs");
    std::fs::write(
        &main,
        format!(
            "{modules}\n\
             fn main() {{\n\
             \x20   let grant = |action: u8, allowed: bool| probe_permission::ProbePermissionPayload {{ action, allowed }};\n\
             \x20   let request: probe_request::ProbeRequestPayload<sce_forge_runtime::portable::Inline> = probe_request::ProbeRequestPayload {{\n\
             \x20       id: 7,\n\
             \x20       grants: sce_forge_runtime::portable::BoundedList::from_slice(&[grant(1, false), grant(2, true)])\n\
             \x20           .expect(\"two grants fit\"),\n\
             \x20   }};\n\
             \x20   assert!(probe_checker::probe_checker(&request, 2));\n\
             \x20   assert!(!probe_checker::probe_checker(&request, 9));\n\
             \x20   assert_eq!(request.id, 7);\n\
             }}\n"
        ),
    )
    .expect("write the program");
    let program = crate_dir.path().join("probe");
    let built = Command::new(&rustc)
        .args(["--edition=2021", "--crate-type=bin", "-o"])
        .arg(&program)
        .arg(&main)
        .args(&flags)
        .output()
        .expect("rustc runs");
    assert!(
        built.status.success(),
        "the program of the generated units does not build:\n{}",
        String::from_utf8_lossy(&built.stderr)
    );
    let ran = Command::new(&program).output().expect("the program runs");
    assert!(
        ran.status.success(),
        "the checker does not answer as it should:\n{}",
        String::from_utf8_lossy(&ran.stderr)
    );
}

/// An algorithm that does not import the schema of the list's element has no
/// name to read an element by, and is refused at the parameter, naming the
/// field and the schema. Pinned by `record_import_alias` in the record bindings
/// of `AlgorithmTypes::collect` (`sce-build/crates/emit/src/forge/generator.rs`).
#[test]
fn a_list_of_records_of_a_schema_the_algorithm_does_not_import_is_refused() {
    let (_dir, path) = fixture(&checker("", r#"    <sce:return expr="a.id &gt; 3"/>"#));
    let (code, why) = refused(generated(&path, Language::Rust));
    assert!(
        matches!(code, DiagnosticCode::GenerateUnsupportedFeature),
        "{code:?}: {why}"
    );
    for piece in ["`grants`", "probe_permission", "does not import"] {
        assert!(why.contains(piece), "the refusal names {piece}: {why}");
    }
}

/// Every other backend that generates algorithms refuses the checker by name:
/// its record holds a list, which no algorithm of it holds yet, named with the
/// field and the backend that does. Pinned by `listed_record_unlowered` and its
/// gate on `ALGORITHM_LISTED_RECORD_BACKENDS` (`sce-build/crates/emit/src/lib.rs`).
#[test]
fn every_other_backend_refuses_a_records_list_of_records_by_name() {
    let (_dir, path) = fixture(&importing_checker());
    for language in emitting_in_part(ForgeKind::Algorithm) {
        if language == Language::Rust {
            continue;
        }
        let (code, why) = refused(generated(&path, language));
        assert!(
            matches!(code, DiagnosticCode::GenerateUnsupportedFeature),
            "{language:?}: {code:?}: {why}"
        );
        for piece in ["`grants`", "holds a list", "rust"] {
            assert!(why.contains(piece), "{language:?} names {piece}: {why}");
        }
    }
}
