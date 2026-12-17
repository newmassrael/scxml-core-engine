// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! `sce-codegen param-bounds` prints the census of the calls of a set of
//! documents (docs/adr/0169, the amendment of 2026-12-17), as text and as JSON.
//! What the census finds is judged by
//! `a_parameters_bound_is_proposed_from_its_callers`; here, that the command
//! reads what it is given and says it.

use std::path::Path;
use std::process::{Command, Output};

/// `probe_label`, whose one parameter `s` states no bound.
const LABEL: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="algorithm" name="probe_label">
  <sce:signature>
    <sce:param name="s" type="string"/>
    <sce:return type="bool"/>
  </sce:signature>
  <sce:body>
    <sce:return expr="s === 'ok'"/>
  </sce:body>
</scxml>
"#;

/// An algorithm that hands `probe_label` a text of at most 8 bytes.
const CALLER: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="algorithm" name="caller">
  <sce:import kind="algorithm" src="probe_label.scxml" as="Label"/>
  <sce:signature>
    <sce:param name="name" type="string[8]"/>
    <sce:return type="bool"/>
  </sce:signature>
  <sce:body>
    <sce:return expr="Label(name)"/>
  </sce:body>
</scxml>
"#;

/// A directory that holds the callee and its caller.
fn documents() -> tempfile::TempDir {
    let dir = tempfile::tempdir().expect("tempdir");
    std::fs::write(dir.path().join("probe_label.scxml"), LABEL).expect("the callee is written");
    std::fs::write(dir.path().join("caller.scxml"), CALLER).expect("the caller is written");
    dir
}

/// `param-bounds` over `path` with `flags`.
fn param_bounds(path: &Path, flags: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_sce-codegen"))
        .arg("param-bounds")
        .arg(path)
        .args(flags)
        .output()
        .expect("spawn sce-codegen")
}

/// The text names the type the parameter may state. Red where the command hands
/// the census no document, or prints none of it.
#[test]
fn the_text_names_the_type_the_parameter_may_state() {
    let dir = documents();
    let output = param_bounds(dir.path(), &[]);
    let text = String::from_utf8_lossy(&output.stdout);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(
        text.contains("type=\"string[8]\": the least bound every call below fits"),
        "{text}"
    );
}

/// `--json` prints the same proposal and its call as members. Red where the
/// flag is not read, or where a member of the census is renamed.
#[test]
fn the_json_holds_the_proposal_and_its_call() {
    let dir = documents();
    let output = param_bounds(dir.path(), &["--json"]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let census: serde_json::Value =
        serde_json::from_slice(&output.stdout).expect("the census is JSON");
    assert_eq!(census["unread"], serde_json::json!([]), "{census}");
    let parameters = census["parameters"].as_array().expect("a list");
    assert_eq!(parameters.len(), 1, "{census}");
    let parameter = &parameters[0];
    assert_eq!(parameter["algorithm"], "probe_label");
    assert_eq!(parameter["param"], "s");
    assert_eq!(parameter["written"], "string");
    assert_eq!(
        parameter["proposal"],
        serde_json::json!({
            "kind": "bound", "written": "string[8]", "value": 8, "limit": null
        })
    );
    assert_eq!(parameter["calls"][0]["argument"], "name");
    assert_eq!(
        parameter["calls"][0]["reading"],
        serde_json::json!({"kind": "at-most", "value": 8, "limit": null})
    );
}

/// A path that is no UTF-8 has no JSON text, and the run is refused. Red where
/// the command prints an empty line for a census it could not write.
#[cfg(target_os = "linux")]
#[test]
fn a_census_json_cannot_hold_is_refused() {
    use std::ffi::OsStr;
    use std::os::unix::ffi::OsStrExt;

    let dir = tempfile::tempdir().expect("tempdir");
    let name = OsStr::from_bytes(b"caller_\xff.scxml");
    std::fs::write(dir.path().join(name), "no document").expect("the file is written");
    let output = param_bounds(dir.path(), &["--json"]);
    assert!(!output.status.success(), "a census not written is refused");
    assert!(
        output.stdout.is_empty(),
        "{}",
        String::from_utf8_lossy(&output.stdout)
    );
    assert!(!output.stderr.is_empty(), "the refusal is said");
}
