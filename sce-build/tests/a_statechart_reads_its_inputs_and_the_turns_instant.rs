// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// An input a statechart's host provides, and the turn's instant (docs/adr/0172, D1 to D3;
// docs/SCE_ACCEPTED_SUBSET.md §2.15, "An input the host provides" and "The turn's
// instant"): `<data sce:direction="in">` declares a value the host holds, which the
// machine reads and never writes, of a type the host hands by value, with no value of the
// document's; one nothing reads is refused, and an initial value reads neither it nor
// `_x.now_ms`, the instant the turn opened at. Each refusal is the well-formed document
// with one thing changed, so the refusal is the change's and nothing else's.

use std::path::{Path, PathBuf};
use std::process::Command;

use tempfile::tempdir;

fn sce_codegen_bin() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_sce-codegen"))
}

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("sce-build has a parent")
        .to_path_buf()
}

/// Run `sce-codegen --error-format=json <args…> probe.scxml` and return
/// `(exit_ok, output)`.
fn run(args: &[&str], doc: &str) -> (bool, String) {
    let dir = tempdir().expect("tempdir");
    let path = dir.path().join("probe.scxml");
    std::fs::write(&path, doc).expect("write probe");
    let out = Command::new(sce_codegen_bin())
        .arg("--workspace-root")
        .arg(repo_root())
        .arg("--error-format=json")
        .args(args)
        .arg(&path)
        .output()
        .expect("invoke sce-codegen");
    (
        out.status.success(),
        String::from_utf8_lossy(&out.stderr).into_owned() + &String::from_utf8_lossy(&out.stdout),
    )
}

/// A lease kept as docs/adr/0172, D3 writes it: `heard_ms` is the input the host holds,
/// `extra` ends its declaration, `start` is a variable declared after it, and `body`
/// stands in the transition that re-arms the lease. The input is declared on line
/// [`INPUT_LINE`], the variable on line [`START_LINE`], and the body on line
/// [`BODY_LINE`].
fn lease(extra: &str, start: &str, body: &str) -> String {
    format!(
        r#"<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" initial="open" datamodel="sce-static" name="probe">
  <datamodel>
    <data id="heard_ms" sce:type="uint64" sce:direction="in"{extra}/>
    <data id="lease_ms" sce:type="uint64" expr="{start}"/>
  </datamodel>
  <state id="open">
    <onentry><send event="lease.check" id="lease" delayexpr="lease_ms + 'ms'"/></onentry>
    <transition event="lease.check" cond="_x.now_ms &lt; heard_ms + lease_ms" type="internal">
{body}
    </transition>
    <transition event="lease.check" target="closing"/>
  </state>
  <final id="closing"/>
</scxml>
"#
    )
}

const INPUT_LINE: u32 = 5;
const START_LINE: u32 = 6;
const BODY_LINE: u32 = 11;

/// The lazy re-arm: the lease comes due one lease after the instant the peer was last
/// heard, measured from the instant the turn opened at.
const REARM: &str = r#"      <send event="lease.check" id="lease" delayexpr="(heard_ms + lease_ms - _x.now_ms) + 'ms'"/>"#;

/// The document as docs/adr/0172 writes it.
fn well_formed() -> String {
    lease("", "1000", REARM)
}

/// Assert a refusal carries `code` and is placed on `line`.
fn assert_refused_at(out: &str, code: &str, line: u32) {
    let record = out
        .lines()
        .find(|l| l.contains(&format!("\"code\":\"{code}\"")))
        .unwrap_or_else(|| panic!("expected {code}, got:\n{out}"));
    assert!(
        record.contains(&format!("\"line\":{line},"))
            || record.contains(&format!("\"line\":{line}}}")),
        "{code} must be placed on line {line}:\n{record}"
    );
}

/// `doc` is refused by `check` with `code` on `line`.
fn refused_at(doc: &str, code: &str, line: u32) -> String {
    let (ok, out) = run(&["check"], doc);
    assert!(!ok, "expected {code}:\n{out}");
    assert_refused_at(&out, code, line);
    out
}

/// The judge reads an input as a value of its type and `_x.now_ms` as a `uint64`, in a
/// guard and in a `delayexpr`.
#[test]
fn an_input_and_the_turns_instant_are_read_by_the_judge() {
    let (ok, out) = run(&["check"], &well_formed());
    assert!(
        ok,
        "the judge takes an input and the turn's instant:\n{out}"
    );
    for ty in ["int8", "uint16", "int32", "bool"] {
        let doc = well_formed()
            .replace(
                r#"sce:type="uint64" sce:direction="in""#,
                &format!(r#"sce:type="{ty}" sce:direction="in""#),
            )
            .replace(
                "_x.now_ms &lt; heard_ms + lease_ms",
                "_x.now_ms &lt; lease_ms",
            )
            .replace(REARM, r#"      <log expr="heard_ms"/>"#);
        let (ok, out) = run(&["check"], &doc);
        assert!(ok, "an input of {ty} is read as one:\n{out}");
    }
}

/// The instant is a `uint64`: a place of another type does not take it.
#[test]
fn the_turns_instant_is_read_as_a_uint64() {
    let doc = lease(
        "",
        "1000",
        r#"      <if cond="_x.now_ms"><log expr="1"/></if>"#,
    );
    let (ok, out) = run(&["check"], &doc);
    assert!(!ok, "a guard takes a bool, and the instant is none:\n{out}");
    assert!(out.contains("\"code\":\"expression/"), "{out}");
}

/// The host's value is the only one an input holds.
#[test]
fn an_input_takes_no_value_of_the_documents() {
    for (doc, actual) in [
        (lease(r#" expr="0""#, "1000", REARM), Some("0")),
        (
            well_formed().replace(r#"sce:direction="in"/>"#, r#"sce:direction="in">5</data>"#),
            None,
        ),
        (
            well_formed().replace(
                r#"sce:direction="in"/>"#,
                r#"sce:direction="in"><sce:set name="x" expr="1"/></data>"#,
            ),
            None,
        ),
    ] {
        let out = refused_at(&doc, "validation/input-initialized", INPUT_LINE);
        if let Some(actual) = actual {
            assert!(
                out.contains(&format!("\"actual\":\"{actual}\"")),
                "the expression as written is the record's `actual`:\n{out}"
            );
        }
    }
}

/// An input is a fixed-width integer, `bool` or an enum, which the host hands by value.
#[test]
fn an_input_is_of_a_type_its_host_hands_by_value() {
    for written in [
        "string[8]",
        "float64",
        "bytes[4]",
        "list&lt;uint8&gt;[2]",
        "optional&lt;uint64&gt;",
    ] {
        let doc = well_formed().replace(
            r#"sce:type="uint64" sce:direction="in""#,
            &format!(r#"sce:type="{written}" sce:direction="in""#),
        );
        let out = refused_at(&doc, "validation/input-type", INPUT_LINE);
        assert!(
            out.contains("fixed-width integer") && out.contains("enum:<alias>"),
            "the refusal names the accepted types:\n{out}"
        );
    }
}

/// A value has one source: an input names none but its host.
#[test]
fn an_input_has_one_source() {
    for from in ["deployment", "journal"] {
        let doc = lease(&format!(r#" sce:from="{from}""#), "1000", REARM);
        refused_at(&doc, "scxml/static-datamodel-rule", INPUT_LINE);
    }
}

/// Every statement that writes an input, or a place inside one, is refused on its own
/// row, with the place as written as the record's `actual`.
#[test]
fn every_statement_that_writes_an_input_is_refused() {
    for body in [
        r#"      <assign location="heard_ms" expr="1"/>"#,
        r##"      <send event="go" target="#_internal" idlocation="heard_ms"/>"##,
    ] {
        let doc = lease("", "1000", &format!("{REARM}\n{body}"));
        let out = refused_at(&doc, "validation/input-assigned", BODY_LINE + 1);
        assert!(
            out.contains("\"actual\":\"heard_ms\""),
            "the place written is the record's `actual`:\n{out}"
        );
    }
}

/// `_x.now_ms` is the platform's, and no statement writes it.
#[test]
fn no_statement_writes_the_turns_instant() {
    let doc = lease(
        "",
        "1000",
        &format!("{REARM}\n      <assign location=\"_x.now_ms\" expr=\"1\"/>"),
    );
    let (ok, out) = run(&["check"], &doc);
    assert!(!ok, "the turn's instant is written by no statement:\n{out}");
}

/// A turn asks the host for every input, so one nothing reads is refused.
#[test]
fn an_input_nothing_reads_is_refused() {
    let doc = lease("", "1000", r#"      <log expr="lease_ms"/>"#).replace(
        "_x.now_ms &lt; heard_ms + lease_ms",
        "_x.now_ms &lt; lease_ms",
    );
    let out = refused_at(&doc, "validation/input-unread", INPUT_LINE);
    assert!(out.contains("\"actual\":\"heard_ms\""), "{out}");
}

/// The machine is built before any turn opens, so an initial value reads neither an
/// input nor the instant.
#[test]
fn an_initial_value_reads_no_sample_of_a_turn() {
    for start in ["heard_ms", "_x.now_ms", "_x.now_ms + 1"] {
        let doc = lease("", start, REARM);
        let (ok, out) = run(&["check"], &doc);
        assert!(!ok, "an initial value of `{start}` is refused:\n{out}");
        assert_refused_at(&out, "scxml/static-datamodel-rule", START_LINE);
        assert!(out.contains("docs/adr/0172"), "{out}");
    }
}

/// An input is a method of the host interface beside each act, so an act of its name is
/// refused, naming every backend that would declare the two as one.
#[test]
fn an_input_named_as_an_act_is_refused() {
    let doc = well_formed().replace("<onentry>", r#"<onentry><sce:action name="heardMs"/>"#);
    let out = refused_at(&doc, "validation/colliding-code-identifier", INPUT_LINE);
    assert!(
        out.contains("input 'heard_ms'") && out.contains("host action 'heardMs'"),
        "{out}"
    );
}
