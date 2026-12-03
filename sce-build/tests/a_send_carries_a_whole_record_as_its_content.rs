// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! A `<send>`'s `<content expr>` that names a record carries the record whole as
//! the event's data (§scxml-5.10: `_event.data` is the value `<content>` gave),
//! and a relay forwards what it took with `<content expr="_event.data"/>`
//! (docs/adr/0086, section 5.2).

use std::path::{Path, PathBuf};
use std::process::Command;

use tempfile::tempdir;

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("sce-build has a parent")
        .to_path_buf()
}

/// A record of terms: a number and a list, so a record that holds it holds a
/// list at depth 2.
const TERMS: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" version="1.0" sce:kind="event-schema" name="probe_terms" sce:event-name="terms.held">
  <datamodel>
    <data id="seats" sce:type="uint32" sce:direction="in"/>
    <data id="features" sce:type="list&lt;string[8]&gt;[4]" sce:direction="in"/>
  </datamodel>
</scxml>
"#;

/// A request that holds a record: an id and the terms.
const CREATE: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" version="1.0" sce:kind="event-schema" name="probe_create" sce:event-name="policy.create">
  <sce:import src="probe_terms.scxml" kind="event-schema" as="Terms"/>
  <datamodel>
    <data id="policy_id" sce:type="uint32" sce:direction="in"/>
    <data id="terms" sce:type="record:Terms" sce:direction="in"/>
  </datamodel>
</scxml>
"#;

/// An answer that holds a record and a list.
const READ: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" version="1.0" sce:kind="event-schema" name="probe_read" sce:event-name="policy.read">
  <sce:import src="probe_terms.scxml" kind="event-schema" as="Terms"/>
  <datamodel>
    <data id="version" sce:type="uint32" sce:direction="in"/>
    <data id="terms" sce:type="record:Terms" sce:direction="in"/>
    <data id="entitlements" sce:type="list&lt;string[8]&gt;[4]" sce:direction="in"/>
  </datamodel>
</scxml>
"#;

/// A record of two numbers.
const PAIR: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" version="1.0" sce:kind="event-schema" name="probe_pair" sce:event-name="pair.sent">
  <datamodel>
    <data id="left" sce:type="uint8" sce:direction="in"/>
    <data id="right" sce:type="uint8" sce:direction="in"/>
  </datamodel>
</scxml>
"#;

/// A record of one number, `PAIR`'s first.
const SINGLE: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" version="1.0" sce:kind="event-schema" name="probe_single" sce:event-name="single.sent">
  <datamodel>
    <data id="left" sce:type="uint8" sce:direction="in"/>
  </datamodel>
</scxml>
"#;

/// Each schema a probe imports, by the file it is written to and the alias the
/// probe imports it under.
const SCHEMAS: [(&str, &str, &str); 5] = [
    ("probe_terms.scxml", "Terms", TERMS),
    ("probe_create.scxml", "Create", CREATE),
    ("probe_read.scxml", "Read", READ),
    ("probe_pair.scxml", "Pair", PAIR),
    ("probe_single.scxml", "Single", SINGLE),
];

/// A `sce-static` statechart that imports every schema of [`SCHEMAS`], holds
/// `data` and is in the state `relaying`, whose content is `transitions`.
fn statechart(data: &str, transitions: &str) -> String {
    let imports: Vec<String> = SCHEMAS
        .iter()
        .map(|(file, alias, _)| {
            format!(r#"  <sce:import kind="event-schema" src="{file}" as="{alias}"/>"#)
        })
        .collect();
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" initial="relaying" datamodel="sce-static" name="probe">
{}
  <datamodel>
    <data id="relays" sce:type="uint32" expr="0"/>
    {data}
  </datamodel>
  <state id="relaying">
    {transitions}
  </state>
</scxml>
"#,
        imports.join("\n")
    )
}

/// `sce-codegen <args> <probe>` over `document` written beside [`SCHEMAS`], and
/// whether it succeeded, with what it said.
fn run(args: &[&str], document: &str) -> (bool, String) {
    let dir = tempdir().expect("tempdir");
    for (file, _, text) in SCHEMAS {
        std::fs::write(dir.path().join(file), text).expect("write a schema");
    }
    let path = dir.path().join("probe.scxml");
    std::fs::write(&path, document).expect("write the probe");
    let out = Command::new(env!("CARGO_BIN_EXE_sce-codegen"))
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

/// `check -l rust` over `document`: the judge of the static data model is one
/// for every backend.
fn check(document: &str) -> (bool, String) {
    run(&["check", "-l", "rust"], document)
}

/// A transition on `event` that sends `sent` with `content` as its
/// `<content expr>`.
fn relay(event: &str, sent: &str, content: &str) -> String {
    format!(
        r#"<transition event="{event}" type="internal">
      <assign location="relays" expr="relays + 1"/>
      <send event="{sent}">
        <content expr="{content}"/>
      </send>
    </transition>"#
    )
}

/// A record of terms the statechart holds, its list empty.
const KEPT: &str = r#"<data id="kept" sce:type="record:Terms">
      <sce:set name="seats" expr="3"/>
    </data>"#;

/// A record of two numbers the statechart holds.
const HELD: &str = r#"<data id="held" sce:type="record:Pair">
      <sce:set name="left" expr="1"/>
      <sce:set name="right" expr="2"/>
    </data>"#;

// What the build did before a content record was judged as the event's data
// whole: a record or a list anywhere in the payload refused, and a record of
// another schema's fields accepted.

/// The relay of the administration client: a request that holds a record,
/// forwarded under its own name by `<content expr="_event.data"/>`.
#[test]
fn a_relay_of_a_payload_that_holds_a_record_is_refused() {
    let (ok, out) = check(&statechart(
        "",
        &relay("policy.create", "policy.create", "_event.data"),
    ));
    assert!(!ok, "the payload holds a record:\n{out}");
    assert!(out.contains("scxml/static-datamodel-rule"), "{out}");
}

/// An answer that holds a record and a list, forwarded whole.
#[test]
fn a_relay_of_a_payload_that_holds_a_record_and_a_list_is_refused() {
    let (ok, out) = check(&statechart(
        "",
        &relay("policy.read", "policy.read", "_event.data"),
    ));
    assert!(!ok, "the payload holds a record and a list:\n{out}");
    assert!(out.contains("scxml/static-datamodel-rule"), "{out}");
}

/// A record variable whose record holds a list, sent as the event its schema
/// declares.
#[test]
fn a_record_variable_that_holds_a_list_is_refused() {
    let (ok, out) = check(&statechart(KEPT, &relay("pair.sent", "terms.held", "kept")));
    assert!(!ok, "the record holds a list:\n{out}");
    assert!(out.contains("scxml/static-datamodel-rule"), "{out}");
}

/// A record of two fields sent as an event whose schema declares one of them:
/// the second is a field no reader declares, and nothing holds the content's
/// fields to the event's schema.
#[test]
fn a_record_of_a_field_the_events_schema_does_not_declare_is_accepted() {
    let (ok, out) = check(&statechart(
        HELD,
        &relay("pair.sent", "single.sent", "held"),
    ));
    assert!(
        ok,
        "no check reads the content's fields against the schema:\n{out}"
    );
}
