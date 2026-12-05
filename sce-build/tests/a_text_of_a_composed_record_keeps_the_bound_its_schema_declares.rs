// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! A text a `sce-static` statechart reads keeps the bound its declaration states,
//! wherever the record that declares it is held and whatever else that record holds
//! (docs/adr/0086, section 6): the bound of a place is read from the type the one
//! walk of the value type gives it, the same walk that types the place.
//!
//! # What was wrong
//!
//! The bound of a text an expression reads (what a `<sce:lift text>` asks for, what
//! a `<sce:render>` hole and a sent `<param>` are held to) was read from the view of
//! each schema as one entry per field, which a schema that holds a list or a record
//! has none of. So the `string[128]` `semver` of a payload that also held a record
//! and a list had no bound, and `<sce:lift text="_event.data.semver">` was refused
//! as "names a text with no bound"; so was the `semver` of a loop's item of a record
//! that holds a list, and a text of a record the payload holds at any depth.

use sce_build::forge::error::{ForgeError, Located};
use sce_build::model::SCXMLModel;
use tempfile::tempdir;

/// A record the upgrade's payload holds: one bounded text.
const REACHER: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="event-schema" name="probe_reacher" sce:event-name="probe.reacher">
  <datamodel>
    <data id="user_id" sce:type="string[36]" sce:direction="in"/>
  </datamodel>
</scxml>
"#;

/// A record that holds a list beside a bounded text.
const ENTRY: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="event-schema" name="probe_entry" sce:event-name="probe.entry">
  <datamodel>
    <data id="semver" sce:type="string[128]" sce:direction="in"/>
    <data id="constraints" sce:type="list&lt;string[64]&gt;[4]" sce:direction="in"/>
  </datamodel>
</scxml>
"#;

/// The event a statechart is asked on: a bounded text beside a record, a list of
/// texts and a list of records that each hold a list.
const UPGRADE: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="event-schema" name="probe_upgrade" sce:event-name="index.upgrade">
  <sce:import kind="event-schema" src="probe_reacher.scxml" as="Reacher"/>
  <sce:import kind="event-schema" src="probe_entry.scxml" as="Entry"/>
  <datamodel>
    <data id="semver" sce:type="string[128]" sce:direction="in"/>
    <data id="reacher" sce:type="record:Reacher" sce:direction="in"/>
    <data id="held" sce:type="list&lt;string[64]&gt;[4]" sce:direction="in"/>
    <data id="entries" sce:type="list&lt;record:Entry&gt;[4]" sce:direction="in"/>
    <data id="remark" sce:type="optional&lt;string[32]&gt;" sce:direction="in"/>
  </datamodel>
</scxml>
"#;

/// The record a text is lifted into.
const ANSWER: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="event-schema" name="probe_answer" sce:event-name="probe.answer">
  <datamodel>
    <data id="title" sce:type="string[16]" sce:direction="in"/>
  </datamodel>
</scxml>
"#;

/// A payload of no text: a number beside a list of numbers.
const TALLY: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="event-schema" name="probe_tally" sce:event-name="tally.sent">
  <datamodel>
    <data id="n" sce:type="uint32" sce:direction="in"/>
    <data id="counts" sce:type="list&lt;uint8&gt;[4]" sce:direction="in"/>
  </datamodel>
</scxml>
"#;

/// The event the statechart sends whose text may be absent, and holds at most eight
/// bytes where it is present.
const MEMO: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="event-schema" name="probe_memo" sce:event-name="memo.sent">
  <datamodel>
    <data id="aside" sce:type="optional&lt;string[8]&gt;" sce:direction="in"/>
  </datamodel>
</scxml>
"#;

/// The event the statechart sends, whose text holds at most eight bytes.
const NOTE: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="event-schema" name="probe_note" sce:event-name="note.sent">
  <datamodel>
    <data id="text" sce:type="string[8]" sce:direction="in"/>
  </datamodel>
</scxml>
"#;

/// A statechart that runs `body` on `index.upgrade`, with the record `answer` a
/// text is lifted into and the refusal `why` a lift keeps.
fn statechart(body: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" initial="idle" datamodel="sce-static" name="probe">
  <sce:import kind="event-schema" src="probe_upgrade.scxml" as="Upgrade"/>
  <sce:import kind="event-schema" src="probe_entry.scxml" as="Entry"/>
  <sce:import kind="event-schema" src="probe_answer.scxml" as="Answer"/>
  <sce:import kind="event-schema" src="probe_note.scxml" as="Note"/>
  <sce:import kind="event-schema" src="probe_memo.scxml" as="Memo"/>
  <sce:import kind="event-schema" src="sce:std/lift/refusal.scxml" as="LiftRefusal"/>
  <datamodel>
    <data id="answer" sce:type="optional&lt;record:Answer&gt;" expr="null"/>
    <data id="why" sce:type="optional&lt;record:LiftRefusal&gt;" expr="null"/>
  </datamodel>
  <state id="idle">
    <transition event="index.upgrade" type="internal">
{body}
    </transition>
  </state>
</scxml>
"#
    )
}

/// `document`, written beside the schemas it imports, read as a build reads it:
/// the parse judges every expression of a `sce-static` document.
fn read(document: &str) -> Result<SCXMLModel, Located<ForgeError>> {
    let dir = tempdir().expect("tempdir");
    for (name, text) in [
        ("probe_reacher.scxml", REACHER),
        ("probe_entry.scxml", ENTRY),
        ("probe_upgrade.scxml", UPGRADE),
        ("probe_answer.scxml", ANSWER),
        ("probe_note.scxml", NOTE),
        ("probe_tally.scxml", TALLY),
        ("probe_memo.scxml", MEMO),
    ] {
        std::fs::write(dir.path().join(name), text).expect("write a schema");
    }
    let path = dir.path().join("probe.scxml");
    std::fs::write(&path, document).expect("write the statechart");
    sce_build::parser::SCXMLParser::new().parse_file(path.to_str().expect("a utf-8 path"))
}

/// `body` is accepted where the document is read.
fn accepted(body: &str) {
    if let Err(refusal) = read(&statechart(body)) {
        panic!("accepted where the document is read:\n{body}\n{refusal}");
    }
}

/// `body` is refused where the document is read, saying each of `says`.
fn refused(body: &str, says: &[&str]) {
    let Err(refusal) = read(&statechart(body)) else {
        panic!("refused where the document is read:\n{body}");
    };
    let text = refusal.to_string();
    for said in says {
        assert!(text.contains(said), "{body}: expected `{said}` in\n{text}");
    }
}

/// A lift of `text` into `answer`.
fn lift(text: &str) -> String {
    format!(r#"      <sce:lift text="{text}" schema="Answer" location="answer" refusal="why"/>"#)
}

/// `inner` in the body of a loop over the payload's entries, each `candidate`.
fn over_entries(inner: &str) -> String {
    format!(
        r#"      <foreach array="_event.data.entries" item="candidate">
{inner}
      </foreach>"#
    )
}

/// A send of `note.sent` whose text is `value`.
fn send(value: &str) -> String {
    format!(
        r##"      <send target="#_internal" event="note.sent">
        <param name="text" expr="{value}"/>
      </send>"##
    )
}

/// The `semver` of a payload whose schema also holds a record and lists is a text of
/// `string[128]`, as it would be in a schema of texts alone.
#[test]
fn a_scalar_text_of_a_payload_that_holds_a_record_and_a_list_is_lifted() {
    accepted(&lift("_event.data.semver"));
}

/// A text of a record the payload holds is bounded by that record's schema.
#[test]
fn a_text_of_a_record_the_payload_holds_is_lifted() {
    accepted(&lift("_event.data.reacher.user_id"));
}

/// The item of a loop over records that each hold a list reads each text field at
/// the bound the record's schema declares.
#[test]
fn a_text_of_a_loop_item_whose_record_holds_a_list_is_lifted() {
    accepted(&over_entries(&lift("candidate.semver")));
}

/// The bound read is the one each declaration states, not merely some bound: a text
/// sent where the field holds eight bytes is refused naming the bound of its place.
#[test]
fn each_text_is_held_to_the_bound_its_own_declaration_states() {
    for (value, bound) in [
        ("_event.data.semver", 128),
        ("_event.data.reacher.user_id", 36),
    ] {
        refused(
            &send(value),
            &[
                "reads it as its field `text`",
                &format!("may hold {bound} UTF-8 bytes"),
                "holds at most 8",
            ],
        );
    }
    refused(
        &over_entries(&send("candidate.semver")),
        &["may hold 128 UTF-8 bytes", "holds at most 8"],
    );
}

/// An optional text is held to the bound of its element, an absent value carrying no
/// bytes (docs/adr/0055, section 1; docs/adr/0050, amended 2026-12-06): the
/// `optional<string[32]>` of a payload that holds a record and lists, sent where the
/// field holds an `optional<string[8]>`, may hold 32 bytes where it is present.
#[test]
fn an_optional_text_is_held_to_the_bound_of_its_element() {
    refused(
        r##"      <send target="#_internal" event="memo.sent">
        <param name="aside" expr="_event.data.remark"/>
      </send>"##,
        &[
            "reads it as its field `aside`",
            "may hold 32 UTF-8 bytes",
            "holds at most 8",
        ],
    );
}

/// A statechart that holds a record of `sce:std/text/text_slot.scxml` and, on `event`,
/// hands the standard algorithm over it that record and the payload of the event
/// whole.
fn handing(event: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" initial="idle" datamodel="sce-static" name="probe">
  <sce:import kind="event-schema" src="probe_upgrade.scxml" as="Upgrade"/>
  <sce:import kind="event-schema" src="probe_tally.scxml" as="Tally"/>
  <sce:import kind="event-schema" src="sce:std/text/text_slot.scxml" as="Slot"/>
  <sce:import kind="algorithm" src="sce:std/text/text_slot_latest.scxml" as="Latest"/>
  <datamodel>
    <data id="held" sce:type="record:Slot">
      <sce:set name="slot" expr="1"/>
      <sce:set name="version" expr="0"/>
      <sce:set name="text" expr="'start'"/>
    </data>
  </datamodel>
  <state id="idle">
    <transition event="{event}" type="internal">
      <assign location="held" expr="Latest(held, _event.data)"/>
    </transition>
  </state>
</scxml>
"#
    )
}

/// The payload of an event whose schema holds a list or a record is a record of
/// that schema as any other payload is, so a call that hands it to an algorithm
/// whole is judged by what it holds: a payload whose text is held in the engine's
/// own text type is not handed whole, as a payload of texts alone is not, and a
/// payload of another record is not a record of the algorithm's. Neither is "an
/// event that carries no schema".
#[test]
fn a_composed_payload_handed_to_an_algorithm_is_judged_as_the_record_it_is() {
    let Err(refusal) = read(&handing("index.upgrade")) else {
        panic!("a payload that holds text is not handed to an algorithm whole");
    };
    let text = refusal.to_string();
    assert!(
        text.contains("the payload of the event holds text"),
        "the refusal names the text:\n{text}"
    );
    assert!(!text.contains("carries no schema"), "{text}");
    let Err(refusal) = read(&handing("tally.sent")) else {
        panic!("a payload of another record is not handed to an algorithm of Slot");
    };
    let text = refusal.to_string();
    assert!(
        text.contains(
            "the payload of the event is a record of `Tally`, and the algorithm takes a \
             record of `Slot`"
        ),
        "the refusal names both records:\n{text}"
    );
}
