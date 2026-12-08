// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! A statechart that imports a link which names the event its refusals are
//! posted as (docs/adr/0111, D2, as amended 2026-12-08): each frame, or value
//! of one, the link's framer, a row's codec or every row refuses is an event of
//! the machine, whose data is the record `sce:std/link/refusal.scxml` as the
//! machine holds it: the handle of the instance as `link`, the link's own
//! `path`, the standard record's `reason`, `offset` and `closes`, and the
//! framer's view as an optional `header`.
//!
//! The committed document is
//! `tests/forge/conformance/link_events/link_events_auditor.scxml`, read with
//! its imports. Each refusal is a document of its own, written beside copies
//! of the links and the codecs it imports, so the refusal is the one rule it
//! breaks.

use std::path::{Path, PathBuf};

use sce_build::forge::codec_failure::CodecFailure;
use sce_build::forge::error::{ForgeError, GenerateError, ValidationError};
use sce_build::forge::link_rows::{
    judge_refusal_codecs, refusal_path_alias, refusal_path_enum, row_alias, view_alias,
    RefusalCodecs, CLOSES_FIELD, HEADER_FIELD, LINK_FIELD, NO_ROW_VARIANT, OFFSET_FIELD,
    PATH_FIELD, REASON_FIELD, REASON_OTHER, REASON_OVERSIZE, REASON_UNMATCHED,
};
use sce_build::forge::model::{EnumModel, EnumRef, ForgeDocument, SceType};
use sce_build::forge::parser::parse_forge;
use sce_build::forge::value_type::ValueType;
use sce_build::import_closure::{walk, WalkOptions};
use sce_build::model::{SCXMLModel, LINK_REFUSAL_SRC, SLOT_INDEX_SRC};
use sce_build::parser::SCXMLParser;
use sce_build::DocumentLabel;

fn repository() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("sce-build has a parent")
        .to_path_buf()
}

fn fixtures() -> PathBuf {
    repository().join("tests/forge/conformance/link_events")
}

/// The statechart `name` of the committed documents, parsed from its file so
/// its imports resolve.
fn committed(name: &str) -> SCXMLModel {
    let path = fixtures().join(name);
    SCXMLParser::new()
        .parse_file(path.to_str().expect("a utf-8 path"))
        .unwrap_or_else(|e| panic!("{name} parses: {:?}", e.error))
}

/// The committed machine that is told what its link refused.
fn auditor() -> SCXMLModel {
    committed("link_events_auditor.scxml")
}

/// The links a document here imports, and the codecs they read.
const BESIDE: &[&str] = &[
    "link_events_audited.scxml",
    "link_events_session.scxml",
    "link_events_dialed.scxml",
    "link_events_frame.scxml",
    "link_events_greeting.scxml",
    "link_events_batch.scxml",
    "link_events_item.scxml",
];

/// The committed link the auditor imports.
fn audited_link() -> String {
    std::fs::read_to_string(fixtures().join("link_events_audited.scxml")).expect("read the link")
}

/// A `sce-static` document whose root carries `root`, its imports among it,
/// and whose one state `s0` carries `state`.
fn document(root: &str, state: &str) -> String {
    format!(
        r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" datamodel="sce-static" name="auditor" initial="s0">
  {root}
  <datamodel>
    <data id="count" sce:type="uint32" expr="0"/>
  </datamodel>
  <state id="s0">{state}</state>
</scxml>"#
    )
}

/// The import of the committed link as `audited`.
const AUDITED: &str = r#"<sce:import kind="link" src="link_events_audited.scxml" as="audited"/>"#;

/// `text` parsed from a file of its own beside copies of the committed links
/// and codecs (`extra` written beside them too, a committed one's place
/// taken by the copy of its name), so its imports resolve.
fn read_beside(text: &str, extra: &[(&str, &str)]) -> Result<SCXMLModel, ForgeError> {
    let dir = tempfile::tempdir().expect("a scratch directory");
    for name in BESIDE {
        let committed = std::fs::read_to_string(fixtures().join(name)).expect("read a document");
        std::fs::write(dir.path().join(name), committed).expect("copy a document");
    }
    for (name, written) in extra {
        std::fs::write(dir.path().join(name), written).expect("write a document");
    }
    let path = dir.path().join("auditor.scxml");
    std::fs::write(&path, text).expect("write the document");
    SCXMLParser::new()
        .parse_file(path.to_str().expect("a utf-8 path"))
        .map_err(|e| e.error)
}

fn refusal(text: &str, extra: &[(&str, &str)]) -> ForgeError {
    match read_beside(text, extra) {
        Ok(_) => panic!("the document is refused"),
        Err(error) => error,
    }
}

/// The `validation/duplicate-id` refusal `error` is: what is named twice, and
/// the name.
fn named_twice(error: ForgeError) -> (String, String) {
    match error {
        ForgeError::Validation(refused) => match *refused {
            ValidationError::DuplicateId { what, id, .. } => (what, id),
            other => panic!("refused, but not for a name taken twice: {other:?}"),
        },
        other => panic!("refused by something other than validation: {other:?}"),
    }
}

/// The statechart `m`, as the Rust lane writes it, or its refusal.
fn rust_of(mut m: SCXMLModel) -> Result<String, GenerateError> {
    sce_build::host_processor_analyzer::declare_host_surfaces(&mut m, &[], &[])
        .expect("nothing of the host's own is declared");
    sce_build::generator::generate(
        &m,
        &sce_build::find_template_dir_for(sce_build::generator::Language::Rust),
        false,
    )
}

fn field(id: &str, ty: ValueType) -> (String, ValueType) {
    (id.to_string(), ty)
}

fn record(alias: &str) -> ValueType {
    ValueType::Record {
        alias: alias.to_string(),
    }
}

fn an_enum(alias: &str) -> ValueType {
    ValueType::Scalar(SceType::Enum(EnumRef {
        alias: alias.to_string(),
    }))
}

/// The variants of `model`, each with its value.
fn variants(model: &EnumModel) -> Vec<(&str, i128)> {
    model
        .variants
        .iter()
        .map(|variant| (variant.name.as_str(), variant.value))
        .collect()
}

/// The alias the schema of `event` holds the enum of its field `id` under.
fn enum_alias<'m>(m: &'m SCXMLModel, event: &str, id: &str) -> &'m str {
    let schema = m
        .imported_event_schemas
        .get(event)
        .unwrap_or_else(|| panic!("{event} is typed"));
    let held = schema
        .fields
        .iter()
        .find(|held| held.id == id)
        .unwrap_or_else(|| panic!("{event} carries {id}"));
    match &held.sce_type {
        ValueType::Scalar(SceType::Enum(reference)) => &reference.alias,
        other => panic!("{id} of {event} is no enum: {other:?}"),
    }
}

const REFUSED: &str = "audited.refused";
const CODECS: [&str; 3] = [
    "link_events_frame",
    "link_events_greeting",
    "link_events_batch",
];

/// A refusal names the codec that refused by the alias the link imports it
/// under: the framer first, then each codec a row decodes by, once, in the
/// order the rows first name them. Red if a codec two rows decode by is named
/// twice, or the framer again where a row decodes by it.
#[test]
fn a_refusal_names_each_codec_of_its_link_once_the_framer_first() {
    let mut codecs = RefusalCodecs::of_framer("frame");
    assert!(codecs.name("greeting"), "a codec no refusal names yet");
    assert!(!codecs.name("greeting"), "two rows decode by it");
    assert!(!codecs.name("frame"), "a row that decodes by the framer");
    assert!(codecs.name("batch"));
    assert_eq!(codecs.into_aliases(), ["frame", "greeting", "batch"]);

    let link = match parse_forge(
        &audited_link(),
        DocumentLabel {
            identifier: "link_events_audited",
            diagnostic_label: "link_events_audited",
        },
    ) {
        Ok(Some(ForgeDocument::Link(link))) => link,
        other => panic!("the committed link parses as a link: {other:?}"),
    };
    assert_eq!(RefusalCodecs::of(&link).into_aliases(), CODECS);
}

/// The enum of a link's path is the link's own: a variant named after each
/// codec's alias, numbered from 0 in their order, and a frame no row holds for
/// last, under the alias the machine's text names it by. Red if the numbering
/// leaves the order of the codecs, which is the order of the link's own enum.
#[test]
fn the_enum_of_a_path_numbers_the_codecs_in_their_order_and_no_row_last() {
    assert_eq!(refusal_path_alias("audited"), "AuditedRefusalPath");
    assert_eq!(refusal_path_alias("far_peer"), "FarPeerRefusalPath");
    let codecs = ["frame".to_string(), "greeting".to_string()];
    let path = refusal_path_enum("link_events_audited", &codecs);
    assert_eq!(path.name, "link_events_audited_refusal_path");
    assert_eq!(path.underlying_type, SceType::Uint8);
    assert!(path.strict_variants, "a path is one of the link's own");
    assert_eq!(
        variants(&path),
        [("frame", 0), ("greeting", 1), (NO_ROW_VARIANT, 2)]
    );
    assert_eq!(NO_ROW_VARIANT, "noRow");
}

/// A path is a value of a `uint8` named after its codec: a codec imported
/// under a name a machine spells as it spells a frame no row holds for is
/// refused, two codecs a machine spells alike are, and so are more codecs than
/// the enum has values for beside that frame's. Red if a bound moves, or if
/// the names are compared as the link writes them and not as a machine spells
/// them: `no_row` and `noRow` are one variant of a Rust enum and one
/// enumerator of a C11 one.
#[test]
fn the_codecs_a_refusal_names_are_held_to_the_enum_of_its_path() {
    let named = |count: usize| -> Vec<String> { (0..count).map(|i| format!("c{i}")).collect() };
    let of =
        |aliases: &[&str]| -> Vec<String> { aliases.iter().map(|a| (*a).to_string()).collect() };
    assert_eq!(judge_refusal_codecs(&named(255)), Ok(()));
    let over = judge_refusal_codecs(&named(256)).expect_err("256 codecs and a frame no row holds");
    assert!(
        over.contains("its refusals name 256 codecs") && over.contains("holds 255"),
        "{over}"
    );
    let taken = judge_refusal_codecs(&of(&["frame", NO_ROW_VARIANT]))
        .expect_err("a codec named as a frame no row holds for");
    assert!(taken.contains("a codec it imports as 'noRow'"), "{taken}");
    let spelled = judge_refusal_codecs(&of(&["frame", "no_row"]))
        .expect_err("a codec a machine spells as a frame no row holds for");
    assert!(
        spelled.contains("a codec it imports as 'no_row'"),
        "{spelled}"
    );
    let alike = judge_refusal_codecs(&of(&["frame", "wide_body", "wideBody"]))
        .expect_err("two codecs a machine spells alike");
    assert!(
        alike.contains("the codecs it imports as 'wide_body' and 'wideBody'"),
        "{alike}"
    );
    assert_eq!(
        judge_refusal_codecs(&of(&["frame", "wide_body", "wide"])),
        Ok(())
    );
}

/// The standard enum of a refusal's reason names the link's own two reasons,
/// then every failure a decode answers, in the order the vocabulary declares
/// them, then a refusal outside it. Red if a failure is added to the
/// vocabulary and not to `stdlib/link/refusal_reason.scxml`, which a coupling
/// would then have no value for.
#[test]
fn the_standard_reasons_name_every_failure_a_decode_answers() {
    let text = std::fs::read_to_string(repository().join("stdlib/link/refusal_reason.scxml"))
        .expect("read the standard enum");
    let reasons = match parse_forge(
        &text,
        DocumentLabel {
            identifier: "refusal_reason",
            diagnostic_label: "refusal_reason",
        },
    ) {
        Ok(Some(ForgeDocument::Enum(reasons))) => reasons,
        other => panic!("the standard enum parses as an enum: {other:?}"),
    };
    let mut declared = vec![REASON_OVERSIZE.to_string(), REASON_UNMATCHED.to_string()];
    declared.extend(CodecFailure::ALL.iter().map(|f| f.refusal_reason()));
    declared.push(REASON_OTHER.to_string());
    let expected: Vec<(&str, i128)> = declared.iter().map(String::as_str).zip(0i128..).collect();
    assert_eq!(variants(&reasons), expected);
    assert_eq!(reasons.underlying_type, SceType::Uint8);
    assert_eq!(
        (
            CodecFailure::NeedMoreBytes.refusal_reason(),
            CodecFailure::InvalidUtf8.refusal_reason(),
        ),
        ("needMoreBytes".to_string(), "invalidUtf8".to_string())
    );
}

/// The record a refusal's event carries: the handle of the instance, as a
/// row's record holds it, the link's own path, the fields of the standard
/// record, and the framer's view where the framer read it. Red if a field of
/// `link_refusal` is dropped, moved or held as another type.
#[test]
fn the_refusal_s_event_carries_the_standard_record_as_the_machine_holds_it() {
    assert_eq!(
        (PATH_FIELD, REASON_FIELD, OFFSET_FIELD, CLOSES_FIELD),
        ("path", "reason", "offset", "closes")
    );
    let m = auditor();
    let slot = m
        .host_handle_record(SLOT_INDEX_SRC)
        .expect("a handle's record is imported");
    let alias = row_alias(REFUSED);
    let carried = &m
        .imported_type_scope
        .records
        .get(&alias)
        .unwrap_or_else(|| panic!("the record {alias} is derived"))
        .fields;
    assert_eq!(
        carried.as_slice(),
        [
            field(LINK_FIELD, record(slot)),
            field(PATH_FIELD, an_enum("AuditedRefusalPath")),
            field(REASON_FIELD, an_enum("refusal_reason")),
            field(OFFSET_FIELD, ValueType::Scalar(SceType::Uint32)),
            field(CLOSES_FIELD, ValueType::Scalar(SceType::Bool)),
            field(
                HEADER_FIELD,
                ValueType::Optional {
                    elem: Box::new(record(&view_alias("link_events_frame"))),
                },
            ),
        ]
        .as_slice()
    );
    let schema = m
        .imported_event_schemas
        .get(REFUSED)
        .expect("the refused event is typed");
    assert_eq!(schema.event_name, REFUSED);
    let derived = m
        .imported_records
        .get(&alias)
        .unwrap_or_else(|| panic!("{alias} is a record of the machine"));
    assert_eq!(schema.name, derived.name, "{REFUSED} carries {alias}");
}

/// The refused event is an event of the machine its link raises, which no
/// other producer may post and no row of the link raises. Red if the kind
/// stops keeping the event, or the codecs its refusals name.
#[test]
fn the_refused_event_is_an_event_of_the_machine_its_link_raises() {
    let m = auditor();
    assert_eq!(m.link_kinds.len(), 1);
    let kind = &m.link_kinds[0];
    assert_eq!(kind.alias, "audited");
    assert_eq!(kind.refused.as_deref(), Some(REFUSED));
    assert_eq!(kind.refusal_codecs, CODECS);
    assert_eq!(kind.rows, ["audited.greeting", "audited.item"]);
    assert!(m.events.contains(REFUSED));
    assert_eq!(m.link_refused_by(REFUSED), Some(0));
    assert_eq!(m.link_raised_by(REFUSED), Some(0));
    assert_eq!(m.link_carried_by(REFUSED), Some(0));
    assert!(m.is_link_table_event(REFUSED), "no host injects it");
    assert!(!m.is_link_row(REFUSED), "no row raises it");
    assert_eq!(m.link_refused_by("audited.item"), None);
    assert_eq!(m.link_raised_by("audited.item"), Some(0));
}

/// The machine holds the enum of its link's path with the enums it imports,
/// under the alias its text names it by, and the `reason` of its refused
/// event under the alias it imports the standard enum by. Red if
/// `hold_refusal_enums` stops holding the path.
#[test]
fn the_machine_holds_the_enum_of_its_link_s_path() {
    let m = auditor();
    let path = m
        .imported_enums
        .get("AuditedRefusalPath")
        .expect("the enum of the path is held");
    assert_eq!(
        variants(path),
        [
            ("link_events_frame", 0),
            ("link_events_greeting", 1),
            ("link_events_batch", 2),
            (NO_ROW_VARIANT, 3),
        ]
    );
    assert!(m
        .imported_type_scope
        .enums
        .contains_key("AuditedRefusalPath"));
    assert_eq!(enum_alias(&m, REFUSED, PATH_FIELD), "AuditedRefusalPath");
    assert_eq!(enum_alias(&m, REFUSED, REASON_FIELD), "refusal_reason");
}

/// A machine whose text does not import the standard enum of a reason holds
/// it all the same, as it holds the enum of any schema's field: the document
/// the standard record imports is noted for the link's own refused event.
/// Red if `hold_refusal_enums` stops noting it, which leaves the field naming
/// an enum the machine does not hold.
#[test]
fn a_reason_is_held_by_a_machine_whose_text_does_not_import_its_enum() {
    let state = r#"<transition event="audited.refused" cond="_event.data.closes"><assign location="count" expr="count + 1"/></transition>"#;
    let m = read_beside(&document(AUDITED, state), &[])
        .unwrap_or_else(|error| panic!("the document parses: {error:?}"));
    let alias = enum_alias(&m, REFUSED, REASON_FIELD);
    let held = m
        .schema_enums
        .get(alias)
        .unwrap_or_else(|| panic!("the machine holds the enum {alias} of a reason"));
    assert_eq!(held.name, "refusal_reason");
    let rust = rust_of(m).unwrap_or_else(|refused| panic!("the machine is written: {refused:?}"));
    assert!(
        rust.contains("fn refused_audited("),
        "its coupling is written"
    );
}

/// The record a refusal carries is imported where a link the document imports
/// posts its refusals, and by no document whose links post none. Red if
/// `derive_imports` imports it for every link, or for none.
#[test]
fn the_standard_record_is_imported_only_where_a_link_posts_its_refusals() {
    assert!(auditor().host_handle_record(LINK_REFUSAL_SRC).is_some());
    let sessions = committed("link_events_sessions.scxml");
    assert_eq!(sessions.host_handle_record(LINK_REFUSAL_SRC), None);
    assert_eq!(sessions.link_kinds[0].refused, None);
    assert!(sessions.link_kinds[0].refusal_codecs.is_empty());
}

/// A run that generates the machine reaches the standard record through the
/// link that posts its refusals with it, and the enum the record imports; a
/// link that posts none brings neither. Red if `forge_references` stops
/// naming the record for a link that declares `<sce:refused>`.
#[test]
fn a_link_that_posts_its_refusals_brings_their_record_into_the_run() {
    let reached = |name: &str| -> Vec<String> {
        let document = fixtures().join(name).display().to_string();
        walk(&[document], WalkOptions::default())
            .unwrap_or_else(|refusal| panic!("the walk of {name} is refused: {}", refusal.error))
            .into_iter()
            .map(|unit| unit.name)
            .collect()
    };
    let auditor = reached("link_events_auditor.scxml");
    for unit in ["link_events_audited", "refusal", "refusal_reason"] {
        assert!(
            auditor.iter().any(|name| name == unit),
            "{unit} is reached: {auditor:?}"
        );
    }
    let sessions = reached("link_events_sessions.scxml");
    assert!(
        !sessions.iter().any(|name| name == "refusal"),
        "a link that posts no refusal names no record of one: {sessions:?}"
    );
}

/// docs/adr/0111, D2: the Rust machine is told each refusal through the
/// coupling it writes: under the drive by `refused_audited`, off it by
/// `post_refused_audited`. The event's record is made of the link's own
/// refusal, its path and its reason each a value of the machine's enum for
/// it, a codec's refusal outside the vocabulary a decode answers the enum's
/// `other`, and its header the framer's value where the framer read it. The
/// policy hands the engine the instance back as the link's `link_row`, and
/// no inject seam raises the event.
#[test]
fn the_rust_machine_is_told_each_refusal_through_its_coupling() {
    let rust = rust_of(auditor()).unwrap_or_else(|refused| panic!("it is written: {refused:?}"));
    for written in [
        "fn refusal_of_audited(",
        "refusal: &super::link_events_audited::LinkEventsAuditedRefusal<'_>,",
        "fn refused_audited(",
        "fn post_refused_audited(",
        "super::link_events_audited::LinkEventsAuditedRefusalPath::LinkEventsFrame => LinkEventsAuditorAuditedRefusalPathEnum::LinkEventsFrame,",
        "super::link_events_audited::LinkEventsAuditedRefusalPath::LinkEventsBatch => LinkEventsAuditorAuditedRefusalPathEnum::LinkEventsBatch,",
        "super::link_events_audited::LinkEventsAuditedRefusalPath::NoRow => LinkEventsAuditorAuditedRefusalPathEnum::NoRow,",
        "super::link_events_audited::LinkEventsAuditedRefusalReason::Oversize => LinkEventsAuditorRefusalReasonEnum::Oversize,",
        "super::link_events_audited::LinkEventsAuditedRefusalReason::Unmatched => LinkEventsAuditorRefusalReasonEnum::Unmatched,",
        "super::link_events_audited::LinkEventsAuditedRefusalReason::Codec(error) => match error {",
        "::sce_forge_runtime::codec::CodecError::NeedMoreBytes => LinkEventsAuditorRefusalReasonEnum::NeedMoreBytes,",
        "::sce_forge_runtime::codec::CodecError::LineBadValue => LinkEventsAuditorRefusalReasonEnum::LineBadValue,",
        "_ => LinkEventsAuditorRefusalReasonEnum::Other,",
        "LinkEventsAuditorEvent::AuditedRefused,",
        "link: LinkEventsAuditorSlotIndexRecord { slot: link.slot, generation: link.generation },",
        "closes: refusal.closes,",
        "header: refusal.header.map(|header| LinkEventsAuditorLinkEventsFrameViewRecord { msg_id: header.msg_id, payload_len: header.payload_len }),",
        "LinkEventsAuditorEventData::AuditedRefused(row) => (0, row.link.slot, row.link.generation),",
    ] {
        assert!(rust.contains(written), "the Rust machine writes {written}");
    }
    assert!(
        !rust.contains("fn raise_audited_refused("),
        "no inject seam raises a refusal"
    );
    let sessions = rust_of(committed("link_events_sessions.scxml"))
        .unwrap_or_else(|refused| panic!("it is written: {refused:?}"));
    assert!(
        !sessions.contains("fn refused_session("),
        "a link that posts no refusal is told none"
    );
}

/// An event is posted by one producer: a refused event another link's table
/// posts is refused where the link is imported. Red if the refused event is
/// left out of the events `type_rows` holds to one producer.
#[test]
fn a_refused_event_another_link_s_table_posts_is_refused() {
    let committed = audited_link();
    let twin = committed.replace("event=\"audited.refused\"", "event=\"dialed.closed\"");
    assert_ne!(twin, committed, "the copy renames the refused event");
    let root = format!(
        "{AUDITED}\n  <sce:import kind=\"link\" src=\"link_events_dialed.scxml\" as=\"dialed\"/>"
    );
    let (what, id) = named_twice(refusal(
        &document(&root, ""),
        &[("link_events_audited.scxml", &twin)],
    ));
    assert_eq!(id, "dialed.closed");
    assert!(what.contains("refusals are posted as"), "{what}");
}

/// The enum of a link's path is held under a name of its own: one the
/// document imports something under is refused. Red if the alias is taken
/// from the import it shadows.
#[test]
fn a_name_the_document_imports_under_is_not_taken_for_the_enum_of_a_path() {
    let root = format!(
        "{AUDITED}\n  <sce:import kind=\"enum\" src=\"sce:std/link/close_reason.scxml\" as=\"AuditedRefusalPath\"/>"
    );
    let (what, id) = named_twice(refusal(&document(&root, ""), &[]));
    assert_eq!(id, "AuditedRefusalPath");
    assert!(what.contains("refusal path"), "{what}");
}

/// A codec the link imports under the name a frame no row holds for has in the
/// enum of its path is refused in the link's words, where the link is
/// imported.
#[test]
fn a_codec_named_as_a_frame_no_row_holds_for_is_refused_in_the_link_s_words() {
    let committed = audited_link();
    let renamed = committed
        .replace("as=\"link_events_batch\"", "as=\"noRow\"")
        .replace("decode=\"link_events_batch\"", "decode=\"noRow\"");
    assert_eq!(
        renamed.matches("\"noRow\"").count(),
        2,
        "the copy imports the codec and decodes a row by it"
    );
    match refusal(
        &document(AUDITED, ""),
        &[("link_events_audited.scxml", &renamed)],
    ) {
        ForgeError::Generate(refused) => match *refused {
            GenerateError::InvalidConfig(why) => assert!(
                why.starts_with("link 'link_events_audited': a codec it imports as 'noRow'"),
                "{why}"
            ),
            other => panic!("refused, but not as the link refuses it: {other:?}"),
        },
        other => panic!("refused by something other than generation: {other:?}"),
    }
}

/// A refusal is posted through `post_refused_<link>`: a link imported under
/// that very name would post its rows through it too, so the coupling is
/// refused by name. Red if the Rust coupling writes both.
#[test]
fn a_link_imported_under_the_name_a_refusal_is_posted_through_is_refused() {
    let root = format!(
        "{AUDITED}\n  <sce:import kind=\"link\" src=\"link_events_session.scxml\" as=\"refused_audited\"/>"
    );
    let m = read_beside(&document(&root, ""), &[])
        .unwrap_or_else(|error| panic!("the document parses: {error:?}"));
    match rust_of(m) {
        Err(GenerateError::UnsupportedFeature { detail, .. }) => {
            assert!(detail.contains("post_refused_audited"), "{detail}");
            assert!(detail.contains("'refused_audited'"), "{detail}");
        }
        Err(other) => panic!("refused, but not as the coupling refuses it: {other:?}"),
        Ok(_) => panic!("two posts of one name are refused"),
    }
}
