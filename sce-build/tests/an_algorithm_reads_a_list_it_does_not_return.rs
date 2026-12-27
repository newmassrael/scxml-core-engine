// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! An algorithm holds a list it does not return (SCE_FORGE.md §4.12;
//! docs/adr/0082, section 8). A list local of a body whose signature returns no
//! buffer is a working list, an ordinary bounded local: declared with its
//! bound, built by `<sce:append>` or taken whole from a call that returns a
//! list, and read by `len`, an index, a `<sce:foreach>` and as an argument. The
//! rules of the output bind the list a body returns, which its caller holds on
//! Rust and C11, and no list the body only holds.
//!
//! * `probe_reach_any` asks one rule of reach once for each license: it takes
//!   whole into its list local the codes `probe_licensee_codes` returns for the
//!   license, lends that local to `probe_release_reach` and returns an enum. Every
//!   backend that generates algorithms generates it; the Rust units compile
//!   under `rustc -D warnings` and run.
//! * `probe_distinct`, which builds a list it does not return and reads it by
//!   every read, is generated on every backend that generates algorithms, its
//!   list held where the backend holds a working list and no parameter of the
//!   function: on C11 in the `<symbol>_work_t` its caller hands after the
//!   arguments and before the place the value is written through.
//! * A list is held to its bound as every list is: an append in a body that
//!   declares `may-fail` is checked where it runs and fails `capacity-exceeded`,
//!   and in one that declares none it is proven within the bound, so Rust and
//!   C11 hand no failure on, or the algorithm is refused at the append.
//! * A C11 body holds the work of each algorithm it calls that holds one in its
//!   own work, and hands it to the call: `probe_twice` calls `probe_distinct`, and
//!   `probe_thrice` calls `probe_twice`, which holds work only through the call
//!   it makes.
//! * A return of such a list is refused; where it is placed is held by
//!   `an_algorithm_rule_is_refused_at_the_attribute_that_breaks_it`.
//!
//! What was wrong: the byte-buffer-build rule held every list local of a body
//! to be the list the body returns, so a body that returned an enum could hold
//! no list, and no algorithm could hand a list it computed to another.

use crate::common;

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

/// The codes of `held`, at most 256, that the license `license_id` holds, at
/// most 128: a list returned, built in the destination its caller hands it.
const LICENSEE_CODES: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="algorithm" name="probe_licensee_codes" version="1.0">
  <sce:import kind="event-schema" src="probe_code.scxml" as="Code"/>
  <sce:signature>
    <sce:param name="held" type="list&lt;record:Code&gt;[256]"/>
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
/// be held. `held` takes the 128 codes a license's list local holds.
const RELEASE_REACH: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="algorithm" name="probe_release_reach" version="1.0">
  <sce:import kind="event-schema" src="probe_code.scxml" as="Code"/>
  <sce:import kind="enum" src="probe_access.scxml" as="Access"/>
  <sce:signature>
    <sce:param name="required" type="list&lt;record:Code&gt;[16]"/>
    <sce:param name="held" type="list&lt;record:Code&gt;[128]"/>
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
    <sce:param name="licenses" type="list&lt;record:License&gt;[8]"/>
    <sce:param name="held" type="list&lt;record:Code&gt;[256]"/>
    <sce:param name="required" type="list&lt;record:Code&gt;[16]"/>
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
/// returned. `xs` holds up to 40 values, more than the list's 8, so an append
/// may pass the list's bound: the body declares `may-fail`, the channel that
/// failure leaves through.
/// `tests/forge/resources/algorithm_list_local_distinct.scxml` is the same body,
/// which the numerical conformance harness runs on every lane.
const DISTINCT: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="algorithm" name="probe_distinct" version="1.0">
  <sce:signature>
    <sce:param name="xs" type="list&lt;int32&gt;[40]"/>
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

/// [`DISTINCT`] of `xs`, called by an expression: a body that builds no list
/// and holds the work of the algorithm it calls.
const TWICE: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="algorithm" name="probe_twice" version="1.0">
  <sce:import kind="algorithm" src="probe_distinct.scxml" as="distinct"/>
  <sce:signature>
    <sce:param name="xs" type="list&lt;int32&gt;[40]"/>
    <sce:return type="int64" may-fail="true"/>
  </sce:signature>
  <sce:body>
    <sce:var name="once" type="int64" init="distinct(xs)"/>
    <sce:return expr="once"/>
  </sce:body>
</scxml>
"#;

/// [`TWICE`] of `xs`: a body whose callee holds work only through the call it
/// makes, which a caller knows only by reading that callee's own imports.
const THRICE: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="algorithm" name="probe_thrice" version="1.0">
  <sce:import kind="algorithm" src="probe_twice.scxml" as="twice"/>
  <sce:signature>
    <sce:param name="xs" type="list&lt;int32&gt;[40]"/>
    <sce:return type="int64" may-fail="true"/>
  </sce:signature>
  <sce:body>
    <sce:var name="got" type="int64" init="twice(xs)"/>
    <sce:return expr="got"/>
  </sce:body>
</scxml>
"#;

/// Every document of this file, by the name it is written under.
const DOCUMENTS: [(&str, &str); 9] = [
    ("probe_code", CODE),
    ("probe_license", LICENSE),
    ("probe_access", ACCESS),
    ("probe_licensee_codes", LICENSEE_CODES),
    ("probe_release_reach", RELEASE_REACH),
    ("probe_reach_any", REACH_ANY),
    ("probe_distinct", DISTINCT),
    ("probe_twice", TWICE),
    ("probe_thrice", THRICE),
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

/// Every file of `output`, as one text.
fn joined(output: GeneratedOutput) -> String {
    output
        .files
        .into_iter()
        .map(|(_, text)| text)
        .collect::<Vec<_>>()
        .join("\n")
}

/// Every file `language` writes for the document `name` of `dir`, as one text.
fn text(dir: &tempfile::TempDir, name: &str, language: Language) -> String {
    joined(
        generated(&document(dir, name), language).unwrap_or_else(|e| {
            panic!(
                "{name} does not generate on {}: {}",
                language.canonical_name(),
                e.error
            )
        }),
    )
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

/// The line of `code` that begins the definition of the function `symbol`.
fn definition<'a>(code: &'a str, symbol: &str) -> &'a str {
    let opening = format!(" {symbol}(");
    code.lines()
        .find(|line| line.starts_with("static inline ") && line.contains(&opening))
        .unwrap_or_else(|| panic!("`{symbol}` is not defined:\n{code}"))
}

/// What the Rust caller holds: its list local in the body's own frame, in the
/// inline storage a body that returns no list names, taken whole from the call
/// and lent as the slice of what it holds. Red if the parser refuses the local
/// (`judge_buffers_beside_no_output` in `sce-build/src/forge/parser.rs`: the
/// document does not generate), or if the Rust arm of `runtime_imports` for a
/// working list beside no output names no `BoundedList`.
#[test]
fn a_rust_algorithm_takes_a_list_whole_and_lends_it_without_returning_it() {
    let dir = fixture();
    let unit = rust_unit(&dir, "probe_reach_any");
    for expected in [
        "use sce_forge_runtime::portable::BoundedList;",
        "type SceStorage = ::sce_forge_runtime::portable::Inline;",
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
/// warning an error, and a program of them that runs the caller. Red as the
/// text test is, and by the types each spelling must agree with: a list local
/// in storage no alias names, or a destination of another bound, does not
/// compile.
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

/// Every backend that generates algorithms generates the caller, which takes a
/// list whole from one call and lends it to another without returning it (the
/// calls every such backend lowers, `ALGORITHM_LIST_CALL_BACKENDS`). Red if the
/// parser refuses the list local (`judge_buffers_beside_no_output`).
#[test]
fn every_algorithm_backend_generates_the_caller_that_holds_the_list() {
    let dir = fixture();
    let path = document(&dir, "probe_reach_any");
    for language in emitting_in_part(ForgeKind::Algorithm) {
        if let Err(refusal) = generated(&path, language) {
            panic!(
                "{}: the caller is refused: {}",
                language.canonical_name(),
                refusal.error
            );
        }
    }
}

/// The C11 caller holds its list local, and the destination the call it takes
/// the list from writes into, in the `<symbol>_work_t` its own caller hands it
/// after the arguments and before the place its value is written through
/// (docs/adr/0082, section 8); it lends the local as a view over the items
/// held there. Red if the work of a body that writes into no destination is not
/// one of its parameters (`c11_value_work` in `render_algorithm`), or if a
/// working list of such a body is held anywhere but the work
/// (`c11_held_buffers`).
#[test]
fn a_c11_algorithm_holds_the_list_in_the_work_its_caller_hands() {
    let dir = fixture();
    let c11 = text(&dir, "probe_reach_any", Language::C11);
    let defined = definition(&c11, "probe_reach_any");
    let work = defined
        .find("probe_reach_any_work_t *sce_work_, ")
        .unwrap_or_else(|| panic!("the function takes its work:\n{defined}"));
    let place = defined
        .find(" *SCE_RESTRICT sce_out_, sce_forge_algorithm_failure_t *sce_caller_failure_)")
        .unwrap_or_else(|| panic!("the function takes a place and a failure record:\n{defined}"));
    assert!(
        work < place,
        "the work comes before the place the value is written through:\n{defined}"
    );
    for expected in [
        "&sce_work_->sce_call_licenseeCodes.list, &sce_failure_)",
        ".data = sce_work_->mine.items, .len = sce_work_->mine.len }",
        "sce_work_->mine.len = sce_work_->sce_call_licenseeCodes.list.len;",
        "} probe_reach_any_work_t;",
    ] {
        assert!(
            c11.contains(expected),
            "C11: `{expected}` is not found:\n{c11}"
        );
    }
    assert!(!c11.contains("*mine"), "{c11}");
}

/// What `language` writes for the list `seen` of `probe_distinct`: where it holds
/// it, its bound, a loop that walks it, and the append checked against its
/// bound, which a body that declares `may-fail` fails `capacity-exceeded` past.
fn expected(language: Language) -> &'static [&'static str] {
    match language {
        // A local of the body, in the inline storage a body names when its
        // signature names none, its type imported, its append's failure handed
        // on as the failure of the call.
        Language::Rust => &[
            "use sce_forge_runtime::portable::BoundedList;",
            "type SceStorage = ::sce_forge_runtime::portable::Inline;",
            "let mut seen = BoundedList::<i32, 8, SceStorage>::with_capacity(8);",
            "seen.push(",
            ")?;",
            "for &s in seen.iter() {",
        ],
        // A member of the work its caller hands after the arguments and before
        // the place the value is written through, its append bounded by its own
        // array and failing as the call's failure.
        Language::C11 => &[
            "    struct {\n        int32_t items[8];\n        size_t len;\n    } seen;\n} \
             probe_distinct_work_t;",
            "probe_distinct_work_t *sce_work_, int64_t *SCE_RESTRICT sce_out_, \
             sce_forge_algorithm_failure_t *sce_caller_failure_)",
            "sce_work_->seen.len = 0u;",
            "if (sce_work_->seen.len < 8u)",
            "{ sce_work_->seen.items[sce_work_->seen.len++] = sce_item_; }",
            "sce_forge_algorithm_fail(sce_caller_failure_, SCE_FORGE_ALGORITHM_CAPACITY_EXCEEDED); \
             return false;",
            "sce_work_->seen.items[__s_i]",
            // The value an expression reads is taken through `_take`, which is
            // handed the work and hands it on.
            ", probe_distinct_work_t *sce_work_) {",
            "sce_work_, &sce_value_, sce_failure_)",
        ],
        // A local of the body, its elements in the frame and its bound in its type.
        Language::Cpp => &[
            "::SCE::Forge::OwnedList<int32_t, 8, ::SCE::Forge::Inline> seen{};",
            "SCE::Forge::Checked::append(sce_failure_, seen, ",
        ],
        Language::Go => &[
            "seen := make([]int32, 0, 8)",
            "for _, s := range seen {",
            "seen = scealgorithm.Append(&sceFailure, seen, 8, ",
        ],
        // A list of numbers is a `SceListBuf`, whose import the body needs although
        // the function returns a number.
        Language::Kotlin => &[
            "import com.sce.forge.runtime.SceListBuf",
            "val seen = SceListBuf(8)",
            "for (sceAt_s in 0 until seen.size) {",
            "seen.add(com.sce.forge.runtime.SceChecked.roomFor<Int>(seen.size, 8, ",
        ],
        Language::Python => &[
            "seen: list[",
            "for s in seen:",
            "sce_algorithm.append(seen, 8, ",
        ],
        Language::Swift => &[
            "seen.reserveCapacity(8)",
            "for s in seen {",
            "try Checked.append(&seen, 8, ",
        ],
    }
}

/// Each backend that generates algorithms holds the list `probe_distinct` builds
/// and does not return where it holds a working list, and checks each append
/// against its bound. Red if the parser refuses it
/// (`judge_buffers_beside_no_output`), if the work of a body that writes into no
/// destination is not handed after its arguments (`c11_value_work`), or if the
/// Rust or Kotlin arm of `runtime_imports` for a working list beside no output
/// imports nothing.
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

/// A C11 body holds the work of each algorithm it calls that holds one, as a
/// member of its own work, and hands it to the call after the arguments; a body
/// that holds work only through the call it makes holds work all the same, and
/// its caller holds that work in turn, however deep the calls go. Red if a
/// caller holds no work for the algorithm it calls (the `called` members of
/// `c11_work_typedef`, or the storage `render_algorithm` hands the call), or if
/// whether an algorithm holds work is read from its own body alone
/// (`static_imports::holds_work`, which `lib.rs` reads into the import).
#[test]
fn a_c11_caller_holds_and_hands_the_work_of_the_algorithm_it_calls() {
    let dir = fixture();
    for (caller, callee, alias) in [
        ("probe_twice", "probe_distinct", "distinct"),
        ("probe_thrice", "probe_twice", "twice"),
    ] {
        let c11 = text(&dir, caller, Language::C11);
        for expected in [
            format!(
                "    struct {{\n        {callee}_work_t work;\n    }} sce_call_{alias};\n}} \
                 {caller}_work_t;"
            ),
            format!(
                "{caller}_work_t *sce_work_, int64_t *SCE_RESTRICT sce_out_, \
                 sce_forge_algorithm_failure_t *sce_caller_failure_)"
            ),
            format!("{callee}_take(&sce_failure_, "),
            format!(", &sce_work_->sce_call_{alias}.work)"),
        ] {
            assert!(
                c11.contains(&expected),
                "{caller}: `{expected}` is not found:\n{c11}"
            );
        }
    }
}

/// `xs` held in a working list of `seen` elements, of a body that declares no
/// `may-fail`: the walk of `xs`, whose parameter states 4, makes at most 4 rounds
/// of one append each, so the list reaches at most 4 elements.
fn kept(seen: u32) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="algorithm" name="probe_kept" version="1.0">
  <sce:signature>
    <sce:param name="xs" type="list&lt;int32&gt;[4]"/>
    <sce:return type="uint32"/>
  </sce:signature>
  <sce:body>
    <sce:var name="seen" type="list&lt;int32&gt;[{seen}]"/>
    <sce:foreach item="x" in="xs">
      <sce:append target="seen" expr="x"/>
    </sce:foreach>
    <sce:var name="n" type="uint32" init="len(seen)"/>
    <sce:return expr="n"/>
  </sce:body>
</scxml>
"#
    )
}

/// What `language` makes of `kept(seen)`: every file it writes, as one text, or
/// the refusal of the document.
fn compiled_kept(seen: u32, language: Language) -> Result<String, Located<ForgeError>> {
    let dir = tempfile::tempdir().expect("a scratch directory");
    let path = dir.path().join("probe_kept.scxml");
    std::fs::write(&path, kept(seen)).expect("write the algorithm");
    generated(&path, language).map(joined)
}

/// The bound edge of a list a body that declares no `may-fail` holds and does
/// not return, on every backend that generates algorithms: a list as long as
/// the list the body walks is proven, and the algorithm is written with no
/// failure; one element shorter is refused at the append that can pass it, by
/// `algorithm/append-past-capacity`, the same refusal on every backend. Red if
/// the append of a working list beside no output is let through unproven, or
/// if the parser refuses the list before it is judged.
#[test]
fn a_list_a_body_holds_is_proven_up_to_its_bound_and_refused_one_past_it() {
    for language in emitting_in_part(ForgeKind::Algorithm) {
        let name = language.canonical_name();
        if let Err(refusal) = compiled_kept(4, language) {
            panic!(
                "{name}: a list of the walked list's bound is refused: {}",
                refusal.error
            );
        }
        let refusal = match compiled_kept(3, language) {
            Ok(_) => panic!("{name}: `seen` one element short of the walk is generated"),
            Err(refusal) => refusal,
        };
        let record = refusal.error.to_diagnostics().remove(0);
        let why = refusal.error.to_string();
        assert!(
            matches!(record.code, DiagnosticCode::AlgorithmAppendPastCapacity),
            "{name}: {:?}: {why}",
            record.code
        );
        assert!(
            why.contains(
                "the append of `x` to `seen` is not proven to keep it within its 3 elements"
            ),
            "{name}: {why}"
        );
    }
}

/// A list a body holds whose every append is proven has no failure to hand on
/// (SCE_FORGE.md §4.12), so Rust reads each append through the runtime's
/// `proven::appended` and C11 stops on the branch past the bound the proof
/// leaves unreached, and neither takes a failure record or answers whether it
/// wrote. Red if a body that writes no buffer into its caller's destination
/// has its appends handed on as failures (`working_lists_proven` in
/// `render_algorithm`, read by `rust_appended` and
/// `ReturnChannel::c11_capacity_exceeded`): Rust's `?` in a function that
/// returns no `Result` does not compile, and C11's `return false;` in a function
/// that returns a number answers a value no row expects.
#[test]
fn a_proven_list_a_body_holds_hands_no_failure_on_on_rust_and_c11() {
    let rust = compiled_kept(4, Language::Rust).expect("the proven walk is generated for Rust");
    for written in [
        "use sce_forge_runtime::portable::BoundedList;",
        "sce_forge_runtime::algorithm::proven::appended(seen.push(",
    ] {
        assert!(
            rust.contains(written),
            "Rust: `{written}` is not found:\n{rust}"
        );
    }
    for refused in ["Result<", "?;"] {
        assert!(
            !rust.contains(refused),
            "Rust: `{refused}` is found:\n{rust}"
        );
    }
    let c11 = compiled_kept(4, Language::C11).expect("the proven walk is generated for C11");
    for written in [
        "#include \"sce/portability.h\"",
        "else { SCE_UNREACHED(); }",
        "probe_kept_work_t *sce_work_) {",
    ] {
        assert!(
            c11.contains(written),
            "C11: `{written}` is not found:\n{c11}"
        );
    }
    for refused in ["return false;", "sce_caller_failure_", "sce_out_"] {
        assert!(!c11.contains(refused), "C11: `{refused}` is found:\n{c11}");
    }
}

/// A byte string built where the signature returns a number is refused at
/// its name, as a buffer nothing returns; a list the body holds and returns,
/// where the signature returns a number, is refused at the return. Red if
/// `judge_buffers_beside_no_output` lets a byte string through, or if the
/// `None` arm of `judge_buffer_uses` (`sce-build/src/forge/parser.rs`) lets the
/// return through.
#[test]
fn a_byte_string_nothing_returns_and_a_return_of_the_list_are_refused() {
    let dir = fixture();
    let path = document(&dir, "probe_distinct");
    let built = DISTINCT.replace(
        r#"<sce:var name="seen" type="list&lt;int32&gt;[8]"/>"#,
        r#"<sce:var name="seen" type="list&lt;int32&gt;[8]"/><sce:var name="raw" type="bytes" capacity="4"/>"#,
    );
    assert_ne!(built, DISTINCT, "the probe declares `seen`");
    std::fs::write(&path, &built).expect("write the document");
    let (code, why) = refused(generated(&path, Language::Rust));
    assert!(
        matches!(code, DiagnosticCode::ValidationIncompatibleAttributes),
        "{code:?}: {why}"
    );
    assert!(
        why.contains("buffer 'raw' is declared but the signature does not return"),
        "{why}"
    );

    let returned = DISTINCT.replace(
        r#"<sce:return expr="total"/>"#,
        r#"<sce:return expr="seen"/>"#,
    );
    std::fs::write(&path, &returned).expect("write the document");
    let (code, why) = refused(generated(&path, Language::Rust));
    assert!(
        matches!(code, DiagnosticCode::ValidationIncompatibleAttributes),
        "{code:?}: {why}"
    );
    assert!(
        why.contains("returns the list 'seen'") && why.contains("returns no list"),
        "{why}"
    );
}
