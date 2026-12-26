// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// SCE Protocol-Synthesis RFC §5.2 — `<sce:driver href>` + C11 section
// attribute boundary fixture.
//
// Three contracts pinned here:
//
//   1. A top-level `<sce:driver href="..."/>` whose target file exists
//      under the SCXML file's parent directory lowers to a
//      `#include "<resolved>"` line at the top of the emitted C11
//      translation unit — proves the driver/class boundary,
//      where cross-TU symbol verification is delegated
//      to the C compiler.
//
//   2. A `<sce:driver href="missing.h"/>` whose target does NOT exist
//      under the SCXML parent surfaces `mcu/driver-header-not-found`
//      at compile-model time (Stage::Validation), carrying the
//      verbatim href as `actual` and the resolved search root in
//      `key_fragments` so authors can spot the lookup boundary
//      without re-running with `--verbose`.
//
//   3. `platform.c11_section_attribute` set in `deploy.yaml` paired
//      with a non-C11 codegen target (rust / cpp / kotlin / go /
//      python) surfaces `mcu/section-attribute-on-non-mcu-target` at
//      codegen entry — mirrors the extern-emit non-MCU reject
//      pattern so the section directive does not silently
//      disappear on a non-C11 compile. Function-definition prefix
//      application on C11 itself is exercised below (`SCE_SM_FN`
//      emission).

use std::collections::BTreeSet;
use std::fs;
use std::path::PathBuf;

use sce_build::forge::error::ForgeError;
use sce_build::generator::Language;
use sce_build::ForgeCompileOptions;

const FIXTURE_NO_DRIVER: &str = r#"<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0"
       initial="s1" datamodel="ecmascript" name="round_f_alpha">
  <state id="s1">
    <transition event="go" target="s2"/>
  </state>
  <final id="s2"/>
</scxml>
"#;

const FIXTURE_WITH_DRIVER: &str = r#"<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       version="1.0"
       initial="s1" datamodel="ecmascript" name="round_f_alpha">
  <sce:driver href="hal.h"/>
  <state id="s1">
    <transition event="go" target="s2"/>
  </state>
  <final id="s2"/>
</scxml>
"#;

const FIXTURE_DRIVER_MISSING: &str = r#"<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       version="1.0"
       initial="s1" datamodel="ecmascript" name="round_f_alpha">
  <sce:driver href="nonexistent_round_f_alpha_header.h"/>
  <state id="s1">
    <transition event="go" target="s2"/>
  </state>
  <final id="s2"/>
</scxml>
"#;

/// Mock driver header — exists only so `resolve_driver_refs` can confirm
/// filesystem presence. The C11 backend `#include`s the path verbatim;
/// cross-TU symbol verification stays the C compiler's job.
const DRIVER_HEADER_BODY: &str = "/* section-driver test header */\n";

fn repository() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("sce-build has a parent")
        .to_path_buf()
}

fn template_dir() -> PathBuf {
    repository().join("tools/codegen/templates")
}

fn write_scxml(tmp: &tempfile::TempDir, scxml: &str) -> PathBuf {
    let path = tmp.path().join("round_f_alpha.scxml");
    fs::write(&path, scxml).unwrap();
    path
}

#[test]
fn fixture_a_driver_ref_lowers_to_include_directive() {
    let tmp = tempfile::TempDir::new().unwrap();
    let scxml = write_scxml(&tmp, FIXTURE_WITH_DRIVER);
    let hal = tmp.path().join("hal.h");
    fs::write(&hal, DRIVER_HEADER_BODY).unwrap();

    let out = sce_build::compile_scxml_lang_typed(
        scxml.to_str().unwrap(),
        &template_dir(),
        Language::C11,
    )
    .expect("C11 codegen succeeds when driver header resolves");

    let sm_c = out
        .files
        .iter()
        .find(|(name, _)| name.ends_with("_sm.c"))
        .map(|(_, body)| body)
        .expect("C11 codegen emits a *_sm.c file");
    assert!(
        sm_c.contains("#include \"hal.h\"")
            || sm_c.contains(&format!("#include \"{}\"", hal.to_string_lossy())),
        "C11 *_sm.c must #include the resolved driver header. Got:\n{}",
        &sm_c[..sm_c.len().min(400)],
    );
}

#[test]
fn fixture_b_driver_refs_absent_byte_stable_with_existing_fixtures() {
    let tmp = tempfile::TempDir::new().unwrap();
    let scxml = write_scxml(&tmp, FIXTURE_NO_DRIVER);

    let out = sce_build::compile_scxml_lang_typed(
        scxml.to_str().unwrap(),
        &template_dir(),
        Language::C11,
    )
    .expect("C11 codegen succeeds on a baseline fixture without driver refs");

    let sm_c = out
        .files
        .iter()
        .find(|(name, _)| name.ends_with("_sm.c"))
        .map(|(_, body)| body)
        .expect("C11 codegen emits a *_sm.c file");
    // The empty `for d in model.driver_refs` loop is byte-elided by the
    // driver-header template change, so a baseline fixture must not contain
    // any stray `#include` line that wasn't there before.
    let extraneous = sm_c
        .lines()
        .filter(|line| line.trim_start().starts_with("#include") && line.contains("hal.h"))
        .count();
    assert_eq!(
        extraneous, 0,
        "baseline fixture must not gain driver-side #include lines"
    );
}

#[test]
fn fixture_c_missing_driver_header_fires_mcu_diagnostic() {
    let tmp = tempfile::TempDir::new().unwrap();
    let scxml = write_scxml(&tmp, FIXTURE_DRIVER_MISSING);

    let result = sce_build::compile_scxml_lang_typed(
        scxml.to_str().unwrap(),
        &template_dir(),
        Language::C11,
    );
    let err = match result {
        Ok(_) => panic!("missing driver header must surface mcu/driver-header-not-found (got Ok)"),
        Err(e) => e,
    };

    let inner: &ForgeError = &err.error;
    let msg = inner.to_string();
    assert!(
        msg.contains("nonexistent_round_f_alpha_header.h"),
        "diagnostic message must round-trip the verbatim href. Got: {msg}",
    );
    assert!(
        msg.contains("could not be resolved"),
        "diagnostic message must phrase the resolver failure. Got: {msg}",
    );
}

#[test]
fn fixture_d_section_attribute_on_non_mcu_target_rejects() {
    let tmp = tempfile::TempDir::new().unwrap();
    let scxml = write_scxml(&tmp, FIXTURE_NO_DRIVER);

    // Synthesise a minimal `deploy.yaml` carrying
    // `platform.c11_section_attribute` so the orchestrator's
    // The section-attribute reject fires on a non-C11 backend (rust).
    let deploy_yaml = r#"
topology:
  app_device:
    machines:
      app:
        source: round_f_alpha.scxml
        platform:
          class: mcu
          os: bare_metal
          c11_section_attribute:
            class: ".app_code"
"#;
    let deploy_cfg = sce_build::mesh::deploy::parse_deploy_str(deploy_yaml)
        .expect("synthetic deploy.yaml parses");

    let options = ForgeCompileOptions::default();
    let result = sce_build::compile_scxml_with_imports(
        &[&scxml],
        &[],
        &template_dir(),
        Language::Rust,
        &options,
        Some(&deploy_cfg),
    );
    let err = match result {
        Ok(_) => panic!("rust + c11_section_attribute must reject (got Ok)"),
        Err(e) => e,
    };

    let inner: &ForgeError = &err.error;
    let msg = inner.to_string();
    assert!(
        msg.contains("c11_section_attribute") && msg.contains("rust"),
        "diagnostic message must mention the offending backend. Got: {msg}",
    );
}

#[test]
fn fixture_e_section_attribute_emits_macro_and_function_prefix() {
    // Section-attribute path: C11 backend + `platform.c11_section_attribute.class`
    // must (i) emit the `SCE_SM_FN` macro definition with the requested
    // section name, and (ii) prefix every statechart function definition
    // with `SCE_SM_FN`. Author override via pre-include `#define
    // SCE_SM_FN ...` stays open because the macro is `#ifndef`-guarded.
    let tmp = tempfile::TempDir::new().unwrap();
    let scxml = write_scxml(&tmp, FIXTURE_NO_DRIVER);

    let deploy_yaml = r#"
topology:
  app_device:
    machines:
      round_f_alpha:
        source: round_f_alpha.scxml
        platform:
          class: mcu
          os: bare_metal
          c11_section_attribute:
            class: ".app_code"
"#;
    let deploy_cfg = sce_build::mesh::deploy::parse_deploy_str(deploy_yaml)
        .expect("synthetic deploy.yaml parses");

    let options = ForgeCompileOptions::default();
    let outputs = sce_build::compile_scxml_with_imports(
        &[&scxml],
        &[],
        &template_dir(),
        Language::C11,
        &options,
        Some(&deploy_cfg),
    )
    .expect("C11 codegen succeeds when c11_section_attribute is set");

    let sm_c = outputs
        .iter()
        .find_map(|(_basename, out)| out.files.iter().find(|(name, _)| name.ends_with("_sm.c")))
        .map(|(_, body)| body.clone())
        .expect("orchestrator emits a *_sm.c for the C11 fixture");

    assert!(
        sm_c.contains("__attribute__((section(\".app_code\")))"),
        "SCE_SM_FN macro definition must carry the requested section name. \
         Excerpt:\n{}",
        sm_c.lines().take(80).collect::<Vec<_>>().join("\n"),
    );
    assert!(
        sm_c.contains("SCE_SM_FN"),
        "Statechart function definitions must reference SCE_SM_FN at \
         least once (the macro itself is referenced inside its own \
         `#define`, so this assertion is byte-weak; the next assertion \
         counts emit sites). Excerpt:\n{}",
        sm_c.lines().take(80).collect::<Vec<_>>().join("\n"),
    );
    let fn_prefix_count = sm_c.matches("SCE_SM_FN").count();
    assert!(
        fn_prefix_count >= 10,
        "Expected SCE_SM_FN to appear on ≥10 function definition sites \
         (the sourcemap minimal fixture emits ~30 statechart \
         functions). Got {fn_prefix_count}.",
    );
}

// ── IAR toolchain arm ────────────────────────────────────────────

/// Compile the translation unit `unit` of the emitted `files`, with
/// `flags` beside the ones every unit is compiled with, and name each
/// `FUNC` symbol of the object with the section it stands in. Returns
/// `None` when no C compiler is available.
fn sections_of_functions(
    files: &[(String, String)],
    unit: &str,
    flags: &[&str],
) -> Option<Vec<(String, String)>> {
    use std::process::Command;
    let cc = resolve("gcc").or_else(|| resolve("cc"))?;
    let readelf = resolve("readelf")?;

    let tmp = tempfile::TempDir::new().unwrap();
    write_unit(tmp.path(), files);
    let obj = tmp.path().join("unit.o");
    let out = Command::new(&cc)
        .args(["-std=c11", "-c"])
        .args(flags)
        .arg("-I")
        .arg(repository().join("backends/c/runtime/include"))
        .arg("-I")
        .arg(repository().join("backends/c/forge-runtime/include"))
        // The engine a document with a script in it runs on.
        .arg("-I")
        .arg(repository().join("third_party/lua/src"))
        .arg("-I")
        .arg(tmp.path())
        .arg(tmp.path().join(unit))
        .arg("-o")
        .arg(&obj)
        .output()
        .expect("run cc");
    assert!(
        out.status.success(),
        "generated C must compile:\n{}",
        String::from_utf8_lossy(&out.stderr)
    );

    let listed = |flag: &str| {
        let out = Command::new(&readelf)
            .arg(flag)
            .arg(&obj)
            .output()
            .expect("run readelf");
        String::from_utf8_lossy(&out.stdout).into_owned()
    };
    // `[ 4] .app_code  PROGBITS ...`: a section's number, and its name.
    let sections = listed("-SW");
    let section = |number: &str| {
        sections
            .lines()
            .filter_map(|line| line.split_once('[')?.1.split_once(']'))
            .find(|(n, _)| n.trim() == number)
            .and_then(|(_, rest)| rest.split_whitespace().next())
            .map_or_else(|| format!("section {number}"), str::to_string)
    };
    Some(
        listed("-sW")
            .lines()
            .map(|line| line.split_whitespace().collect::<Vec<&str>>())
            .filter(|f| f.len() >= 8 && f[3] == "FUNC")
            .map(|f| (f[7].to_string(), section(f[6])))
            .collect(),
    )
}

/// Every `FUNC` symbol of the emitted translation unit that did not land in
/// `expect_section`. Returns `None` when no C compiler is available.
fn funcs_outside_section(files: &[(String, String)], expect_section: &str) -> Option<Vec<String>> {
    let placed = sections_of_functions(files, "round_f_alpha_sm.c", &[])?;
    assert!(
        placed.iter().any(|(_, section)| section == expect_section),
        "no function stands in `{expect_section}`: {placed:?}"
    );
    Some(
        placed
            .into_iter()
            .filter(|(_, section)| section != expect_section)
            .map(|(name, _)| name)
            .collect(),
    )
}

/// Locate a toolchain binary, searching past `PATH` into the versioned
/// install directories distributions use. See [`sce_build::toolchain`]
/// for why a `PATH`-only probe silently narrows what these tests check.
fn resolve(tool: &str) -> Option<PathBuf> {
    sce_build::toolchain::locate(tool)
}

/// Render every C11 file for `FIXTURE_NO_DRIVER` with the given
/// section class declared in deploy.yaml. Both the `.c` and its `.h`
/// come back because the translation unit includes its own header —
/// compiling the `.c` alone would fail on the include, not on anything
/// this file is testing.
fn render_c11_with_section_files(class: &str) -> Vec<(String, String)> {
    let tmp = tempfile::TempDir::new().unwrap();
    let scxml = write_scxml(&tmp, FIXTURE_NO_DRIVER);
    let deploy_yaml = format!(
        r#"
topology:
  app_device:
    machines:
      round_f_alpha:
        source: round_f_alpha.scxml
        platform:
          class: mcu
          os: bare_metal
          c11_section_attribute:
            class: "{class}"
"#
    );
    let deploy_cfg =
        sce_build::mesh::deploy::parse_deploy_str(&deploy_yaml).expect("deploy.yaml parses");
    let outputs = sce_build::compile_scxml_with_imports(
        &[&scxml],
        &[],
        &template_dir(),
        Language::C11,
        &ForgeCompileOptions::default(),
        Some(&deploy_cfg),
    )
    .expect("C11 codegen succeeds");
    let files: Vec<(String, String)> = outputs
        .iter()
        .flat_map(|(_b, out)| out.files.iter().cloned())
        .collect();
    assert!(
        files.iter().any(|(n, _)| n.ends_with("_sm.c")),
        "a *_sm.c is emitted"
    );
    files
}

/// The `_sm.c` body alone, for the assertions that only read text.
fn render_c11_with_section(class: &str) -> String {
    render_c11_with_section_files(class)
        .into_iter()
        .find(|(n, _)| n.ends_with("_sm.c"))
        .map(|(_, body)| body)
        .expect("a *_sm.c is emitted")
}

/// Write a rendered file set into `dir` and return the `.c` path.
fn write_unit(dir: &std::path::Path, files: &[(String, String)]) -> PathBuf {
    let mut unit = None;
    for (name, body) in files {
        let p = dir.join(name);
        fs::write(&p, body).expect("write generated file");
        if name.ends_with("_sm.c") {
            unit = Some(p);
        }
    }
    unit.expect("a *_sm.c is emitted")
}

#[test]
fn section_placement_selects_the_syntax_the_running_compiler_accepts() {
    // IAR and the GCC family spell function placement differently and
    // neither parses the other's form, so a generated file that
    // committed to one would only build on one. The section NAME is a
    // property of the deployment; the SYNTAX is a property of the
    // compiler, which is why the choice is a `#if` on the compiler's
    // own predefined macro rather than a second deploy.yaml knob that
    // could disagree with the build system.
    let sm_c = render_c11_with_section(".app_code");

    assert!(
        sm_c.contains("#if defined(__IAR_SYSTEMS_ICC__)"),
        "the arm must be selected by IAR's own predefined macro:\n{sm_c}"
    );
    assert!(
        sm_c.contains(r#"#define SCE_SM_FN _Pragma("location=\".app_code\"")"#),
        "IAR arm must place via `#pragma location`, reached through _Pragma \
         so it can live in a macro:\n{sm_c}"
    );
    assert!(
        sm_c.contains(r#"#define SCE_SM_FN __attribute__((section(".app_code")))"#),
        "the GCC/Clang/Keil arm must survive unchanged:\n{sm_c}"
    );
}

#[test]
fn every_emitted_statechart_function_lands_in_the_declared_section() {
    // The macro's documented contract is "every emitted statechart
    // function definition". Two escaped it — `_initial_state` and
    // `_init_impl` — which for an MCU deployment placing code in fast
    // RAM or a protected region is exactly the failure the feature
    // exists to prevent: a stray function outside the region the
    // linker script reserved.
    //
    // Checked against the linker's own view rather than by grepping
    // for the macro, so a function that carries the macro but does not
    // actually get placed would still be caught.
    let files = render_c11_with_section_files(".app_code");
    let Some(escaped) = funcs_outside_section(&files, ".app_code") else {
        eprintln!("SKIP: no gcc/readelf on PATH");
        return;
    };

    // `sce_*` are `static inline` helpers from `sce/types.h`, not
    // emitted statechart functions — they are outside the contract and
    // outside the section by the same token.
    let ours: Vec<&String> = escaped.iter().filter(|n| !n.starts_with("sce_")).collect();
    assert!(
        ours.is_empty(),
        "these emitted statechart functions are outside `.app_code`: {ours:?}"
    );
}

#[test]
fn a_function_a_machines_header_defines_inline_lands_in_the_machines_section() {
    // A door a deployment pays for only where it is called is defined in the
    // header, and which units emit one as a function of its own is the
    // compiler's choice, made anew at each level of optimisation. Kept whole
    // here (`-fkeep-inline-functions`), so every one is judged and not those
    // the machine's own unit happens to call.
    let files = render_c11_with_section_files(".app_code");
    let Some(placed) =
        sections_of_functions(&files, "round_f_alpha_sm.c", &["-fkeep-inline-functions"])
    else {
        eprintln!("SKIP: no gcc/readelf on PATH");
        return;
    };
    let ours: Vec<&(String, String)> = placed
        .iter()
        .filter(|(name, _)| name.starts_with("round_f_alpha_"))
        .collect();
    for door in [
        "round_f_alpha_incarnation",
        "round_f_alpha_hold_incarnation",
        "round_f_alpha_init_with_session_id",
        "round_f_alpha_raise_platform_event",
    ] {
        assert!(
            ours.iter().any(|(name, _)| name == door),
            "`{door}` is not kept, so this judges less than it says: {ours:?}"
        );
    }
    let escaped: Vec<&&(String, String)> = ours
        .iter()
        .filter(|(_, section)| section != ".app_code")
        .collect();
    assert!(
        escaped.is_empty(),
        "these functions of the machine's header are outside `.app_code`: {escaped:?}"
    );
}

/// A machine that runs `round_f_beta` as its child, so its unit includes the
/// child's header and calls the doors that header defines.
const FIXTURE_PARENT: &str = r#"<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0"
       initial="s1" datamodel="ecmascript" name="round_f_alpha">
  <state id="s1">
    <invoke id="kid" type="scxml" src="round_f_beta.scxml"/>
    <transition event="done.invoke.kid" target="s2"/>
  </state>
  <final id="s2"/>
</scxml>
"#;

const FIXTURE_CHILD: &str = r#"<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0"
       initial="b1" datamodel="ecmascript" name="round_f_beta">
  <final id="b1"/>
</scxml>
"#;

#[test]
fn a_child_machines_function_stands_in_the_childs_section_in_its_parents_unit() {
    // The parent's unit includes the child's header, and the deployment placed
    // the two machines in two sections: a door that header defines is the
    // child's, whichever unit it is emitted into, and what the parent runs its
    // children by is the parent's.
    let tmp = tempfile::TempDir::new().unwrap();
    let parent = write_scxml(&tmp, FIXTURE_PARENT);
    let child = tmp.path().join("round_f_beta.scxml");
    fs::write(&child, FIXTURE_CHILD).unwrap();
    let mut files = Vec::new();
    for (document, class) in [(&parent, ".alpha_code"), (&child, ".beta_code")] {
        let out = sce_build::compile_scxml_lang_typed_with_section(
            document.to_str().unwrap(),
            &template_dir(),
            Language::C11,
            None,
            Some(class),
            &sce_build::generator::StatechartCodegenOptions::default(),
        )
        .expect("C11 codegen succeeds");
        files.extend(out.files);
    }
    let Some(placed) =
        sections_of_functions(&files, "round_f_alpha_sm.c", &["-fkeep-inline-functions"])
    else {
        eprintln!("SKIP: no gcc/readelf on PATH");
        return;
    };
    for function in [
        "round_f_beta_hold_incarnation",
        "round_f_alpha_hold_incarnation",
        "round_f_alpha_execute_pending_invokes",
        "round_f_alpha_drive_active_children",
        "round_f_alpha_destroy_active_children",
    ] {
        assert!(
            placed.iter().any(|(name, _)| name == function),
            "the parent's unit defines no `{function}`: {placed:?}"
        );
    }
    let misplaced: Vec<&(String, String)> = functions_of_machines(&files, &placed)
        .into_iter()
        .filter(|(name, section)| {
            let owners = if name.starts_with("round_f_beta_") {
                ".beta_code"
            } else {
                ".alpha_code"
            };
            section != owners
        })
        .collect();
    assert!(
        misplaced.is_empty(),
        "these stand outside the section of the machine they are of: {misplaced:?}"
    );
}

/// The functions of `placed`, the ones a unit of `files` defines, that are a
/// machine's. Not the runtime's, whose headers name theirs `sce_*` and those of
/// the enum generated into them `error_reason_*`. And not a value type's or an
/// algorithm's, which `files` write `static inline` with no machine's placement
/// (a value's constructor, its saved form, the adapter of a call): a unit holds
/// the ones it uses, so no machine's section is theirs.
fn functions_of_machines<'p>(
    files: &[(String, String)],
    placed: &'p [(String, String)],
) -> Vec<&'p (String, String)> {
    let of_values: BTreeSet<&str> = files
        .iter()
        .flat_map(|(_, text)| text.lines())
        .filter_map(|line| line.split_once("static inline "))
        .filter(|(before, _)| !before.contains("_SM_FN"))
        .filter_map(|(_, declared)| declared.split_once('('))
        .filter_map(|(declared, _)| declared.rsplit([' ', '*']).next())
        .collect();
    placed
        .iter()
        .filter(|(name, _)| {
            !name.starts_with("sce_")
                && !name.starts_with("error_reason_")
                && !of_values.contains(name.as_str())
        })
        .collect()
}

#[test]
fn every_function_a_machines_units_define_lands_in_its_section() {
    // What a machine's units define beside its states and its doors is printed
    // away from the templates that print those: the readers and the holders of
    // its events' data, the holds of a slot lent on, the host's half of a typed
    // `<invoke>`, the completion of a seam's call, and the saved unit's doors.
    // Each document is one that has them, and each function named is one only
    // that part defines, so a document that lost the part is seen.
    let placed_there = "-DSCE_SM_FN=__attribute__((section(\".app_code\")))";
    let options = ForgeCompileOptions {
        host_invoker_types: vec!["x-sce-host".to_string()],
        ..ForgeCompileOptions::default()
    };
    let cases: [(&str, &[&str], &str, &[&str]); 5] = [
        (
            "sce-build/tests/fixtures/event_schema/statechart_cross_state_guard.scxml",
            &[],
            "statechart_cross_state_guard_sm.c",
            &[
                "statechart_cross_state_guard_lift_job_completed",
                "statechart_cross_state_guard_lift_payload",
                "statechart_cross_state_guard_event_data_of",
                "statechart_cross_state_guard_payload_keep",
                "statechart_cross_state_guard_admit_job_completed",
                "statechart_cross_state_guard_admit_lent",
                "statechart_cross_state_guard_close_lend",
            ],
        ),
        (
            "tests/forge/conformance/link_events/link_events_gate.scxml",
            &[],
            "link_events_gate_sm.c",
            &[
                "link_events_gate_payload_lent",
                "link_events_gate_data_lent_take",
                "link_events_gate_data_lent_release",
                "link_events_gate_payload_lent_end",
            ],
        ),
        (
            "sce-build/tests/fixtures/host_processor/statechart_host_invoker.scxml",
            &[],
            "statechart_host_invoker_sm.c",
            &[
                "statechart_host_invoker_invoke_perm_result_wire",
                "statechart_host_invoker_complete_invoke_perm",
                "statechart_host_invoker_invoker_of_x_sce_host_adapter",
                "statechart_host_invoker_register_invoker_of_x_sce_host",
                "statechart_host_invoker_execute_pending_invokes",
                "statechart_host_invoker_machine_process_event",
            ],
        ),
        (
            "backends/rust/seam-conformance/documents/shop.scxml",
            &["backends/rust/seam-conformance/documents/stock.scxml"],
            "shop_sm.c",
            &["shop_invoke_reserve_result_wire"],
        ),
        (
            "backends/rust/seam-conformance/documents/shop.scxml",
            &["backends/rust/seam-conformance/documents/stock.scxml"],
            "shop_saved.c",
            &[
                "shop_save_variables",
                "shop_trace_datamodel",
                "shop_save_members",
                "shop_save",
                "shop_judge_members",
                "shop_resume",
                "shop_judge",
                "shop_restore",
            ],
        ),
    ];
    for (document, imports, unit, defined) in cases {
        let document = repository().join(document);
        let imports: Vec<PathBuf> = imports.iter().map(|i| repository().join(i)).collect();
        let files: Vec<(String, String)> = sce_build::compile_scxml_with_imports(
            &[&document],
            &imports.iter().map(PathBuf::as_path).collect::<Vec<_>>(),
            &template_dir(),
            Language::C11,
            &options,
            None,
        )
        .unwrap_or_else(|e| panic!("C11 codegen of {}: {e}", document.display()))
        .into_iter()
        .flat_map(|(_, out)| out.files)
        .collect();
        let flags = [placed_there, "-fkeep-inline-functions"];
        let Some(placed) = sections_of_functions(&files, unit, &flags) else {
            eprintln!("SKIP: no gcc/readelf on PATH");
            return;
        };
        for function in defined {
            assert!(
                placed.iter().any(|(name, _)| name == function),
                "{unit} defines no `{function}`, so this judges less than it says: {placed:?}"
            );
        }
        let escaped: Vec<&(String, String)> = functions_of_machines(&files, &placed)
            .into_iter()
            .filter(|(_, section)| section != ".app_code")
            .collect();
        assert!(
            escaped.is_empty(),
            "these functions of {unit} are outside `.app_code`: {escaped:?}"
        );
    }
}

#[test]
fn the_iar_arm_parses_at_every_emission_site() {
    // `#pragma location` applies to the NEXT declaration, so the macro
    // has to sit at the very start of each declaration — not between
    // the storage class and the return type, where it used to sit for
    // most of the ~60 sites. A single site left in the old position
    // would be a pragma bound to the wrong declaration, or a parse
    // error, on IAR.
    //
    // GCC cannot check `location`'s semantics, but it can check that
    // the arm is well-formed C in every position it appears, which is
    // what the normalization actually put at risk.
    use std::process::Command;
    let Some(cc) = resolve("gcc").or_else(|| resolve("cc")) else {
        eprintln!("SKIP: no gcc/cc on PATH");
        return;
    };
    let files = render_c11_with_section_files(".app_code");
    let tmp = tempfile::TempDir::new().unwrap();
    let src = write_unit(tmp.path(), &files);
    let runtime_inc = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .join("backends/c/runtime/include");

    let out = Command::new(&cc)
        .args([
            "-std=c11",
            "-Wall",
            "-Wextra",
            "-Werror",
            "-Wno-unknown-pragmas",
            "-D__IAR_SYSTEMS_ICC__=9",
            "-fsyntax-only",
        ])
        .arg("-I")
        .arg(&runtime_inc)
        .arg("-I")
        .arg(tmp.path())
        .arg(&src)
        .output()
        .expect("run cc");
    assert!(
        out.status.success(),
        "the IAR arm must be well-formed C at every emission site:\n{}",
        String::from_utf8_lossy(&out.stderr)
    );
}

#[test]
fn a_section_name_that_would_escape_the_string_literal_is_rejected() {
    // The name lands in a plain C string on the GCC family and in a
    // string-inside-a-string on IAR. A quote closes one of them, and
    // the IAR form is where it is least visible — the generated file
    // would carry a `_Pragma` whose argument silently ends early.
    let tmp = tempfile::TempDir::new().unwrap();
    let scxml = write_scxml(&tmp, FIXTURE_NO_DRIVER);
    let deploy_yaml = r#"
topology:
  app_device:
    machines:
      round_f_alpha:
        source: round_f_alpha.scxml
        platform:
          class: mcu
          os: bare_metal
          c11_section_attribute:
            class: ".app\"code"
"#;
    let deploy_cfg =
        sce_build::mesh::deploy::parse_deploy_str(deploy_yaml).expect("deploy.yaml parses");
    let result = sce_build::compile_scxml_with_imports(
        &[&scxml],
        &[],
        &template_dir(),
        Language::C11,
        &ForgeCompileOptions::default(),
        Some(&deploy_cfg),
    );
    let Err(err) = result else {
        panic!("a quote in the section name must not reach the emitted file");
    };
    let text = err.to_string();
    assert!(
        text.contains("double quote") && text.contains("section name"),
        "diagnostic must name the offending character, got: {text}"
    );
}
