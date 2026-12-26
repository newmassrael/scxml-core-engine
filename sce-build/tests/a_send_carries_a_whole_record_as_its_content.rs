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

/// A record of one number the statechart holds, `PAIR`'s first field alone.
const SINGLED: &str = r#"<data id="singled" sce:type="record:Single">
      <sce:set name="left" expr="1"/>
    </data>"#;

/// Whether `sce-codegen` refused with the static data model's rule and said
/// `why`.
fn refused_saying(out: &str, why: &str) -> bool {
    out.contains("scxml/static-datamodel-rule") && out.contains(why)
}

/// Whether `sce-codegen` refused a send whose `content`, as written, gives the
/// `fields` of its event's schema no value, and said nothing else of it.
fn refused_for_leaving_out(out: &str, content: &str, fields: &str) -> bool {
    out.contains("\"code\":\"validation/event-payload-field-missing\"")
        && out.matches("\"code\":\"").count() == 1
        && out.contains(&format!(
            "with {} gives no value for {fields} of the EventSchema",
            content.replace('"', "\\\"")
        ))
}

/// The relay of the administration client: a request that holds a record,
/// forwarded under its own name by `<content expr="_event.data"/>`. The
/// payload is a record of the event's own schema, so it fits, and the record it
/// holds crosses as a composed field by its name.
#[test]
fn a_relay_of_a_payload_that_holds_a_record_carries_it_whole() {
    let (ok, out) = check(&statechart(
        "",
        &relay("policy.create", "policy.create", "_event.data"),
    ));
    assert!(ok, "the payload is a record of the event's schema:\n{out}");
}

/// An answer that holds a record and a list, forwarded whole: the list crosses
/// as a field of the record, as the same pair written as a param does.
#[test]
fn a_relay_of_a_payload_that_holds_a_record_and_a_list_carries_it_whole() {
    let (ok, out) = check(&statechart(
        "",
        &relay("policy.read", "policy.read", "_event.data"),
    ));
    assert!(ok, "the payload is a record of the event's schema:\n{out}");
}

/// A record variable whose record holds a list, sent as the event its schema
/// declares.
#[test]
fn a_record_variable_that_holds_a_list_is_carried_whole() {
    let (ok, out) = check(&statechart(KEPT, &relay("pair.sent", "terms.held", "kept")));
    assert!(ok, "the record is of the event's schema:\n{out}");
}

/// A record within the payload, named by its path, is the data of an event of
/// its schema.
#[test]
fn a_record_named_by_a_path_is_carried_whole() {
    let (ok, out) = check(&statechart(
        "",
        &relay("policy.create", "terms.held", "_event.data.terms"),
    ));
    assert!(
        ok,
        "the record the path names is of the event's schema:\n{out}"
    );
}

/// A record of two fields sent as an event whose schema declares one of them:
/// the second is a field no reader declares, so no delivery of it fits.
#[test]
fn a_record_of_a_field_the_events_schema_does_not_declare_is_refused() {
    let (ok, out) = check(&statechart(
        HELD,
        &relay("pair.sent", "single.sent", "held"),
    ));
    assert!(
        !ok,
        "the record holds a field the schema does not declare:\n{out}"
    );
    assert!(
        refused_saying(&out, "which holds the field `right`"),
        "the refusal names the field:\n{out}"
    );
}

/// A request relayed as another event, whose schema declares other fields: the
/// payload is refused once, naming the first field that schema lacks.
#[test]
fn a_relay_under_a_schema_of_other_fields_is_refused() {
    let (ok, out) = check(&statechart(
        "",
        &relay("policy.create", "policy.read", "_event.data"),
    ));
    assert!(!ok, "the payload is no record of that schema:\n{out}");
    assert!(
        refused_saying(&out, "which holds the field `policy_id`"),
        "the refusal names the field:\n{out}"
    );
}

/// A record of one field sent as an event whose schema declares two: a
/// delivery of it lacks the second.
#[test]
fn a_record_that_lacks_a_field_the_events_schema_declares_is_refused() {
    let (ok, out) = check(&statechart(
        SINGLED,
        &relay("pair.sent", "pair.sent", "singled"),
    ));
    assert!(!ok, "the record lacks a field of the schema:\n{out}");
    assert!(
        refused_for_leaving_out(&out, r#"<content expr="singled">"#, "the field 'right'"),
        "the refusal names the field:\n{out}"
    );
}

/// The item of a `<foreach>` over a list of such records lacks the field as the
/// variable does. Red if a record that is no place of its own is held to the
/// fields it has alone.
#[test]
fn a_loops_item_that_lacks_a_field_the_events_schema_declares_is_refused() {
    let transition = r#"<transition event="pair.sent" type="internal">
      <foreach array="singles" item="one">
        <send event="pair.sent">
          <content expr="one"/>
        </send>
      </foreach>
    </transition>"#;
    let singles = r#"<data id="singles" sce:type="list&lt;record:Single&gt;[2]"/>"#;
    let (ok, out) = check(&statechart(singles, transition));
    assert!(!ok, "the item lacks a field of the schema:\n{out}");
    assert!(
        refused_for_leaving_out(&out, r#"<content expr="one">"#, "the field 'right'"),
        "the refusal names the field:\n{out}"
    );
    let fits = transition.replace(
        r#"<send event="pair.sent">"#,
        r#"<send event="single.sent">"#,
    );
    let (ok, out) = check(&statechart(singles, &fits));
    assert!(ok, "the item is a record of the event's schema:\n{out}");
}

/// A list named whole is no event's data: a typed event is a record of the
/// fields its schema declares, and a list crosses as one of them.
#[test]
fn a_list_named_as_the_content_is_refused() {
    let (ok, out) = check(&statechart(
        "",
        &relay("policy.read", "pair.sent", "_event.data.entitlements"),
    ));
    assert!(!ok, "a list is no record:\n{out}");
    assert!(
        refused_saying(&out, "holds `list"),
        "the refusal names what the place holds:\n{out}"
    );
}

/// One value is no record of the event's fields: sent as an event whose schema
/// declares fields every delivery carries, a record or a number alike, it gives
/// each none, as a send of no pair gives none. Red if one value is refused where
/// the schema holds a composed field alone, and builds a send every receiver
/// refuses where it holds scalars.
#[test]
fn a_value_sent_as_the_event_of_a_schema_of_fields_is_refused() {
    for (event, fields) in [
        ("policy.create", "the fields 'policy_id', 'terms'"),
        ("pair.sent", "the fields 'left', 'right'"),
        ("single.sent", "the field 'left'"),
    ] {
        let (ok, out) = check(&statechart("", &relay("policy.read", event, "relays")));
        assert!(!ok, "one value gives {fields} no value:\n{out}");
        assert!(
            refused_for_leaving_out(&out, r#"<content expr="relays">"#, fields),
            "the refusal names each field and the value:\n{out}"
        );
    }
}

/// So is the text a `<content>` holds inline, which the static data model reads
/// as one string. Under the ECMAScript one the text may spell an object, known
/// when the send runs, so no field of it is asked there.
#[test]
fn a_text_sent_as_the_event_of_a_schema_of_fields_is_refused() {
    let transition = r#"<transition event="policy.read" type="internal">
      <send event="pair.sent"><content>{"left": 1, "right": 2}</content></send>
    </transition>"#;
    let (ok, out) = check(&statechart("", transition));
    assert!(!ok, "one text gives the fields no value:\n{out}");
    assert!(
        refused_for_leaving_out(&out, "<content>", "the fields 'left', 'right'"),
        "the refusal names each field:\n{out}"
    );
    let scripted = statechart("", transition)
        .replace(r#"datamodel="sce-static""#, r#"datamodel="ecmascript""#)
        .replace(r#" sce:type="uint32" expr="0""#, r#" expr="0""#);
    let (ok, out) = check(&scripted);
    assert!(ok, "the text may be an object there:\n{out}");
}

/// An event this document declares no schema for has no field to hold a
/// composed value to, so a list a record holds is refused by name, as the same
/// pair written as a param is.
#[test]
fn a_record_that_holds_a_list_sent_as_an_event_of_no_schema_is_refused() {
    let (ok, out) = check(&statechart(
        KEPT,
        &relay("pair.sent", "terms.copied", "kept"),
    ));
    assert!(!ok, "no schema reads the list:\n{out}");
    assert!(
        refused_saying(&out, "its field `features`"),
        "the refusal names the content's field:\n{out}"
    );
}

/// A send carries its data as `<content>` or as params, never as both: the
/// content model of `<send>` refuses the pair before any datamodel reads it.
#[test]
fn a_content_record_beside_a_param_is_refused() {
    let transition = r#"<transition event="pair.sent" type="internal">
      <send event="pair.sent">
        <param name="left" expr="1"/>
        <content expr="held"/>
      </send>
    </transition>"#;
    let (ok, out) = check(&statechart(HELD, transition));
    assert!(!ok, "a param beside the content:\n{out}");
    assert!(
        out.contains("\"code\":\"validation/unexpected-child-element\"")
            && out.contains("<send> takes <content> or <param> but not both"),
        "{out}"
    );
}

/// A `namelist` name is a pair the send carries as a `<param>` is, so a name
/// the event's schema does not declare is refused as that param's would be.
#[test]
fn a_namelist_name_the_events_schema_does_not_declare_is_refused() {
    let transition = r#"<transition event="pair.sent" type="internal">
      <send event="single.sent" namelist="relays"/>
    </transition>"#;
    let (ok, out) = check(&statechart("", transition));
    assert!(!ok, "the schema declares no field `relays`:\n{out}");
    assert!(
        out.contains("validation/event-payload-field-unknown"),
        "the name is refused as a param's would be:\n{out}"
    );
}
