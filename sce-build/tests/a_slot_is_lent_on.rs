// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! A slot is lent on (docs/adr/0111, D7): a byte string that holds the slot a
//! pool lent it in is handed to a host action by `<sce:arg lent="true">`, as
//! the view of the slot and not as a copy of its bytes, and the host may make
//! an event of another machine of it, whose schema says `sce:lent="true"` of
//! the field that holds it.
//!
//! The grammar is held where a schema field and an argument are read, and
//! what a statechart does with such a byte string where its imports resolve,
//! each refusal `scxml/static-datamodel-rule`. A lane that holds no view of
//! a lent slot refuses the document by name.
//!
//! The committed documents are `link_events_lender.scxml`, which lends the
//! user data of a row of `link_events_carried.scxml` on, and
//! `link_events_gate.scxml`, which is lent one by its host by
//! `link_events_gate_request.scxml`, of `tests/forge/conformance/link_events`.
//! Each refusal is a document of its own, written beside copies of them.

use std::path::{Path, PathBuf};

use sce_build::forge::error::{ForgeError, GenerateError, ValidationError};
use sce_build::forge::model::ForgeDocument;
use sce_build::model::{Param, SCXMLModel};
use sce_build::parser::SCXMLParser;
use sce_build::scxml_semantic::ScxmlSemanticError;

fn repository() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("sce-build has a parent")
        .to_path_buf()
}

fn fixtures() -> PathBuf {
    repository().join("tests/forge/conformance/link_events")
}

/// The committed document `name`, parsed from its file so its imports resolve.
fn committed(name: &str) -> SCXMLModel {
    let path = fixtures().join(name);
    SCXMLParser::new()
        .parse_file(path.to_str().expect("a utf-8 path"))
        .unwrap_or_else(|e| panic!("{name} parses: {:?}", e.error))
}

/// The committed documents a document here imports, and what they read.
const BESIDE: &[&str] = &[
    "link_events_carried.scxml",
    "link_events_carried_can.scxml",
    "link_events_carried_data.scxml",
    "link_events_carried_head.scxml",
    "link_events_gate_request.scxml",
    "link_events_rx_pool.scxml",
];

/// `text` parsed from a file of its own beside copies of the committed
/// documents, and `schema` as a schema of its own, `request.scxml`, so its
/// imports resolve.
fn read_with(text: &str, schema: Option<&str>) -> Result<SCXMLModel, ForgeError> {
    read_beside(text, schema, &[])
}

/// [`read_with`], each committed document `replaced` names written as its
/// text says in place of the committed one.
fn read_beside(
    text: &str,
    schema: Option<&str>,
    replaced: &[(&str, String)],
) -> Result<SCXMLModel, ForgeError> {
    let dir = tempfile::tempdir().expect("a scratch directory");
    for name in BESIDE {
        let committed = match replaced.iter().find(|(replaced, _)| replaced == name) {
            Some((_, text)) => text.clone(),
            None => std::fs::read_to_string(fixtures().join(name)).expect("read a document"),
        };
        std::fs::write(dir.path().join(name), committed).expect("copy a document");
    }
    if let Some(schema) = schema {
        std::fs::write(dir.path().join("request.scxml"), schema).expect("write the schema");
    }
    let path = dir.path().join("lender.scxml");
    std::fs::write(&path, text).expect("write the document");
    SCXMLParser::new()
        .parse_file(path.to_str().expect("a utf-8 path"))
        .map_err(|e| e.error)
}

/// A schema of the event `gate.request` whose field `body` is written as
/// `body` says, beside a `uint16` `address`.
fn schema(body: &str) -> String {
    format!(
        r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="event-schema" name="request" sce:event-name="gate.request">
  <datamodel>
    <data id="address" sce:type="uint16" sce:direction="in"/>
    {body}
  </datamodel>
</scxml>"#
    )
}

/// A `sce-static` gate that imports `request.scxml` and whose one state
/// carries `state`.
fn gate(state: &str) -> String {
    format!(
        r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" datamodel="sce-static" name="gate" initial="idle">
  <sce:import kind="event-schema" src="request.scxml" as="Request"/>
  <datamodel>
    <data id="count" sce:type="uint32" expr="0"/>
    <data id="kept" sce:type="bytes[4096]" expr="''"/>
  </datamodel>
  <state id="idle">{state}</state>
</scxml>"#
    )
}

/// The lent field of the committed schema.
const LENT_BODY: &str =
    r#"<data id="body" sce:type="bytes[4096]" sce:direction="in" sce:lent="true"/>"#;

/// The duty `deliver` lending `expr`.
fn lending(expr: &str) -> String {
    format!(
        r#"<sce:action name="deliver" effect="duty"><sce:arg name="body" expr="{expr}" lent="true"/></sce:action>"#
    )
}

/// `content` as the content of a transition the state takes on `events`.
fn on(events: &str, content: &str) -> String {
    format!(r#"<transition event="{events}">{content}</transition>"#)
}

/// What a refusal of the static data model says: the construct, the rule and
/// what the document wrote.
struct Rule {
    construct: String,
    rule: String,
    observed: String,
}

/// The `scxml/static-datamodel-rule` `error` is.
fn static_rule(error: ForgeError, text: &str) -> Rule {
    match error {
        ForgeError::Scxml(refused) => match *refused {
            ScxmlSemanticError::StaticDatamodelRule {
                construct,
                datamodel,
                rule,
                observed,
                ..
            } => {
                assert_eq!(datamodel, "sce-static", "{text}");
                Rule {
                    construct,
                    rule,
                    observed: observed.unwrap_or_default(),
                }
            }
            other => panic!("refused as something other than a static rule: {other:?}\n{text}"),
        },
        other => panic!("refused by something other than the static data model: {other:?}\n{text}"),
    }
}

/// The rule the gate whose state carries `state`, over the committed schema,
/// is refused by.
fn refused(state: &str) -> Rule {
    let text = gate(state);
    match read_with(&text, Some(&schema(LENT_BODY))) {
        Ok(_) => panic!("the document is refused:\n{text}"),
        Err(error) => static_rule(error, &text),
    }
}

/// The validation error the schema whose `body` is written as `body` is
/// refused by.
fn refused_field(body: &str) -> ValidationError {
    let text = gate(&on("gate.request", ""));
    match read_with(&text, Some(&schema(body))) {
        Ok(_) => panic!("the schema is refused:\n{body}"),
        Err(ForgeError::Validation(refused)) => *refused,
        Err(other) => panic!("refused by something other than validation: {other:?}\n{body}"),
    }
}

/// Every argument of a host action `m` writes, by the action's name.
fn arguments(m: &SCXMLModel) -> Vec<(String, Param)> {
    let mut found = Vec::new();
    for block in m.content_blocks_in_document_order() {
        for action in block.actions() {
            action.walk(&mut |action| {
                if action.action_type == "native_action" {
                    for param in &action.params {
                        found.push((action.native_action_name.clone(), param.clone()));
                    }
                }
            });
        }
    }
    found
}

/// A field of an event schema that says `sce:lent="true"` is read as lent,
/// and an argument that says `lent="true"` as one that lends; its host
/// method's signature names the view (`lent bytes`), so a call that copies
/// and one that lends are two signatures. Red if the parser drops either mark
/// or the signature writes a lent argument as `bytes`.
#[test]
fn a_lent_field_and_an_argument_that_lends_are_read_as_written() {
    let gate = committed("link_events_gate.scxml");
    let request = gate
        .imported_event_schemas
        .get("gate.request")
        .expect("the gate imports its request");
    let marks: Vec<(String, bool)> = request
        .fields
        .iter()
        .map(|field| (field.id.clone(), field.lent))
        .collect();
    assert_eq!(
        marks,
        [("address".to_string(), false), ("body".to_string(), true)]
    );
    let lent: Vec<(String, String, bool)> = arguments(&gate)
        .into_iter()
        .map(|(action, param)| (action, param.name, param.lent))
        .collect();
    assert_eq!(
        lent,
        [
            ("deliver".to_string(), "address".to_string(), false),
            ("deliver".to_string(), "body".to_string(), true),
        ]
    );
    let types = sce_build::forge::native_action::argument_types(&gate);
    assert_eq!(
        types.get("deliver").map(Vec::as_slice),
        Some(["uint16".to_string(), "lent bytes".to_string()].as_slice())
    );
    assert!(sce_build::forge::lent::lends(&gate));
    assert_eq!(
        sce_build::forge::lent::lent_fields(&gate)
            .into_iter()
            .collect::<Vec<_>>(),
        [("gate.request".to_string(), vec!["body".to_string()])]
    );
}

/// A machine may lend on the byte string a row of a link pumped over its
/// rx-pool carries, whose event holds the frame's slot, and the field is then
/// one it reads nowhere else. Red if `lent::rows_lent_on` stops naming the
/// row's field, or the judge refuses a row's byte string.
#[test]
fn a_row_s_byte_string_is_lent_on_where_its_link_gathers_its_frames() {
    let lender = committed("link_events_lender.scxml");
    let lent: Vec<(String, Vec<String>)> = sce_build::forge::lent::rows_lent_on(&lender)
        .into_iter()
        .map(|(event, fields)| (event, fields.into_iter().collect()))
        .collect();
    assert_eq!(
        lent,
        [("carried.data".to_string(), vec!["user_data".to_string()])]
    );
    assert!(sce_build::forge::lent::lent_fields(&lender).is_empty());
    assert!(sce_build::forge::lent::lends(&lender));

    // The same byte string read by an assignment beside the lend is refused.
    let text = std::fs::read_to_string(fixtures().join("link_events_lender.scxml"))
        .expect("read the lender")
        .replace(
            r#"<assign location="forwarded" expr="forwarded + 1"/>"#,
            r#"<assign location="forwarded" expr="forwarded + 1"/>
      <sce:action name="keep" effect="duty"><sce:arg name="copy" expr="_event.data.user_data"/></sce:action>"#,
        );
    let rule = match read_with(&text, None) {
        Ok(_) => panic!("the copy beside the lend is refused"),
        Err(error) => static_rule(error, &text),
    };
    assert_eq!(
        rule.construct,
        r#"<sce:action name="keep"> <sce:arg name="copy"> expr"#
    );
    assert_eq!(rule.observed, "_event.data.user_data");
    assert_eq!(rule.rule, sce_build::forge::lent::READ_RULE);
}

/// The mark is `true` or `false`, on a `bytes[N]` field of the schema's
/// first revision, beside no attribute a held slot has no use for. Red if
/// `read_lent` admits another value, another type, a field a revision added,
/// or one that is retained or scaled.
#[test]
fn a_lent_field_is_a_bounded_byte_string_of_the_first_revision() {
    match refused_field(
        r#"<data id="body" sce:type="bytes[4096]" sce:direction="in" sce:lent="yes"/>"#,
    ) {
        ValidationError::InvalidAttribute { attr, value, .. } => {
            assert_eq!((attr.as_str(), value.as_str()), ("sce:lent", "yes"));
        }
        other => panic!("another value is an invalid attribute, not {other:?}"),
    }
    for (body, attr, says) in [
        (
            r#"<data id="body" sce:type="string[16]" sce:direction="in" sce:lent="true"/>"#,
            "sce:lent",
            "a byte string with a bound",
        ),
        (
            r#"<data id="body" sce:type="optional&lt;bytes[16]&gt;" sce:direction="in" sce:lent="true"/>"#,
            "sce:lent",
            "a byte string with a bound",
        ),
        (
            r#"<data id="body" sce:type="bytes[16]" sce:direction="in" sce:lent="true" sce:retain="nvm" sce:initial="''"/>"#,
            "sce:retain",
            "no retained value starts",
        ),
    ] {
        match refused_field(body) {
            ValidationError::AttributeRuleViolated { attr: at, rule, .. } => {
                assert_eq!(at, attr, "{body}");
                assert!(rule.contains(says), "{body}: {rule}");
                assert!(rule.contains("docs/adr/0111, D7"), "{body}: {rule}");
            }
            other => panic!("{body} breaks a rule of the attribute, not {other:?}"),
        }
    }
}

/// An argument lends a whole field of the event's data that holds a slot, in
/// content a transition runs. Red if the judge admits a lend of a place that
/// is no whole field, of a field that holds no slot, or in content run for no
/// event.
#[test]
fn an_argument_lends_a_whole_field_that_holds_a_slot() {
    let part = refused(&on("gate.request", &lending("_event.data.address + 1")));
    assert_eq!(part.construct, r#"<sce:arg name="body" lent="true">"#);
    assert_eq!(part.observed, "_event.data.address + 1");
    assert!(part.rule.contains("whole"), "{}", part.rule);

    let unlent = refused(&on("gate.request", &lending("_event.data.address")));
    assert_eq!(unlent.observed, "_event.data.address");
    assert!(
        unlent.rule.contains("carries in address no slot to lend"),
        "{}",
        unlent.rule
    );

    // A document whose imports were not read holds no slot, wherever an
    // argument lends: content run for no event, or an event with no schema.
    let unread = |state: &str| {
        let text = format!(
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" datamodel="sce-static" name="gate" initial="idle">
  <state id="idle">{state}</state>
</scxml>"#
        );
        let error = SCXMLParser::new()
            .parse_string(&text, "gate")
            .err()
            .unwrap_or_else(|| panic!("the document is refused:\n{text}"));
        static_rule(error.error, &text)
    };
    let eventless = unread(&format!(
        "<onentry>{}</onentry>",
        lending("_event.data.body")
    ));
    assert_eq!(eventless.construct, r#"<sce:arg name="body" lent="true">"#);
    assert!(
        eventless.rule.contains("run for no event"),
        "{}",
        eventless.rule
    );
    let unschemed = unread(&on("gate.request", &lending("_event.data.body")));
    assert!(
        unschemed
            .rule
            .contains("the event gate.request carries in body no slot to lend"),
        "{}",
        unschemed.rule
    );
}

/// A byte string that holds a slot is read by an argument that lends it and
/// by nothing else, and no statement makes an event whose schema holds one.
/// Red if the judge stops walking an assignment, a copying argument, a
/// transition's `cond`, or a `<send>` or `<raise>` of the event.
#[test]
fn a_lent_field_is_read_only_where_it_is_lent_on() {
    let assigned = refused(&on(
        "gate.request",
        r#"<assign location="kept" expr="_event.data.body"/>"#,
    ));
    assert_eq!(assigned.construct, "<assign> expr");
    assert_eq!(assigned.observed, "_event.data.body");
    assert_eq!(assigned.rule, sce_build::forge::lent::READ_RULE);

    let copied = refused(&on(
        "gate.request",
        r#"<sce:action name="deliver" effect="duty"><sce:arg name="body" expr="_event.data.body"/></sce:action>"#,
    ));
    assert_eq!(
        copied.construct,
        r#"<sce:action name="deliver"> <sce:arg name="body"> expr"#
    );

    let judged =
        refused(r#"<transition event="gate.request" cond="_event.data.body.length > 0"/>"#);
    assert_eq!(judged.construct, "<transition cond>");
    assert_eq!(judged.observed, "_event.data.body");

    let raised = refused(&on("go", r#"<raise event="gate.request"/>"#));
    assert_eq!(raised.construct, r#"<raise event="gate.request">"#);
    assert!(
        raised.rule.contains("which no statement makes"),
        "{}",
        raised.rule
    );

    // The address beside the slot is read as any field is.
    read_with(
        &gate(&on(
            "gate.request",
            &format!(
                r#"<assign location="count" expr="_event.data.address"/>{}"#,
                lending("_event.data.body")
            ),
        )),
        Some(&schema(LENT_BODY)),
    )
    .unwrap_or_else(|e| panic!("the address is read and the body lent: {e:?}"));
}

/// A statechart that is lent a slot is `sce-static`. Red if the judge admits
/// a lent field under a data model whose readers read the text of an event.
#[test]
fn a_statechart_that_is_lent_a_slot_is_sce_static() {
    let text = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" datamodel="ecmascript" name="gate" initial="idle">
  <sce:import kind="event-schema" src="request.scxml" as="Request"/>
  <state id="idle"><transition event="gate.request"/></state>
</scxml>"#;
    let rule = match read_with(text, Some(&schema(LENT_BODY))) {
        Ok(_) => panic!("the document is refused:\n{text}"),
        Err(error) => static_rule(error, text),
    };
    assert_eq!(rule.construct, "<scxml datamodel>");
    assert_eq!(rule.observed, "gate.request: body");
    assert!(
        rule.rule.contains("datamodel=\"ecmascript\""),
        "{}",
        rule.rule
    );
}

/// The page writes a lent field's mark as the clause `lent` and an argument
/// that lends as `lend`, and reads both back. Red if the renderer or the
/// reader drops either.
#[test]
fn the_page_keeps_a_lent_field_and_an_argument_that_lends() {
    let gate = committed("link_events_gate.scxml");
    let page = sce_build::forge::pseudo::render(&ForgeDocument::Statechart(Box::new(gate.clone())))
        .expect("the gate renders");
    assert!(page.contains("lend body = _event.data.body"), "{page}");
    let back = match sce_build::forge::unpseudo::parse(&page).expect("the page reads back") {
        ForgeDocument::Statechart(back) => *back,
        other => panic!("the page read back as {:?}", other.kind()),
    };
    let lends = |m: &SCXMLModel| -> Vec<(String, bool)> {
        arguments(m)
            .into_iter()
            .map(|(_, param)| (param.name, param.lent))
            .collect()
    };
    assert_eq!(lends(&back), lends(&gate));
}

/// The statechart `m`, as the Rust lane writes it with the wire.
fn rust_of(mut m: SCXMLModel) -> Result<String, Box<GenerateError>> {
    sce_build::host_processor_analyzer::declare_host_surfaces(&mut m, &[], &[])
        .expect("nothing of the host's own is declared");
    sce_build::generator::generate(
        &m,
        &sce_build::find_template_dir_for(sce_build::generator::Language::Rust),
        false,
    )
    .map_err(Box::new)
}

/// The line of `text` that holds `needle`.
fn line_holding<'t>(text: &'t str, needle: &str) -> &'t str {
    text.lines()
        .find(|line| line.contains(needle))
        .unwrap_or_else(|| panic!("a line holds {needle}:\n{text}"))
}

/// The Rust machine holds a lent field as the view that holds its slot, a few
/// words whatever the field's bound, and hands it on to its host as that view:
/// the parameter is `&FrameBytes`, which a host clones to keep the slot. A host
/// makes the event of a view, held to the field's bound where it hands it over;
/// no delivery's text is lifted into one, a saved state leaves a queued one
/// out, and a run trace says no data of it. Red if the record holds the bytes,
/// if the call hands the host a slice it cannot keep, or if a host's view past
/// the bound is queued.
#[test]
fn rust_holds_a_lent_field_as_the_view_that_holds_its_slot() {
    let rust = rust_of(committed("link_events_gate.scxml"))
        .unwrap_or_else(|refused| panic!("the Rust machine is written: {refused:?}"));
    for written in [
        "#[derive(Clone, Debug, PartialEq)]\npub struct LinkEventsGateGateRequestPayload {",
        "    pub body: ::sce_rust_runtime::portable::FrameBytes,",
        "    pub body: &'e ::sce_rust_runtime::portable::FrameBytes,",
        "fn deliver(&mut self, address: u16, body: &::sce_rust_runtime::portable::FrameBytes);",
        "fn raise_gate_request(&mut self, payload: LinkEventsGateGateRequestPayload) -> \
         ::core::result::Result<(), ::sce_rust_runtime::LentBreach>",
        "::sce_rust_runtime::LentBreach::within(\"body\", payload.body.len(), 4096)?;",
        "::sce_rust_runtime::LentBreach::within(\"body\", held.body.len(), 4096)",
        sce_build::forge::lent::NO_TEXT_OF_A_LENT_SLOT,
        "fn queued_lent(payload: &Self::Payload) -> bool {",
        "matches!(payload, LinkEventsGatePayload::GateRequest(_))",
    ] {
        assert!(
            rust.contains(written),
            "the Rust machine writes {written}:\n{rust}"
        );
    }
    let call = line_holding(&rust, "self.actions.deliver(");
    assert!(
        call.contains("ev.body)") && !call.contains("ev.body["),
        "the call hands the host the view itself: {call}"
    );
    assert!(
        !rust.contains("fn traces_event_data("),
        "a run trace says no data of an event that holds a lent slot:\n{rust}"
    );
    // A recording host keeps a copy of what it was lent, never a hold.
    for recorded in [
        "Deliver { address: u16, body: Vec<u8> }",
        "body: body.to_vec()",
    ] {
        assert!(
            rust.contains(recorded),
            "the recorder writes {recorded}:\n{rust}"
        );
    }
}

/// A row's byte string an argument lends on is read as the view of the frame's
/// slot, in the record a post queues and in the form the drive lends alike. The
/// drive is handed the pool and the index of the frame's slot, as the post is,
/// takes a hold of it for the call, makes the view the host is lent of it, and
/// answers whether it processed the event. Red if the drive lends the host the
/// slice of a slot only the delivery holds, which no host can keep.
#[test]
fn rust_lends_a_row_s_byte_string_on_from_the_hold_of_its_frame() {
    let lender = committed("link_events_lender.scxml");
    assert!(
        !lender.needs_script_engine,
        "the lender's readers read typed data: {:?}",
        lender.script_engine_causes
    );
    let carried = &lender.link_kinds[0];
    assert_eq!(
        (carried.frames_pool.as_deref(), carried.frames_shared),
        (Some("link_events_rx_pool"), true),
        "the link is pumped over a shared rx-pool: {carried:?}"
    );
    let rust = rust_of(lender)
        .unwrap_or_else(|refused| panic!("the Rust machine is written: {refused:?}"));
    for written in [
        "    pub user_data: &'e ::sce_rust_runtime::portable::FrameBytes,",
        "fn forward(&mut self, address: u16, body: &::sce_rust_runtime::portable::FrameBytes);",
        "fn receive_carried<St>(",
        "::sce_rust_runtime::portable::FrameHold::take(frames, frame)",
        "let ::core::option::Option::Some(sce_lent_user_data) =",
        "frame.bytes_of(&value.user_data[..])",
        "user_data: &sce_lent_user_data,",
        "user_data: frame.bytes_of(&value.user_data[..])?,",
    ] {
        assert!(
            rust.contains(written),
            "the Rust machine writes {written}:\n{rust}"
        );
    }
    let receive = &rust[rust
        .find("fn receive_carried<St>(")
        .expect("the drive entry is written")..];
    assert!(
        receive.contains(") -> bool"),
        "the drive answers whether it processed the event:\n{receive}"
    );
    let call = line_holding(&rust, "self.actions.forward(");
    assert!(
        call.contains("ev.user_data)") && !call.contains("ev.user_data["),
        "the call hands the host the view itself: {call}"
    );
}

/// A row's byte string is lent on only where the event holds its frame's slot:
/// the link is pumped over an rx-pool whose sharing is `shared`. A pool an
/// owner keeps is not `Sync`, so no view of it is held past the call, and the
/// Rust coupling refuses the lend by name. Red if the lane lends the host a
/// view the record does not hold.
#[test]
fn a_row_s_byte_string_is_lent_on_only_where_its_event_holds_the_frame_s_slot() {
    let lender = std::fs::read_to_string(fixtures().join("link_events_lender.scxml"))
        .expect("read the lender");
    let pool = std::fs::read_to_string(fixtures().join("link_events_rx_pool.scxml"))
        .expect("read the pool")
        .replace(
            "<sce:sharing>shared</sce:sharing>",
            "<sce:sharing>owner</sce:sharing>",
        );
    let m = read_beside(&lender, None, &[("link_events_rx_pool.scxml", pool)])
        .unwrap_or_else(|e| panic!("the lender over an owner's pool parses: {e:?}"));
    match rust_of(m).map_err(|refused| *refused) {
        Err(GenerateError::UnsupportedFeature { detail, .. }) => assert!(
            detail.contains("an argument lends on a byte string of the record")
                && detail.contains("shared"),
            "{detail}"
        ),
        other => panic!("the lend is refused by name, not {other:?}"),
    }
}

/// Rust, C++ and C11 hold a view of a lent slot (C++ since docs/adr/0233, D9
/// step 2), and every other lane refuses a document that is lent one, by name,
/// naming the lanes that hold one. Red if a lane takes the document and copies
/// the bytes it was asked not to.
#[test]
fn a_lane_that_holds_no_view_of_a_slot_refuses_a_lent_one_by_name() {
    use sce_build::generator::{serves_lent, Language};
    let mut gate = committed("link_events_gate.scxml");
    sce_build::host_processor_analyzer::declare_host_surfaces(&mut gate, &[], &[])
        .expect("nothing of the host's own is declared");
    let templates = repository().join("tools/codegen/templates");
    match sce_build::generator::generate_go(&gate, &templates).err() {
        Some(GenerateError::UnsupportedFeature { detail, .. }) => assert!(
            detail.contains("is lent a slot of a pool")
                && detail.contains("'link_events_gate'")
                && detail.contains("`--lang rust` or `--lang cpp` or `--lang c11`"),
            "{detail}"
        ),
        other => panic!("go refuses the lent slot by name, not {other:?}"),
    }
    let serving: Vec<Language> = Language::ALL
        .iter()
        .copied()
        .filter(|&language| serves_lent(language))
        .collect();
    assert_eq!(serving, [Language::Rust, Language::Cpp, Language::C11]);
}

/// The statechart `m`, as the C11 lane writes it from the tree of every
/// lane's templates, its header and its source one after the other, or its
/// refusal.
fn c11_of(mut m: SCXMLModel) -> Result<String, Box<GenerateError>> {
    sce_build::host_processor_analyzer::declare_host_surfaces(&mut m, &[], &[])
        .expect("nothing of the host's own is declared");
    let stem = m.name.clone();
    let output = sce_build::generator::generate_c11(
        &m,
        &repository().join("tools/codegen/templates"),
        &stem,
        None,
    )?;
    Ok(output
        .files
        .iter()
        .map(|(_, text)| text.as_str())
        .collect::<Vec<_>>()
        .join("\n"))
}

/// The text of `c11` from the line that holds `head` to the first line after
/// it that closes a function's body.
fn c11_function<'c>(c11: &'c str, head: &str) -> &'c str {
    let start = c11
        .find(head)
        .unwrap_or_else(|| panic!("the C11 machine writes {head}:\n{c11}"));
    let rest = &c11[start..];
    let end = rest.find("\n}\n").map_or(rest.len(), |at| at + 3);
    &rest[..end]
}

/// The C11 machine holds a lent field as the view that holds its slot
/// (`sce/lent_bytes.h`), and hands it on to its host as that view: the
/// parameter is `const sce_lent_bytes_t *`, the address of the field the event
/// holds. A host makes the event of a view by the typed raise, which holds the
/// view to its field's bound and takes the event's own hold of the slot before
/// it queues the event; no delivery's text is lifted into one, no JSON of it is
/// written, and a saved state leaves a queued one out. Red if the record holds
/// the bytes, if the raise queues the event before it holds the slot, or if the
/// call hands the host the bytes in place of the view.
#[test]
fn c11_holds_a_lent_field_as_the_view_that_holds_its_slot() {
    let c11 = c11_of(committed("link_events_gate.scxml"))
        .unwrap_or_else(|refused| panic!("the C11 machine is written: {refused:?}"));
    for written in [
        "#include \"sce/lent_bytes.h\"",
        "    sce_lent_bytes_t body;\n",
        "bool link_events_gate_raise_gate_request_typed(link_events_gate_t *sm, \
         const link_events_gate_gate_request_payload_t *payload);",
        "if (sce_lent_bytes_len(&data->as.gate_request->body) > 4096u) {",
        "if (!sce_lent_bytes_hold(&data->as.gate_request->body)) {",
        "(void)sce_lent_bytes_release(&data->as.gate_request->body);",
        sce_build::forge::lent::NO_TEXT_OF_A_LENT_SLOT,
        "const sce_lent_bytes_t *body",
        "link_events_gate_saved_holds_lent_slot(queued)",
    ] {
        assert!(
            c11.contains(written),
            "the C11 machine writes {written}:\n{c11}"
        );
    }
    let raise = c11_function(
        &c11,
        "SCE_SM_FN bool link_events_gate_raise_gate_request_typed(",
    );
    let held = raise
        .find("link_events_gate_data_lent_take(&evt.payload)")
        .unwrap_or_else(|| panic!("the raise takes the event's hold:\n{raise}"));
    let queued = raise
        .find("link_events_gate_raise_external(sm, &evt)")
        .unwrap_or_else(|| panic!("the raise queues the event:\n{raise}"));
    assert!(
        held < queued,
        "the event holds its slot before it is queued:\n{raise}"
    );
    assert!(
        !raise.contains("scratch.seam"),
        "no JSON of an event that holds a lent slot is written:\n{raise}"
    );
    let call = line_holding(&c11, "sm->actions.deliver(");
    assert!(
        call.contains(", &(*sm->event_data.as.gate_request).body);")
            && !call.contains("sce_forge_bytes_view_t"),
        "the call hands the host the address of the view, the one parameter its actions \
         declare for it, and never the pointer and length of a byte string: {call}"
    );
    // The event's holds end with each holder: the queue's entry, the current
    // event, and an inbox that refuses the post.
    for released in [
        "link_events_gate_payload_lent_end(&held->payload);",
        "link_events_gate_data_lent_release(&evt->payload);",
        "link_events_gate_data_lent_release(&lent);",
    ] {
        assert!(
            c11.contains(released),
            "the C11 machine releases a hold where its holder ends, {released}:\n{c11}"
        );
    }
}

/// A row's byte string an argument lends on is handed to the C11 host as a view
/// of the slot of the receive pool its frame is in, made by the coupling of the
/// record the machine processes. The drive is handed the index of the frame's
/// slot, as the post is, and holds the row's bytes to that slot before the
/// event is processed. Red if the drive takes no index, if it processes a row
/// whose bytes lie outside the slot, or if the host is lent the frame's bytes in
/// place of the view of their slot.
#[test]
fn c11_lends_a_row_s_byte_string_on_from_the_slot_of_its_frame() {
    let c11 = c11_of(committed("link_events_lender.scxml"))
        .unwrap_or_else(|refused| panic!("the C11 machine is written: {refused:?}"));
    for written in [
        "#include \"sce/lent_bytes.h\"",
        "        sce_lent_bytes_t carried_data_user_data;\n",
        "SCE_SM_FN static const sce_lent_bytes_t *link_events_lender_lent_on_carried_data_user_data(\
         link_events_lender_t *sm) {",
        "(void)sce_lent_bytes_view(link_events_rx_pool_over_lender(), sm->link_frames.carried,",
        "const sce_lent_bytes_t *body",
    ] {
        assert!(
            c11.contains(written),
            "the C11 machine writes {written}:\n{c11}"
        );
    }
    let receive = c11_function(&c11, "SCE_SM_FN bool link_events_lender_receive_carried(");
    assert!(
        receive.contains("sce_slot_index_t frame,"),
        "the drive is handed the index of the frame's slot:\n{receive}"
    );
    let framed = receive
        .find("link_events_lender_link_row_framed_carried_data(sm, frame, received)")
        .unwrap_or_else(|| panic!("the drive holds the row to its slot:\n{receive}"));
    let made = receive
        .find("link_events_lender_row_make_carried_data(")
        .unwrap_or_else(|| panic!("the drive makes the row's record:\n{receive}"));
    assert!(
        framed < made,
        "the row is held to its slot before it is processed:\n{receive}"
    );
    let call = line_holding(&c11, "sm->actions.forward(");
    assert!(
        call.contains(", link_events_lender_lent_on_carried_data_user_data(sm));")
            && !call.contains("sce_forge_bytes_view_t"),
        "the call hands the host the view of the frame's slot, the one parameter its \
         actions declare for it, and never the pointer and length of a byte string: {call}"
    );
}

/// A C11 machine holds a text of an event's data as a pointer to its host's
/// storage, which the typed raise of an event that holds a lent slot writes no
/// copy of, so a schema that holds a text beside a lent field is refused on the
/// C11 lane by the text's name. Red if the lane queues a pointer its host may
/// change once the raise returns.
#[test]
fn c11_refuses_a_text_beside_a_lent_field_by_name() {
    let text = gate(&on("gate.request", &lending("_event.data.body")));
    let schema = schema(&format!(
        r#"<data id="note" sce:type="string[16]" sce:direction="in"/>
    {LENT_BODY}"#
    ));
    let m = read_with(&text, Some(&schema))
        .unwrap_or_else(|e| panic!("the gate over a text beside its slot parses: {e:?}"));
    match c11_of(m).map_err(|refused| *refused) {
        Err(GenerateError::UnsupportedFeature { detail, .. }) => assert!(
            detail.contains("whose field 'note' is a text") && detail.contains("docs/adr/0111, D7"),
            "{detail}"
        ),
        other => panic!("the text beside the slot is refused by name, not {other:?}"),
    }
}
