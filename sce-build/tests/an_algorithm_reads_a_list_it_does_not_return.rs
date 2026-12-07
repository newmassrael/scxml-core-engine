// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! An algorithm reads a list it does not return (SCE_FORGE.md section 4.12;
//! docs/adr/0082, amended 2026-12-07). A list local is an ordinary bounded
//! local: declared with its bound, built by `<sce:append>` or taken whole from
//! a call that returns a list, and read by `len`, an index, a `<sce:foreach>`
//! and as an argument. The rule of the output binds the list a body returns,
//! which its caller holds on Rust and C11, and no list the body only holds.
//!
//! * `probe_reach_any` asks one rule of reach once for each license: it takes
//!   whole into its list local the codes `probe_licensee_codes` returns for the
//!   license, lends that local to `probe_release_reach` and returns an enum. Rust
//!   generates it, and the units compile under `rustc -D warnings` and run; every
//!   other backend refuses the call that hands a list across by name, as it
//!   refuses every such call (`ALGORITHM_LIST_CALL_BACKENDS`).
//! * `probe_distinct`, which builds a list it does not return and reads it by
//!   every read, is generated on every backend that generates algorithms, its
//!   list held where the backend holds a local of its kind, no parameter of the
//!   function.
//! * An append to such a list in a body that does not declare `may-fail`, and
//!   a return of it, are refused by name; where each is placed is held by
//!   `an_algorithm_rule_is_refused_at_the_attribute_that_breaks_it`.
//!
//! What was wrong: the byte-buffer-build rule held every list local of a body to
//! be the list the body returns, so a body that returned an enum could hold no
//! list, and no algorithm could hand a list it computed to another.

mod common;

use std::path::{Path, PathBuf};
use std::process::Command;

use sce_build::forge::codegen_matrix::emitting_in_part;
use sce_build::forge::diagnostic::{DiagnosticCode, ToDiagnostics};
use sce_build::forge::error::{ForgeError, Located};
use sce_build::forge::model::ForgeKind;
use sce_build::generator::{GeneratedOutput, Language};
use sce_build::ForgeCompileOptions;

/// A code a license holds: the license and the code.
const CODE: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="event-schema" name="probe_code" sce:event-name="probe.code">
  <datamodel>
    <data id="license_id" sce:type="uint32" sce:direction="in"/>
    <data id="code" sce:type="uint32" sce:direction="in"/>
  </datamodel>
</scxml>
"#;

/// A license of whoever asks.
const LICENSE: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="event-schema" name="probe_license" sce:event-name="probe.license">
  <datamodel>
    <data id="license_id" sce:type="uint32" sce:direction="in"/>
  </datamodel>
</scxml>
"#;

/// The answer of a rule of reach.
const ACCESS: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" version="1.0" sce:kind="enum" name="probe_access" sce:underlying-type="uint8">
  <datamodel>
    <data id="variants">
      <sce:variant name="granted" value="0"/>
      <sce:variant name="missing" value="1"/>
      <sce:variant name="unlicensed" value="2"/>
    </data>
  </datamodel>
</scxml>
"#;

/// The codes of `held` that the license `license_id` holds, at most 128: a
/// list returned, built in the destination its caller hands it.
const LICENSEE_CODES: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="algorithm" name="probe_licensee_codes" version="1.0">
  <sce:import kind="event-schema" src="probe_code.scxml" as="Code"/>
  <sce:signature>
    <sce:param name="held" type="list&lt;record:Code&gt;"/>
    <sce:param name="license_id" type="uint32"/>
    <sce:return type="list&lt;record:Code&gt;[128]" may-fail="true"/>
  </sce:signature>
  <sce:body>
    <sce:var name="out" type="list&lt;record:Code&gt;[128]"/>
    <sce:foreach item="h" in="held">
      <sce:if cond="h.license_id === license_id">
        <sce:append target="out" expr="h"/>
      </sce:if>
    </sce:foreach>
    <sce:return expr="out"/>
  </sce:body>
</scxml>
"#;

/// One rule of reach: no code held is no license, and every code required must
/// be held.
const RELEASE_REACH: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="algorithm" name="probe_release_reach" version="1.0">
  <sce:import kind="event-schema" src="probe_code.scxml" as="Code"/>
  <sce:import kind="enum" src="probe_access.scxml" as="Access"/>
  <sce:signature>
    <sce:param name="required" type="list&lt;record:Code&gt;"/>
    <sce:param name="held" type="list&lt;record:Code&gt;"/>
    <sce:return type="enum:Access"/>
  </sce:signature>
  <sce:body>
    <sce:if cond="len(held) === 0">
      <sce:return expr="Access.unlicensed"/>
    </sce:if>
    <sce:foreach item="wanted" in="required">
      <sce:var name="found" type="bool" init="false"/>
      <sce:foreach item="mine" in="held">
        <sce:if cond="mine.code === wanted.code">
          <sce:assign target="found" expr="true"/>
        </sce:if>
      </sce:foreach>
      <sce:if cond="!found">
        <sce:return expr="Access.missing"/>
      </sce:if>
    </sce:foreach>
    <sce:return expr="Access.granted"/>
  </sce:body>
</scxml>
"#;

/// Whoever holds `licenses` reaches what one of them reaches, the answer for the
/// last license otherwise: the codes of each license taken whole into the list
/// local `mine`, which the body lends to the rule and never returns.
const REACH_ANY: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="algorithm" name="probe_reach_any" version="1.0">
  <sce:import kind="event-schema" src="probe_code.scxml" as="Code"/>
  <sce:import kind="event-schema" src="probe_license.scxml" as="License"/>
  <sce:import kind="enum" src="probe_access.scxml" as="Access"/>
  <sce:import kind="algorithm" src="probe_licensee_codes.scxml" as="licenseeCodes"/>
  <sce:import kind="algorithm" src="probe_release_reach.scxml" as="releaseReach"/>
  <sce:signature>
    <sce:param name="licenses" type="list&lt;record:License&gt;"/>
    <sce:param name="held" type="list&lt;record:Code&gt;"/>
    <sce:param name="required" type="list&lt;record:Code&gt;"/>
    <sce:return type="enum:Access" may-fail="true"/>
  </sce:signature>
  <sce:body>
    <sce:var name="mine" type="list&lt;record:Code&gt;[128]"/>
    <sce:var name="last" type="enum:Access" init="Access.unlicensed"/>
    <sce:foreach item="license" in="licenses">
      <sce:assign target="mine" expr="licenseeCodes(held, license.license_id)"/>
      <sce:var name="answer" type="enum:Access" init="releaseReach(required, mine)"/>
      <sce:if cond="answer === Access.granted">
        <sce:return expr="answer"/>
      </sce:if>
      <sce:assign target="last" expr="answer"/>
    </sce:foreach>
    <sce:return expr="last"/>
  </sce:body>
</scxml>
"#;

/// The sum of the distinct values of `xs`, plus the last of them once more: a
/// list local of bound 8 built by `<sce:append>`, walked by `<sce:foreach>` inside
/// and after the loop that builds it, read by `len` and at an index, and never
/// returned. The body declares `may-fail`, the channel an append past the bound
/// leaves through. `tests/forge/resources/algorithm_list_local_distinct.scxml` is
/// the same body, which the numerical conformance harness runs on every lane.
const DISTINCT: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="algorithm" name="probe_distinct" version="1.0">
  <sce:signature>
    <sce:param name="xs" type="list&lt;int32&gt;"/>
    <sce:return type="int64" may-fail="true"/>
  </sce:signature>
  <sce:body>
    <sce:var name="seen" type="list&lt;int32&gt;[8]"/>
    <sce:foreach item="x" in="xs">
      <sce:var name="known" type="bool" init="false"/>
      <sce:foreach item="s" in="seen">
        <sce:if cond="s === x">
          <sce:assign target="known" expr="true"/>
        </sce:if>
      </sce:foreach>
      <sce:if cond="!known">
        <sce:append target="seen" expr="x"/>
      </sce:if>
    </sce:foreach>
    <sce:var name="total" type="int64" init="0"/>
    <sce:foreach item="v" in="seen">
      <sce:assign target="total" expr="total + v"/>
    </sce:foreach>
    <sce:var name="n" type="uint32" init="len(seen)"/>
    <sce:if cond="n &gt; 0">
      <sce:assign target="total" expr="total + seen[n - 1]"/>
    </sce:if>
    <sce:return expr="total"/>
  </sce:body>
</scxml>
"#;

/// Every document of this file, by the name it is written under.
const DOCUMENTS: [(&str, &str); 7] = [
    ("probe_code", CODE),
    ("probe_license", LICENSE),
    ("probe_access", ACCESS),
    ("probe_licensee_codes", LICENSEE_CODES),
    ("probe_release_reach", RELEASE_REACH),
    ("probe_reach_any", REACH_ANY),
    ("probe_distinct", DISTINCT),
];

/// Every document of this file written into one directory.
fn fixture() -> tempfile::TempDir {
    let dir = tempfile::tempdir().expect("a scratch directory");
    for (name, text) in DOCUMENTS {
        std::fs::write(dir.path().join(format!("{name}.scxml")), text).expect("write a document");
    }
    dir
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

/// The path of the document `name` in `dir`.
fn document(dir: &tempfile::TempDir, name: &str) -> PathBuf {
    dir.path().join(format!("{name}.scxml"))
}

/// Every file `language` writes for the document `name` of `dir`, as one text.
fn text(dir: &tempfile::TempDir, name: &str, language: Language) -> String {
    generated(&document(dir, name), language)
        .unwrap_or_else(|e| {
            panic!(
                "{name} does not generate on {}: {}",
                language.canonical_name(),
                e.error
            )
        })
        .files
        .into_iter()
        .map(|(_, text)| text)
        .collect::<Vec<_>>()
        .join("\n")
}

/// The Rust unit of the document `name` of `dir`, named for it.
fn rust_unit(dir: &tempfile::TempDir, name: &str) -> String {
    generated(&document(dir, name), Language::Rust)
        .unwrap_or_else(|e| panic!("{name} does not generate on Rust: {}", e.error))
        .files
        .into_iter()
        .find(|(file, _)| file.strip_suffix(".rs") == Some(name))
        .unwrap_or_else(|| panic!("{name}: no Rust unit named for it"))
        .1
}

/// The code of the first record the refusal of `result` carries, and its text.
fn refused(result: Result<GeneratedOutput, Located<ForgeError>>) -> (DiagnosticCode, String) {
    let err = match result {
        Ok(_) => panic!("the document generated"),
        Err(refusal) => refusal,
    };
    let record = err.error.to_diagnostics().remove(0);
    (record.code, err.error.to_string())
}

/// What the Rust caller holds: its list local in the body's own frame, in the
/// inline storage a body that returns no list names, taken whole from the call
/// and lent as the slice of what it holds. Turned red by the parser's
/// `judge_buffers_beside_no_output` refusing the local (the document does not
/// generate), by the Rust arm of `runtime_imports` for a working list beside no
/// output (no `use` line), and by `lower_whole_list_call`
/// (`sce-build/src/forge/generator.rs`).
#[test]
fn a_rust_algorithm_takes_a_list_whole_and_lends_it_without_returning_it() {
    let dir = fixture();
    let unit = rust_unit(&dir, "probe_reach_any");
    for expected in [
        "use sce_portable_bytes::BoundedList;",
        "type SceStorage = ::sce_portable_bytes::Inline;",
        "let mut mine = BoundedList::<",
        ", 128, SceStorage>::with_capacity(128);",
        "let sce_taken_mine = {",
        "mine.clear();",
        "mine.extend_from_slice(&sce_taken_mine)?;",
        "(required, mine.as_slice())",
    ] {
        assert!(
            unit.contains(expected),
            "the Rust caller holds `{expected}`:\n{unit}"
        );
    }
    assert!(
        !unit.contains("mine: &mut"),
        "the list local is no parameter of the function:\n{unit}"
    );
}

/// What the caller answers, asked of the generated functions.
const MAIN: &str = r#"
use probe_access::ProbeAccess;
use probe_code::ProbeCodePayload;
use probe_license::ProbeLicensePayload;

fn code(license_id: u32, code: u32) -> ProbeCodePayload {
    ProbeCodePayload { license_id, code }
}

fn license(license_id: u32) -> ProbeLicensePayload {
    ProbeLicensePayload { license_id }
}

fn main() {
    let licenses = [license(1), license(2)];
    let held = [code(1, 10), code(2, 10), code(2, 20)];
    // The second license holds both codes, the first only one of them.
    assert!(matches!(
        probe_reach_any::probe_reach_any(&licenses, &held, &[code(0, 10), code(0, 20)]),
        Ok(ProbeAccess::Granted)
    ));
    // The first license is enough for the one code it holds.
    assert!(matches!(
        probe_reach_any::probe_reach_any(&licenses, &held, &[code(0, 10)]),
        Ok(ProbeAccess::Granted)
    ));
    // No license holds the code: the answer for the last one.
    assert!(matches!(
        probe_reach_any::probe_reach_any(&licenses, &held, &[code(0, 30)]),
        Ok(ProbeAccess::Missing)
    ));
    // A license that holds no code is no license, and no license at all leaves
    // the answer the body starts from.
    assert!(matches!(
        probe_reach_any::probe_reach_any(&[license(3)], &held, &[code(0, 10)]),
        Ok(ProbeAccess::Unlicensed)
    ));
    assert!(matches!(
        probe_reach_any::probe_reach_any(&[], &held, &[]),
        Ok(ProbeAccess::Unlicensed)
    ));
    // A license that holds more codes than the list's bound: the callee cannot
    // build its list, and the caller passes that failure on.
    let many: Vec<ProbeCodePayload> = (0..129).map(|c| code(1, c)).collect();
    assert!(probe_reach_any::probe_reach_any(&[license(1)], &many, &[]).is_err());
    let full: Vec<ProbeCodePayload> = (0..128).map(|c| code(1, c)).collect();
    assert!(matches!(
        probe_reach_any::probe_reach_any(&[license(1)], &full, &[code(0, 127)]),
        Ok(ProbeAccess::Granted)
    ));
}
"#;

/// The units of the three algorithms and what they import, compiled with every
/// warning an error, and a program of them that runs the caller. Turned red as
/// the text test is, and by the types each spelling must agree with: a list
/// local in storage no alias names, or a destination of another bound, does
/// not compile.
#[test]
fn the_rust_of_a_list_read_and_not_returned_compiles_and_runs() {
    let Some(rustc) = sce_build::toolchain::require_any_or_skip(
        &["rustc"],
        "compile and run generated algorithms that hold a list they do not return",
    ) else {
        return;
    };
    let dir = fixture();
    let crate_dir = tempfile::tempdir().expect("a scratch directory");
    let mut modules = String::new();
    for name in [
        "probe_code",
        "probe_license",
        "probe_access",
        "probe_licensee_codes",
        "probe_release_reach",
        "probe_reach_any",
    ] {
        std::fs::write(
            crate_dir.path().join(format!("{name}.rs")),
            rust_unit(&dir, name),
        )
        .expect("write the unit");
        modules.push_str(&format!("pub mod {name};\n"));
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

    // The program reads a few items of each unit, so it is built without the
    // lib's deny of warnings: an item no program reads is dead code there.
    let main = crate_dir.path().join("main.rs");
    std::fs::write(&main, format!("{modules}{MAIN}")).expect("write the program");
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
        "the caller does not answer what its document says:\n{}",
        String::from_utf8_lossy(&ran.stderr)
    );
}

/// Every other backend that generates algorithms refuses the caller by name:
/// it lowers no call that hands a list from one algorithm to another, and says
/// that Rust does. Turned red by the list arm of `algorithm_record_slots` and
/// its gate on `ALGORITHM_LIST_CALL_BACKENDS` (`sce-build/src/lib.rs`), which a
/// backend leaves in the change that gives it those calls.
#[test]
fn every_other_backend_refuses_the_call_that_hands_the_list_across_by_name() {
    let dir = fixture();
    let path = document(&dir, "probe_reach_any");
    for language in emitting_in_part(ForgeKind::Algorithm) {
        let result = generated(&path, language);
        if language == Language::Rust {
            assert!(
                result.is_ok(),
                "Rust takes and lends the list: {:?}",
                result.err()
            );
            continue;
        }
        let (code, why) = refused(result);
        match code {
            DiagnosticCode::ExpressionUnsupportedConstruct => assert!(
                why.contains("list<record:Code>") && why.contains("on Rust alone"),
                "{language:?}: {why}"
            ),
            // A backend that lowers no part of the caller refuses it by name
            // for that part.
            DiagnosticCode::GenerateUnsupportedFeature => {}
            other => panic!("{language:?}: {other:?}: {why}"),
        }
    }
}

/// What `language` writes for the list `seen` of `probe_distinct`: where it holds
/// it, its bound, and a loop that walks it.
fn expected(language: Language) -> &'static [&'static str] {
    match language {
        // A local of the body, in the inline storage a body names when its
        // signature names none, its type imported.
        Language::Rust => &[
            "use sce_portable_bytes::BoundedList;",
            "type SceStorage = ::sce_portable_bytes::Inline;",
            "let mut seen = BoundedList::<i32, 8, SceStorage>::with_capacity(8);",
            "seen.push(",
            "for &s in seen.iter() {",
        ],
        // A struct of the body's frame, its append bounded by its own array,
        // and an overflow returned as the failure of the result struct, which
        // is how this body returns every failure.
        Language::C11 => &[
            "int32_t items[8];",
            "seen.len = 0u;",
            "if (seen.len < 8u)",
            "return (probe_distinct_result_t){ .ok = false, .why = SCE_FORGE_ALGORITHM_CAPACITY_EXCEEDED };",
            "seen.items[__s_i]",
        ],
        Language::Cpp => &["seen.reserve(8);", "seen.push_back("],
        Language::Go => &["seen := make([]int32, 0, 8)", "for _, s := range seen {"],
        // A list of numbers is a `SceListBuf`, whose import the body needs although
        // the function returns a number.
        Language::Kotlin => &[
            "import com.sce.forge.runtime.SceListBuf",
            "val seen = SceListBuf(8)",
            "for (sceAt_s in 0 until seen.size) {",
        ],
        Language::Python => &["seen: list[", "for s in seen:"],
        Language::Swift => &["seen.reserveCapacity(8)", "for s in seen {"],
    }
}

/// Each backend that generates algorithms holds the list `probe_distinct` builds and
/// does not return where it holds a local of its kind. Turned red by the
/// parser's `judge_buffers_beside_no_output` refusing it, the C11 arm of
/// `ReturnChannel::c11_capacity_exceeded` for a body that writes no destination, and
/// the Rust and Kotlin arms of `runtime_imports` for a working list beside no output.
#[test]
fn every_algorithm_backend_holds_a_list_it_does_not_return() {
    let dir = fixture();
    let languages: Vec<Language> = emitting_in_part(ForgeKind::Algorithm).collect();
    assert!(
        languages.contains(&Language::Swift),
        "Swift generates algorithms in part: {languages:?}"
    );
    let mut missing = Vec::new();
    for language in languages {
        let code = text(&dir, "probe_distinct", language);
        for piece in expected(language) {
            if !code.contains(piece) {
                missing.push(format!("{}: `{piece}`", language.canonical_name()));
            }
        }
    }
    assert!(
        missing.is_empty(),
        "what each backend writes for a list it does not return is not found:\n{}",
        missing.join("\n")
    );
    // Rust and C11 take no destination for it.
    let rust = text(&dir, "probe_distinct", Language::Rust);
    assert!(!rust.contains("seen: &mut"), "{rust}");
    let c11 = text(&dir, "probe_distinct", Language::C11);
    assert!(!c11.contains("*seen"), "{c11}");
}

/// What is still refused of a list a body does not return: an append in a body
/// that declares no `may-fail`, which has no channel for the append's failure, and
/// a return of the list. Turned red by the `may-fail` test of
/// `judge_buffers_beside_no_output` and the `None` arm of `judge_buffer_uses`
/// (`sce-build/src/forge/parser.rs`).
#[test]
fn an_append_with_no_failure_channel_and_a_return_of_the_list_are_refused() {
    let unchecked = DISTINCT.replace(r#" may-fail="true""#, "");
    let dir = fixture();
    std::fs::write(document(&dir, "probe_distinct"), &unchecked).expect("write the document");
    let (code, why) = refused(generated(&document(&dir, "probe_distinct"), Language::Rust));
    assert!(
        matches!(code, DiagnosticCode::ValidationIncompatibleAttributes),
        "{code:?}: {why}"
    );
    for piece in ["'seen'", "is appended to", "may-fail"] {
        assert!(why.contains(piece), "the refusal names {piece}: {why}");
    }

    let returned = DISTINCT.replace(
        r#"<sce:return expr="total"/>"#,
        r#"<sce:return expr="seen"/>"#,
    );
    std::fs::write(document(&dir, "probe_distinct"), &returned).expect("write the document");
    let (code, why) = refused(generated(&document(&dir, "probe_distinct"), Language::Rust));
    assert!(
        matches!(code, DiagnosticCode::ValidationIncompatibleAttributes),
        "{code:?}: {why}"
    );
    assert!(
        why.contains("returns the list 'seen'") && why.contains("returns no list"),
        "{why}"
    );
}
