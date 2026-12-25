// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! A value generated C11 and Swift write out of the data model stands within the bound
//! a value leaves its script engine at (docs/adr/0246, D2).
//!
//! # What was wrong
//!
//! These two lanes never copy a value out of Lua: the shared library's `JSON.stringify`
//! writes its text inside the engine and only the text leaves. The bound every other lane
//! holds in its copy had no place there, so a value of 65 levels was sent, and its
//! receiver, whose reader stops at 64, was handed a text where the author had sent a
//! value. Everywhere else that `<param>` is `error.execution`.
//!
//! # What this holds
//!
//! The generated chunk asks `_sce_engine.JSON._carried_out` around each expression whose
//! value it writes: what that function answers is `shared_lua_assets`' to hold. Each value
//! of the document below is read by one element alone, so a site that writes its value
//! without asking is named by the variable it reads.

use std::path::{Path, PathBuf};
use std::process::Command;

use tempfile::tempdir;

/// The question, as the generated chunk asks it of an expression in parentheses.
const CARRIED_OUT: &str = "_sce_engine.JSON._carried_out(";

/// A machine that sends a value out of its data model by each element that carries one,
/// with `also` among the children of its first state.
fn document(also: &str) -> String {
    let data: String = [
        "sent_name",
        "sent_pair",
        "sent_place",
        "sent_content",
        "sent_text",
        "served_pair",
        "run_name",
        "run_pair",
        "run_content",
        "child_pair",
        "done_pair",
        "done_content",
    ]
    .iter()
    .map(|id| format!("    <data id=\"{id}\" expr=\"1\"/>\n"))
    .collect();
    format!(
        r##"<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="s"
       datamodel="ecmascript" name="probe">
  <datamodel>
{data}  </datamodel>
  <state id="s">
    <onentry>
      <send event="a" target="#_internal" namelist="sent_name">
        <param name="p" expr="sent_pair"/>
        <param name="q" location="sent_place"/>
      </send>
      <send event="b" target="#_internal"><content expr="sent_content"/></send>
      <send event="c" target="#_internal"><content>sent_text + 1</content></send>
      <send event="d" type="x-sce-host"><param name="p" expr="served_pair"/></send>
    </onentry>
    <invoke type="x-app-host" id="job" namelist="run_name">
      <param name="r" expr="run_pair"/>
    </invoke>
{also}    <transition event="go" target="t"/>
  </state>
  <state id="t">
    <invoke type="x-app-host" id="body"><content expr="run_content"/></invoke>
    <transition event="go" target="outer"/>
  </state>
  <state id="outer" initial="inner">
    <state id="inner"><transition event="go" target="closed"/></state>
    <final id="closed"><donedata><param name="d" expr="done_pair"/></donedata></final>
    <transition event="done.state.outer" target="ended"/>
  </state>
  <final id="ended"><donedata><content expr="done_content"/></donedata></final>
</scxml>
"##
    )
}

/// The file `file` that `sce-codegen generate -l language` writes for `doc`, whose host
/// serves `x-sce-host` sends and runs `x-app-host` invocations.
fn generated(language: &str, file: &str, doc: &str) -> String {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("sce-build has a parent")
        .to_path_buf();
    let dir = tempdir().expect("tempdir");
    let path = dir.path().join("probe.scxml");
    std::fs::write(&path, doc).expect("write the machine");
    let out_dir = tempdir().expect("tempdir");
    let out = Command::new(PathBuf::from(env!("CARGO_BIN_EXE_sce-codegen")))
        .arg("--workspace-root")
        .arg(root)
        .arg("generate")
        .arg(&path)
        .args(["-l", language])
        .args(["--host-processor", "x-sce-host"])
        .args(["--host-invoker", "x-app-host"])
        .arg("-o")
        .arg(out_dir.path())
        .output()
        .expect("invoke sce-codegen");
    assert!(
        out.status.success(),
        "the machine generates for {language}:\n{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    std::fs::read_to_string(out_dir.path().join(file)).expect("the machine is a file of the run")
}

/// A C11 machine evaluates each value in the chunk that writes it, so the question stands
/// around the expression itself.
#[test]
fn a_c11_machine_asks_the_bound_of_every_value_it_writes() {
    let source = generated("c11", "probe_sm.c", &document(""));
    let mut faults = Vec::new();
    for read in [
        "sent_name",
        "sent_pair",
        "sent_place",
        "sent_content",
        "served_pair",
        "run_name",
        "run_pair",
        "run_content",
        "done_pair",
        "done_content",
    ] {
        let value = format!("({read})");
        let sites: Vec<usize> = source.match_indices(&value).map(|(at, _)| at).collect();
        if sites.is_empty() {
            faults.push(format!("`{read}` is evaluated nowhere"));
        }
        for at in sites {
            if !source[..at].ends_with(CARRIED_OUT) {
                let line = source[..at].matches('\n').count() + 1;
                faults.push(format!(
                    "line {line} writes `{read}` at any depth: {}",
                    source.lines().nth(line - 1).unwrap_or_default().trim()
                ));
            }
        }
    }
    assert!(faults.is_empty(), "{}\n{source}", faults.join("\n"));
    // The inline `<content>` that is an expression is lowered to a call, so it is told by
    // the writer that no value reaches without the question.
    assert!(
        source.contains("sent_text") && !source.contains("JSON.stringify(("),
        "a `<content>` is written at any depth:\n{source}"
    );
}

/// A Swift machine evaluates each value through one of three functions, so the question
/// stands in each of them and every element calls one.
#[test]
fn a_swift_machine_asks_the_bound_of_every_value_it_writes() {
    let child = r#"    <invoke type="scxml" id="child">
      <param name="handed" expr="child_pair"/>
      <content>
        <scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="k"
               datamodel="ecmascript">
          <datamodel><data id="handed"/></datamodel>
          <state id="k"/>
        </scxml>
      </content>
    </invoke>
"#;
    let machine = generated("swift", "probe_sm.swift", &document(child));
    let mut faults = Vec::new();
    for (reader, asks) in [
        (
            "evaluateJSON",
            r#""_sce_engine.JSON.stringify(_sce_engine.JSON._carried_out((\(expression))))""#,
        ),
        (
            "evaluateSeed",
            r#""_scxml_seed_value", as: "_sce_engine.JSON._carried_out((\(expression)))""#,
        ),
        (
            "evaluateWire",
            r#""_scxml_wire_value", as: "_sce_engine.JSON._carried_out((\(expression)))""#,
        ),
    ] {
        if !machine.contains(asks) {
            faults.push(format!("`{reader}` writes a value at any depth"));
        }
    }
    for (read, by) in [
        ("sent_name", "evaluateJSON"),
        ("sent_pair", "evaluateJSON"),
        ("sent_place", "evaluateJSON"),
        ("sent_content", "evaluateJSON"),
        ("served_pair", "evaluateWire"),
        ("run_name", "evaluateWire"),
        ("run_pair", "evaluateWire"),
        ("child_pair", "evaluateSeed"),
        ("done_pair", "evaluateJSON"),
        ("done_content", "evaluateJSON"),
    ] {
        if !machine.contains(&format!("{by}(\"{read}\")")) {
            faults.push(format!("`{read}` is not read by `{by}`"));
        }
    }
    assert!(faults.is_empty(), "{}\n{machine}", faults.join("\n"));
}
