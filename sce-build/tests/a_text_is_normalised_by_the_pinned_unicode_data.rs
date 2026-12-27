// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A document normalises a text and tests it by the pinned Unicode data (docs/adr/0149, D5;
//! docs/adr/0188): on Rust, `nfc(t)` and `nfkc(t)` are written into a text whose bound is the
//! bound of `t` times the form's growth, the growth of NFKC the pin's; `is_nfc`, `is_nfkc` and
//! `is_stabilized` answer a `bool`; the unit declares the Unicode version it was built against
//! and asserts it is the runtime's. Every other lane, and the Interpreter, refuses each by name.
//!
//! What turns each test red:
//!
//! * `a_normal_form_is_written_into_a_text_of_its_operands_bound_times_its_growth`: a bound not
//!   multiplied by the growth (`TextBound::times`, the rule of `text_bound`), a growth not read
//!   from the runtime, or a store into a place of that bound that is checked instead of proven.
//! * `a_test_of_a_text_answers_a_bool`: a test not dispatched to its own function.
//! * `a_lane_that_serves_no_normal_form_refuses_one_by_name`: a lane that lets a normal form reach
//!   its emitter.
//! * `a_unit_that_normalises_declares_the_pins_version`: a normal form printed without the items
//!   of the unit's Unicode version.

use std::path::{Path, PathBuf};
use std::process::Command;

use sce_build::generator::Language;
use tempfile::tempdir;

const PIN: &str = include_str!("../../unicode/pin.toml");

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("sce-build has a parent")
        .to_path_buf()
}

/// A `sce-static` statechart that assigns `out`, of type `out_type`, the value of `call`, which
/// reads `name`, a text of 32 bytes.
fn statechart(out_type: &str, call: &str) -> String {
    let initial = if out_type == "bool" { "false" } else { "''" };
    // The expression is an attribute's value, so its `&` and `<` are written
    // as XML writes them there.
    let call = call.replace('&', "&amp;").replace('<', "&lt;");
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" initial="idle" datamodel="sce-static" name="normal_probe">
  <datamodel>
    <data id="name" sce:type="string[32]" expr="''"/>
    <data id="out" sce:type="{out_type}" expr="{initial}" sce:direction="out"/>
  </datamodel>
  <state id="idle">
    <transition event="check" type="internal">
      <assign location="out" expr="{call}"/>
    </transition>
  </state>
</scxml>
"#
    )
}

/// Every file under `dir`, one after another.
fn written_under(dir: &Path) -> String {
    let mut written = String::new();
    let mut pending = vec![dir.to_path_buf()];
    while let Some(at) = pending.pop() {
        for entry in std::fs::read_dir(&at).expect("read a directory").flatten() {
            let path = entry.path();
            if path.is_dir() {
                pending.push(path);
            } else if let Ok(text) = std::fs::read_to_string(&path) {
                written.push_str(&text);
            }
        }
    }
    written
}

/// `sce-codegen <command> <document>`: whether it succeeded, what it said, and every file it wrote.
fn codegen(command: &[&str], document: &str) -> (bool, String, String) {
    let dir = tempdir().expect("tempdir");
    let path = dir.path().join("normal_probe.scxml");
    std::fs::write(&path, document).expect("write the statechart");
    let out = dir.path().join("out");
    std::fs::create_dir_all(&out).expect("an output directory");
    let mut run = Command::new(env!("CARGO_BIN_EXE_sce-codegen"));
    run.arg("--workspace-root")
        .arg(repo_root())
        .arg("--error-format=json")
        .args(command);
    if command.first() == Some(&"generate") {
        run.arg("-o").arg(&out);
    }
    let output = run.arg(&path).output().expect("invoke sce-codegen");
    (
        output.status.success(),
        String::from_utf8_lossy(&output.stderr).into_owned()
            + &String::from_utf8_lossy(&output.stdout),
        written_under(&out),
    )
}

/// The Rust unit of the statechart that assigns `call` to an `out` of `out_type`.
fn rust_unit(out_type: &str, call: &str) -> String {
    let (ok, said, written) = codegen(&["generate", "-l", "rust"], &statechart(out_type, call));
    assert!(
        ok,
        "{call} into a {out_type} is generated for Rust:\n{said}"
    );
    written
}

/// The growth of NFKC the pin names.
fn pinned_nfkc_growth() -> u64 {
    let pin: toml::Table = PIN.parse().expect("unicode/pin.toml is TOML");
    pin["normalization"]["nfkc_growth"]
        .as_integer()
        .and_then(|growth| u64::try_from(growth).ok())
        .expect("unicode/pin.toml names [normalization] nfkc_growth")
}

#[test]
fn a_normal_form_is_written_into_a_text_of_its_operands_bound_times_its_growth() {
    let bound = 32 * pinned_nfkc_growth();
    let unit = rust_unit(&format!("string[{bound}]"), "nfkc(name)");
    for printed in [
        format!("::sce_forge_runtime::portable::SceString::<{bound}, SceStorage>::written("),
        "::core::ops::Deref::deref(&".to_string(),
        "::sce_forge_runtime::regexp::nfkc)".to_string(),
        // A place of the normal form's bound is proven to hold it, and takes it
        // where it stands (docs/adr/0175, amendment of 2026-12-09).
        format!("self.v_out.assign_within::<{bound}>("),
    ] {
        assert!(
            unit.contains(&printed),
            "the unit holds `{printed}`:\n{unit}"
        );
    }

    let unit = rust_unit("string[96]", "nfc(name)");
    for printed in [
        "::sce_forge_runtime::portable::SceString::<96, SceStorage>::written(",
        "::sce_forge_runtime::regexp::nfc)",
        "self.v_out.assign_within::<96>(",
    ] {
        assert!(
            unit.contains(printed),
            "the unit holds `{printed}`:\n{unit}"
        );
    }

    // A place smaller than the normal form's bound takes it by a checked store, never one the
    // build calls proven.
    let unit = rust_unit("string[64]", "nfkc(name)");
    assert!(
        unit.contains(&format!("SceString::<{bound}, SceStorage>::written(")),
        "the normal form is written at its own bound:\n{unit}"
    );
    assert!(
        !unit.contains(&format!("::within::<{bound}>(")),
        "a text of {bound} bytes is not proven to fit 64:\n{unit}"
    );
}

#[test]
fn a_test_of_a_text_answers_a_bool() {
    let unit = rust_unit(
        "bool",
        "is_stabilized(name) && is_nfkc(name) && !is_nfc(name)",
    );
    for function in ["is_stabilized", "is_nfkc", "is_nfc"] {
        let call = format!("::sce_forge_runtime::regexp::{function}(::core::ops::Deref::deref(&");
        assert!(unit.contains(&call), "the unit holds `{call}`:\n{unit}");
    }
    assert!(
        !unit.contains("::written("),
        "a test writes no text:\n{unit}"
    );
}

#[test]
fn a_lane_that_serves_no_normal_form_refuses_one_by_name() {
    for (out_type, call, name, record) in [
        ("string[96]", "nfc(name)", "nfc", "docs/adr/0149, D5"),
        ("string[352]", "nfkc(name)", "nfkc", "docs/adr/0188, D1"),
        (
            "bool",
            "is_stabilized(name)",
            "is_stabilized",
            "docs/adr/0188, D2",
        ),
    ] {
        let document = statechart(out_type, call);
        for lang in Language::ALL {
            let lane = lang.canonical_name();
            let (ok, said, _) = codegen(&["generate", "-l", lane], &document);
            if *lang == Language::Rust {
                assert!(ok, "rust serves {name}:\n{said}");
            } else {
                assert!(
                    !ok && said.contains(&format!("`{name}`"))
                        && said.contains("\"code\":\"codegen/text-facility-not-served\"")
                        && said.contains("the lanes that serve it are rust")
                        && said.contains(record),
                    "{lane} refuses {name} by name:\n{said}"
                );
            }
        }
        let (ok, said, _) = codegen(&["lower"], &document);
        assert!(
            !ok && said.contains("on the Interpreter lane"),
            "the Interpreter refuses {name} by name:\n{said}"
        );
    }
}

#[test]
fn a_unit_that_normalises_declares_the_pins_version() {
    let pin: toml::Table = PIN.parse().expect("unicode/pin.toml is TOML");
    let version = pin["versions"]["unicode"]
        .as_str()
        .expect("unicode/pin.toml names the Unicode version");
    for (out_type, call) in [
        ("string[352]", "nfkc(name)"),
        ("bool", "is_stabilized(name)"),
    ] {
        let unit = rust_unit(out_type, call);
        let declared = format!("const UNICODE_VERSION: &str = \"{version}\"");
        assert!(
            unit.contains(&declared),
            "the unit of {call} declares `{declared}`:\n{unit}"
        );
        assert!(
            unit.contains(
                "const _: () = assert!(::sce_forge_runtime::regexp::is_unicode_version(UNICODE_VERSION)"
            ) && unit.contains(
                "a unit built against one Unicode version normalises on a runtime of another"
            ),
            "the unit of {call} asserts the runtime's version is its own:\n{unit}"
        );
    }
}
