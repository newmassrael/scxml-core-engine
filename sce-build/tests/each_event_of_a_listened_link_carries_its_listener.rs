// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! Every event of a link that names its listeners carries the listener its
//! instance came in on (docs/adr/0111, amendment of 2026-12-14): the record
//! of each of its rows, of its refusals and of the signal of its backpressure
//! holds `listener` after the handle, a value of the link's own enum, as the
//! record of its open does. A machine that dials the link as well holds it as
//! optional, absent for an instance it dialed, which came in on no listener.
//! A field of a row's codec named as the listener is refused, as one named as
//! the handle is.
//!
//! The committed documents are `link_events_keepalive.scxml` and the link it
//! imports, `link_events_kept.scxml`, of `tests/forge/conformance/link_events`.
//! Each other document is written beside copies of them.

use std::path::{Path, PathBuf};

use sce_build::forge::error::{ForgeError, GenerateError, ValidationError};
use sce_build::forge::link_rows::{listener_alias, row_alias, LINK_FIELD, LISTENER_FIELD};
use sce_build::forge::model::{EnumRef, SceType};
use sce_build::forge::value_type::ValueType;
use sce_build::model::SCXMLModel;
use sce_build::parser::SCXMLParser;

fn repository() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("sce-build has a parent")
        .to_path_buf()
}

fn fixtures() -> PathBuf {
    repository().join("tests/forge/conformance/link_events")
}

/// The committed machine whose link names two listeners, parsed from its file
/// so its imports resolve.
fn keepalive() -> SCXMLModel {
    let path = fixtures().join("link_events_keepalive.scxml");
    SCXMLParser::new()
        .parse_file(path.to_str().expect("a utf-8 path"))
        .unwrap_or_else(|e| panic!("the document parses: {:?}", e.error))
}

/// The committed documents a document here imports, and what they read.
const BESIDE: &[&str] = &["link_events_kept.scxml", "link_events_frame.scxml"];

/// `text` parsed from a file of its own beside copies of the committed
/// documents, with `extra` written beside them too, so its imports resolve.
fn read_beside(text: &str, extra: &[(&str, &str)]) -> Result<SCXMLModel, ForgeError> {
    let dir = tempfile::tempdir().expect("a scratch directory");
    for name in BESIDE {
        let committed = std::fs::read_to_string(fixtures().join(name)).expect("read a document");
        std::fs::write(dir.path().join(name), committed).expect("copy a document");
    }
    for (name, written) in extra {
        std::fs::write(dir.path().join(name), written).expect("write a document");
    }
    let path = dir.path().join("keeper.scxml");
    std::fs::write(&path, text).expect("write the document");
    SCXMLParser::new()
        .parse_file(path.to_str().expect("a utf-8 path"))
        .map_err(|e| e.error)
}

/// A machine that imports the committed link as `kept`, takes its opens and
/// its requests, and dials an instance of it as well.
const DIALS_TOO: &str = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" datamodel="sce-static" name="keeper" initial="idle">
  <sce:import kind="link" src="link_events_kept.scxml" as="kept"/>
  <datamodel>
    <data id="peer" sce:type="link:kept"/>
    <data id="count" sce:type="uint32" expr="0"/>
  </datamodel>
  <state id="idle">
    <transition event="kept.opened"/>
    <transition event="kept.request"><assign location="count" expr="count + 1"/></transition>
    <transition event="reach" target="reaching"/>
  </state>
  <state id="reaching">
    <invoke type="sce:link-dial" id="reach" sce:link="kept">
      <param name="locator" expr="'tcp/127.0.0.1:7450'"/>
    </invoke>
    <transition event="done.invoke.reach" target="idle">
      <assign location="peer" expr="_event.data.link"/>
    </transition>
    <transition event="error.invoke.reach" target="idle"/>
  </state>
</scxml>"#;

/// The fields of the record the event `event` carries in `m`.
fn carried(m: &SCXMLModel, event: &str) -> Vec<(String, ValueType)> {
    let alias = row_alias(event);
    m.imported_type_scope
        .records
        .get(&alias)
        .unwrap_or_else(|| panic!("the record {alias} is derived"))
        .fields
        .clone()
}

/// The listener of the link imported as `kept`, a value of its own enum.
fn kept_listener() -> ValueType {
    ValueType::Scalar(SceType::Enum(EnumRef {
        alias: listener_alias("kept"),
    }))
}

/// The record of a row of a listened link holds the handle first and the
/// listener after it, a value of the link's own enum, once. Red if
/// `link_rows` stops pushing the listener into a row's record, moves it, or
/// types it otherwise.
#[test]
fn each_row_of_a_listened_link_carries_the_listener_after_the_handle() {
    let m = keepalive();
    let fields = carried(&m, "kept.request");
    let ids: Vec<&str> = fields.iter().map(|(id, _)| id.as_str()).collect();
    assert_eq!(ids.first().copied(), Some(LINK_FIELD));
    assert_eq!(
        fields.get(1),
        Some(&(LISTENER_FIELD.to_string(), kept_listener()))
    );
    assert_eq!(
        ids.iter().filter(|id| **id == LISTENER_FIELD).count(),
        1,
        "the listener is held once"
    );
}

/// A machine that dials the link as well holds the listener of a row as
/// optional, absent for an instance it dialed; the record of an open, which
/// only the host's accept posts, holds it as a plain value still. Red if the
/// row's listener ignores the dial, or the open's turns optional with it.
#[test]
fn the_listener_of_a_row_is_optional_where_the_machine_dials_the_link_too() {
    let m = read_beside(DIALS_TOO, &[]).unwrap_or_else(|e| panic!("the document parses: {e:?}"));
    let fields = carried(&m, "kept.request");
    assert_eq!(
        fields.get(1),
        Some(&(
            LISTENER_FIELD.to_string(),
            ValueType::Optional {
                elem: Box::new(kept_listener()),
            }
        ))
    );
    let opened = carried(&m, "kept.opened");
    assert_eq!(
        opened.last(),
        Some(&(LISTENER_FIELD.to_string(), kept_listener())),
        "an open is always the host's accept, on a listener"
    );
}

/// A link whose row decodes a codec with a field named `listener`, the field
/// the record of the row holds the listener in.
const NAMED_LINK: &str = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="link" name="link_events_named" version="1.0">
  <sce:import as="link_events_frame" src="link_events_frame.scxml" kind="codec"/>
  <sce:import as="link_events_named_value" src="link_events_named_value.scxml" kind="codec"/>
  <sce:link-class>tcp</sce:link-class>
  <sce:framer ref="link_events_frame"/>
  <sce:backpressure>drop</sce:backpressure>
  <sce:instances capacity="2"/>
  <sce:opened event="named.opened"/>
  <sce:listeners>
    <sce:listener name="primary"/>
  </sce:listeners>
  <sce:events>
    <sce:inbound event="named.value" decode="link_events_named_value"/>
  </sce:events>
</scxml>"#;

/// The codec `NAMED_LINK` decodes its row by.
const NAMED_VALUE: &str = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="little" name="link_events_named_value">
  <datamodel>
    <data id="listener" sce:type="uint8" sce:byte="0" sce:bit-size="8"/>
  </datamodel>
</scxml>"#;

/// A machine that imports `NAMED_LINK` and takes its events.
const NAMED_MACHINE: &str = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" datamodel="sce-static" name="keeper" initial="s0">
  <sce:import kind="link" src="link_events_named.scxml" as="named"/>
  <state id="s0">
    <transition event="named.opened"/>
    <transition event="named.value"/>
  </state>
</scxml>"#;

/// A field of a row's codec named as the listener would be two fields of one
/// name in the record of the row, so it is refused, as one named as the
/// handle is. Red if `link_rows` stops judging a codec's fields against the
/// listener's name.
#[test]
fn a_codec_field_named_as_the_listener_is_refused() {
    let refused = read_beside(
        NAMED_MACHINE,
        &[
            ("link_events_named.scxml", NAMED_LINK),
            ("link_events_named_value.scxml", NAMED_VALUE),
        ],
    )
    .err()
    .unwrap_or_else(|| panic!("the document is refused"));
    match refused {
        ForgeError::Validation(refused) => match *refused {
            ValidationError::DuplicateId { what, id, .. } => {
                assert_eq!(id, LISTENER_FIELD);
                assert!(
                    what.contains("holds the listener the instance came in on"),
                    "{what}"
                );
            }
            other => panic!("refused, but not for a name taken twice: {other:?}"),
        },
        other => panic!("refused by something other than validation: {other:?}"),
    }
}

/// The statechart `m`, as the Rust lane writes it, or its refusal.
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

/// The text with each run of white space as one space, so a statement is
/// found however its lines are broken.
fn flat(text: String) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The Rust machine reads the listener of each event of the link of the
/// book of its link tables, and drops an event of an instance the book no
/// longer names; the C11 machine reads it of its table under the drive and of
/// the listening word of the instance's entry in a post, which answers a
/// stale instance so. Red if a lane stops handing a row's record the
/// listener, or a post reads the word without the instance's generation.
#[test]
fn both_lanes_hand_each_row_the_listener_its_instance_came_in_on() {
    let rust =
        flat(rust_of(keepalive()).unwrap_or_else(|e| panic!("the Rust lane writes it: {e}")));
    assert!(
        rust.contains("fn listener_of_kept( listening:"),
        "the Rust machine makes the listener of what the book says"
    );
    assert!(
        rust.contains("listening?.and_then(LinkEventsKeepaliveKeptListenerEnum::from_sce_name)"),
        "of the machine's own enum, a plain value"
    );
    assert!(
        rust.contains("self.link_listening("),
        "the drive asks the book"
    );

    let c11 = flat(c11_of(keepalive()).unwrap_or_else(|e| panic!("the C11 lane writes it: {e}")));
    assert!(
        c11.contains("sce_link_listening_t kept[4];"),
        "a listening word for each entry of the table"
    );
    assert!(
        c11.contains("uint32_t kept_listeners[4];"),
        "and the machine's own listener of each"
    );
    assert!(
        c11.contains(
            "!sce_link_listening_read(&sm->link_listening.kept[instance.slot], instance.generation, \
             &posted.came_in_on)) { return SCE_LINK_POST_STALE;"
        ),
        "a post reads the word of the instance, by its generation"
    );
    assert!(
        c11.contains("const uint32_t came_in_on = sm->links.kept_listeners[instance.slot];"),
        "the drive reads the table"
    );
    assert!(
        c11.contains("sce_link_listening_open(&sm->link_listening.kept[minted.slot], minted.generation, position);"),
        "the accept publishes the listener"
    );
}

/// Where the machine dials the link too, an instance it dialed came in on no
/// listener: the Rust machine makes an absent listener of it, and the C11
/// machine writes the optional field present only for a listener's position.
/// Red if the optional listener is written as a plain one.
#[test]
fn both_lanes_hand_a_dialed_instance_s_row_no_listener() {
    let m = || read_beside(DIALS_TOO, &[]).unwrap_or_else(|e| panic!("the document parses: {e:?}"));
    let rust = flat(rust_of(m()).unwrap_or_else(|e| panic!("the Rust lane writes it: {e}")));
    assert!(
        rust.contains(
            "::core::option::Option::None => ::core::option::Option::Some(::core::option::Option::None)"
        ),
        "a dialed instance's listener is absent"
    );
    let c11 = flat(c11_of(m()).unwrap_or_else(|e| panic!("the C11 lane writes it: {e}")));
    assert!(
        c11.contains("_row->listener.present = came_in_on != 0u;"),
        "the listener is present for a listener's position alone"
    );
    assert!(
        c11.contains("sce_link_listening_open(&sm->link_listening.kept[minted.slot], minted.generation, 0u);"),
        "a dial's completion publishes no listener"
    );
}
