// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! A `<send>` carries a value into a field of `regexp[N]` only if it is one
//! (docs/adr/0149, D3): the build holds the value where it is written, as the
//! receiver's decode would hold it where it arrives.
//!
//! # What is held
//!
//! * A string literal is read by RFC 9485's grammar and counted when the
//!   machine is built: one past the field's bytes, one the grammar stops in and
//!   one whose automaton passes `regexp_nfa_states` are refused where they are
//!   written, and one that is a regular expression of the field's type is sent.
//! * A place is sent when its type fits the field's: a regular expression of
//!   the payload the transition is on is passed on, and a text is no regular
//!   expression, and is refused.

use std::path::{Path, PathBuf};
use std::process::Command;

use tempfile::tempdir;

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("sce-build has a parent")
        .to_path_buf()
}

/// The schema of `rule.set`: one regular expression of at most 16 bytes.
const RULE: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" version="1.0" sce:kind="event-schema" name="event_rule" sce:event-name="rule.set">
  <datamodel>
    <data id="pattern" sce:type="regexp[16]" sce:direction="in"/>
  </datamodel>
</scxml>
"#;

/// A statechart that holds the text `t` and, on each `rule.set` while `t` is
/// its first text, sends `rule.set` to itself with `pattern` written as `expr`:
/// under a condition, so that it is no loop without end (docs/adr/0169, D2).
fn sender(expr: &str) -> String {
    format!(
        r##"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" initial="idle" datamodel="sce-static" name="rule_sender">
  <sce:import kind="event-schema" src="event_rule.scxml" as="Rule"/>
  <datamodel>
    <data id="t" sce:type="string[8]" expr="'x'"/>
  </datamodel>
  <state id="idle">
    <transition event="rule.set" cond="t === 'x'" target="idle">
      <send event="rule.set" target="#_internal">
        <param name="pattern" expr="{expr}"/>
      </send>
    </transition>
  </state>
</scxml>
"##
    )
}

/// `sce-codegen check -l rust` over the sender of `expr`, written beside the
/// schema, and whether it succeeded, with what it said.
fn check(expr: &str) -> (bool, String) {
    let dir = tempdir().expect("tempdir");
    std::fs::write(dir.path().join("event_rule.scxml"), RULE).expect("write the schema");
    let path = dir.path().join("rule_sender.scxml");
    std::fs::write(&path, sender(expr)).expect("write the document");
    let out = Command::new(env!("CARGO_BIN_EXE_sce-codegen"))
        .arg("--workspace-root")
        .arg(repo_root())
        .arg("--error-format=json")
        .args(["check", "-l", "rust"])
        .arg(&path)
        .output()
        .expect("invoke sce-codegen");
    (
        out.status.success(),
        String::from_utf8_lossy(&out.stderr).into_owned() + &String::from_utf8_lossy(&out.stdout),
    )
}

/// What every refusal names: the rule, and the field and the schema that reads it.
fn refused(expr: &str, why: &str) {
    let (ok, out) = check(expr);
    assert!(!ok, "`{expr}` is refused:\n{out}");
    assert!(out.contains("scxml/static-datamodel-rule"), "{out}");
    assert!(
        out.contains(
            "the schema `event_rule` this document declares `rule.set` by reads it as its field \
             `pattern`, a `regexp[16]`"
        ),
        "{out}"
    );
    assert!(out.contains(why), "expected `{why}` in:\n{out}");
}

/// Pinned by `Judge::regexp_param` (`sce-build/src/forge/static_datamodel.rs`):
/// a literal of the field's type, and a regular expression of the payload the
/// transition is on, are sent.
#[test]
fn a_regexp_of_the_fields_type_is_sent() {
    for expr in ["'a+(b|c)'", "_event.data.pattern"] {
        let (ok, out) = check(expr);
        assert!(
            ok,
            "`{expr}` is a regular expression of the field's type:\n{out}"
        );
    }
}

/// Pinned by the literal's check in `Judge::regexp_param`: its bytes, then
/// RFC 9485's grammar, then the states of its automaton.
#[test]
fn a_literal_that_is_no_regexp_of_the_fields_type_is_refused_where_it_is_written() {
    refused(
        "'abcdefghijklmnopq'",
        "the literal is 17 UTF-8 bytes, past the 16 its type holds",
    );
    refused(
        "'(a'",
        "the literal is no I-Regexp (RFC 9485): its grammar stops at byte 2",
    );
    refused("'(a{99}){99}'", "past the 1024 its type holds");
}

/// Pinned by the fit `Judge::regexp_param` asks of the place's type and the
/// field's: a text is no regular expression.
#[test]
fn a_text_is_refused_where_a_regexp_is_read() {
    refused(
        "t",
        "a delivery of it may not be a regular expression of that type",
    );
}
