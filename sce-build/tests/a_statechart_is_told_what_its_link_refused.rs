// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! A statechart that imports a link which names the event its refusals are
//! posted as (docs/adr/0111, D2, as amended 2026-12-08): each frame, or value
//! of one, the link's framer, a row's codec or every row refuses is an event of
//! the machine, whose data is the record `sce:std/link/link_refusal.scxml` as the
//! machine holds it: the handle of the instance as `link`, the link's own
//! `path`, the standard record's `reason`, `offset`, `closes` and `untold`,
//! and the framer's view as an optional `header`.
//!
//! A refusal is never lost: the inbox of a C11 machine is bounded, so a
//! refusal it has no room for is held in the latch of its instance, and the
//! record's `untold` tells how many more the latch counted into it.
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
    judge_refusal_codecs, refusal_closes, refusal_path_alias, refusal_path_enum, row_alias,
    view_alias, RefusalCodecs, CLOSES_FIELD, HEADER_FIELD, LINK_FIELD, NO_ROW_VARIANT,
    OFFSET_FIELD, PATH_FIELD, REASON_FIELD, REASON_OTHER, REASON_OVERSIZE, REASON_UNMATCHED,
    UNTOLD_FIELD,
};
use sce_build::forge::model::{EnumModel, EnumRef, ForgeDocument, SceType};
use sce_build::forge::parser::{parse_forge, parse_forge_with_imports};
use sce_build::forge::value_type::ValueType;
use sce_build::generator::Language;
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

/// The definition in `c11` of the function whose head starts with `head`, to
/// the line that closes its body.
fn c11_function<'c>(c11: &'c str, head: &str) -> &'c str {
    let start = c11
        .find(head)
        .unwrap_or_else(|| panic!("the C11 machine writes {head}:\n{c11}"));
    let end = start
        + c11[start..]
            .find("\n}\n")
            .unwrap_or_else(|| panic!("{head} ends"));
    &c11[start..end]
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
    assert_eq!(path.name, "refusal_path_of_link_events_audited");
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

/// The standard enum of refusal reasons, parsed.
fn standard_reasons() -> EnumModel {
    let text = std::fs::read_to_string(repository().join("stdlib/link/refusal_reason.scxml"))
        .expect("read the standard enum");
    match parse_forge(
        &text,
        DocumentLabel {
            identifier: "refusal_reason",
            diagnostic_label: "refusal_reason",
        },
    ) {
        Ok(Some(ForgeDocument::Enum(reasons))) => reasons,
        other => panic!("the standard enum parses as an enum: {other:?}"),
    }
}

/// The standard enum of a refusal's reason names the link's own two reasons,
/// every failure a decode answers and a refusal outside them, each once and
/// each with a number of its own. Red if a failure is added to the vocabulary
/// and not to `stdlib/link/refusal_reason.scxml`, which a coupling would then
/// have no value for. It reads no order and no density from the numbers: they
/// are given once and kept (`a_reason_keeps_the_number_it_was_given`).
#[test]
fn the_standard_reasons_name_every_failure_a_decode_answers() {
    let reasons = standard_reasons();
    let mut expected = vec![REASON_OVERSIZE.to_string(), REASON_UNMATCHED.to_string()];
    expected.extend(CodecFailure::ALL.iter().map(|f| f.refusal_reason()));
    expected.push(REASON_OTHER.to_string());
    expected.sort();
    let mut declared: Vec<String> = reasons.variants.iter().map(|v| v.name.clone()).collect();
    declared.sort();
    assert_eq!(declared, expected);
    let numbers: std::collections::BTreeSet<i128> =
        reasons.variants.iter().map(|v| v.value).collect();
    assert_eq!(
        numbers.len(),
        reasons.variants.len(),
        "a number is given twice"
    );
    assert_eq!(reasons.underlying_type, SceType::Uint8);
    assert_eq!(
        (
            CodecFailure::NeedMoreBytes.refusal_reason(),
            CodecFailure::InvalidUtf8.refusal_reason(),
        ),
        ("needMoreBytes".to_string(), "invalidUtf8".to_string())
    );
}

/// A reason's number travels on a link between peers built at different
/// revisions, so each name keeps the number it was first given and a new name
/// takes the next free one: the enumeration is append-only. Red if a reason is
/// renumbered or removed; a new reason is added to this table with its number.
#[test]
fn a_reason_keeps_the_number_it_was_given() {
    let given: &[(&str, i128)] = &[
        ("oversize", 0),
        ("unmatched", 1),
        ("needMoreBytes", 2),
        ("lengthOutOfRange", 3),
        ("tooManyElements", 4),
        ("vleWidthOverflow", 5),
        ("invalidUtf8", 6),
        ("undeclaredEnumValue", 7),
        ("capacityExceeded", 8),
        ("variantArmNotBuilt", 9),
        ("fixedValueMismatch", 10),
        ("valueOutOfRange", 11),
        ("bytesAllZero", 12),
        ("cborMalformed", 13),
        ("cborWrongType", 14),
        ("cborDuplicateKey", 15),
        ("cborUnknownVariant", 16),
        ("cborUnionEntries", 17),
        ("cborRequiredKeyMissing", 18),
        ("cborWrongLength", 19),
        ("cborTooDeep", 20),
        ("cborOutOfRange", 21),
        ("lineMalformed", 22),
        ("lineRequiredMissing", 23),
        ("lineTooMany", 24),
        ("lineTooLong", 25),
        ("lineBadEscape", 26),
        ("lineBadValue", 27),
        ("other", 28),
        ("tagRefused", 29),
        ("tagUnmatched", 30),
    ];
    let reasons = standard_reasons();
    assert_eq!(variants(&reasons), given.to_vec());
}

/// The record a refusal's event carries: the handle of the instance, as a
/// row's record holds it, the link's own path, the fields of the standard
/// record, and the framer's view where the framer read it. Red if a field of
/// `link_refusal` is dropped, moved or held as another type.
#[test]
fn the_refusal_s_event_carries_the_standard_record_as_the_machine_holds_it() {
    assert_eq!(
        (
            PATH_FIELD,
            REASON_FIELD,
            OFFSET_FIELD,
            CLOSES_FIELD,
            UNTOLD_FIELD
        ),
        ("path", "reason", "offset", "closes", "untold")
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
            field(UNTOLD_FIELD, ValueType::Scalar(SceType::Uint32)),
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
    for unit in ["link_events_audited", "link_refusal", "refusal_reason"] {
        assert!(
            auditor.iter().any(|name| name == unit),
            "{unit} is reached: {auditor:?}"
        );
    }
    let sessions = reached("link_events_sessions.scxml");
    assert!(
        !sessions.iter().any(|name| name == "link_refusal"),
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
        // The link reads datagrams, so its refusal has no member that says
        // the instance closes, and none of them closes it.
        "closes: false,",
        // The inbox this coupling posts into takes every refusal, so the
        // latch of an instance counts none into another.
        "untold: 0,",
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

/// Whether a refusal of the link `name`, a document of `dir`, says the
/// instance closes, as a machine that imports the link reads it.
fn says_it_closes(dir: &Path, name: &str) -> bool {
    let text = std::fs::read_to_string(dir.join(name)).expect("read the link");
    let parsed = match parse_forge_with_imports(
        &text,
        DocumentLabel {
            identifier: name,
            diagnostic_label: name,
        },
    ) {
        Ok(Some(parsed)) => parsed,
        other => panic!("{name} parses as a document of its kind: {other:?}"),
    };
    let ForgeDocument::Link(link) = &parsed.document else {
        panic!("{name} is a link");
    };
    refusal_closes(link, dir, &parsed.imports)
}

/// The link `name`, a document of the committed ones, as `language` writes
/// its own types.
fn link_of(name: &str, language: Language) -> String {
    sce_build::compile_forge_file(
        &fixtures().join(name),
        language,
        &[],
        &sce_build::ForgeCompileOptions::default(),
    )
    .unwrap_or_else(|refused| panic!("{name} generates for {language:?}: {}", refused.error))
    .files
    .iter()
    .map(|(_, text)| text.as_str())
    .collect::<Vec<_>>()
    .join("\n")
}

/// docs/adr/0111, D2, and the amendment of 2026-12-07: a refusal says the
/// instance closes only where the link's stream can lose where its frames
/// start, and the refusal of any other link has no member for it. A machine
/// that imports a link reads which it is as the link's own generation does,
/// so its coupling reads the member only of a refusal that has it. Red if
/// `refusal_closes` reads another fact than the one the link's types are
/// written from.
#[test]
fn a_machine_reads_whether_a_refusal_closes_as_its_link_s_own_types_say_it() {
    for (name, closes) in [
        // A link that reads datagrams reads no stream.
        ("link_events_audited.scxml", false),
        // The framer reads past its header, so it judges no header alone.
        ("link_events_stream.scxml", false),
        // The framer's decode of a header refuses none, and its length
        // counts what follows.
        ("link_events_header.scxml", false),
        // A length that counts the whole frame can state one shorter than
        // the header.
        ("link_events_counted.scxml", true),
        // The framer's closed enum refuses a header.
        ("link_events_judged.scxml", true),
    ] {
        assert_eq!(says_it_closes(&fixtures(), name), closes, "{name}");
        assert_eq!(
            link_of(name, Language::C11).contains("    bool closes;"),
            closes,
            "{name}: the C11 refusal"
        );
        assert_eq!(
            link_of(name, Language::Rust).contains("    pub closes: bool,"),
            closes,
            "{name}: the Rust refusal"
        );
    }
}

/// A framer's enum whose set is open reads a value from every carrier, so
/// its decode of a header refuses none: the judged link, its framer's enum
/// opened, loses no boundary, and its refusal says nothing of closing. Red
/// if a machine reads every enum of a framer as closed, or reads the framer's
/// enums from another directory than the framer's own.
#[test]
fn a_framer_s_open_enum_refuses_no_header_where_a_machine_reads_the_link() {
    let dir = tempfile::tempdir().expect("a scratch directory");
    for name in ["link_events_kinded_frame.scxml", "link_events_judged.scxml"] {
        let committed = std::fs::read_to_string(fixtures().join(name)).expect("read a document");
        std::fs::write(dir.path().join(name), committed).expect("copy a document");
    }
    let closed =
        std::fs::read_to_string(fixtures().join("link_events_kind.scxml")).expect("read the enum");
    let open = closed.replace(
        "sce:underlying-type=\"uint8\">",
        "sce:underlying-type=\"uint8\" sce:strict-variants=\"false\">",
    );
    assert_ne!(open, closed, "the enum's set is opened");
    std::fs::write(dir.path().join("link_events_kind.scxml"), open).expect("write the enum");
    assert!(!says_it_closes(dir.path(), "link_events_judged.scxml"));
}

/// The coupling of each lane writes the record's `closes` from the link's
/// refusal where the refusal has the member, and that the instance stays open
/// where it has none: the committed link reads datagrams, and a copy of it
/// reads a stream by its framer's header, whose length counts the whole
/// frame. Red if a coupling reads the member of a refusal that has none,
/// which no compiler takes, or writes that an instance a lost boundary
/// closes stays open.
#[test]
fn a_coupling_reads_closes_only_of_a_refusal_that_says_it() {
    let datagram = auditor();
    assert!(!datagram.link_kinds[0].refusal_closes);
    let rust = rust_of(datagram).unwrap_or_else(|refused| panic!("it is written: {refused:?}"));
    assert!(rust.contains("closes: false,"));
    assert!(!rust.contains("closes: refusal.closes"));
    let c11 = c11_of(auditor()).unwrap_or_else(|refused| panic!("it is written: {refused:?}"));
    assert!(c11.contains("    _row->closes = false;\n"));
    assert!(!c11.contains("_row->closes = refusal->closes"));

    let stream = audited_link()
        .replace(
            "<sce:link-class>udp</sce:link-class>",
            "<sce:link-class>tcp</sce:link-class>",
        )
        .replace(
            "<sce:framer ref=\"link_events_frame\"/>",
            "<sce:framer ref=\"link_events_frame\" length-field=\"payload_len\" \
             length-counts=\"frame\"/>",
        );
    assert!(
        stream.contains("<sce:link-class>tcp</sce:link-class>")
            && stream.contains("length-counts=\"frame\""),
        "the copy reads a stream by its framer's header"
    );
    let state = r#"<transition event="audited.refused" cond="_event.data.closes"><assign location="count" expr="count + 1"/></transition>"#;
    let read = || {
        read_beside(
            &document(AUDITED, state),
            &[("link_events_audited.scxml", stream.as_str())],
        )
        .unwrap_or_else(|error| panic!("the document parses: {error:?}"))
    };
    assert!(read().link_kinds[0].refusal_closes);
    let rust = rust_of(read()).unwrap_or_else(|refused| panic!("it is written: {refused:?}"));
    assert!(rust.contains("closes: refusal.closes,"));
    let c11 = c11_of(read()).unwrap_or_else(|refused| panic!("it is written: {refused:?}"));
    assert!(c11.contains("    _row->closes = refusal->closes;\n"));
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
/// refused by name, in each lane that writes one. Red if a coupling writes
/// both.
#[test]
fn a_link_imported_under_the_name_a_refusal_is_posted_through_is_refused() {
    let root = format!(
        "{AUDITED}\n  <sce:import kind=\"link\" src=\"link_events_session.scxml\" as=\"refused_audited\"/>"
    );
    let read = || {
        read_beside(&document(&root, ""), &[])
            .unwrap_or_else(|error| panic!("the document parses: {error:?}"))
    };
    for (lane, written) in [("Rust", rust_of(read())), ("C11", c11_of(read()))] {
        match written.map_err(|refused| *refused) {
            Err(GenerateError::UnsupportedFeature { detail, .. }) => {
                assert!(detail.contains("post_refused_audited"), "{lane}: {detail}");
                assert!(detail.contains("'refused_audited'"), "{lane}: {detail}");
            }
            Err(other) => panic!("{lane}: refused, but not as the coupling refuses it: {other:?}"),
            Ok(_) => panic!("{lane}: two posts of one name are refused"),
        }
    }
}

/// docs/adr/0111, D2, as amended 2026-12-08: the C11 machine is told each
/// refusal through the coupling it writes beside the link's header: under the
/// drive by `_refused_audited`, off it by `_post_refused_audited`. The record
/// is made in two steps, as a row's is: the refusal is held to the record,
/// its path one the link declares, and the record is written of it, each path
/// and reason the machine's own value for it, a codec's refusal named by its
/// status and one outside the vocabulary a decode answers the enum's `other`,
/// the bytes read held to 32 bits, and the framer's value made where the
/// link's refusal points at one. The machine holds the handle to the link's
/// table where it takes the event.
#[test]
fn the_c11_machine_is_told_each_refusal_through_its_coupling() {
    let c11 = c11_of(auditor()).unwrap_or_else(|refused| panic!("it is written: {refused:?}"));
    for written in [
        "#include \"link_events_audited.h\"",
        "bool link_events_auditor_refused_audited(link_events_auditor_t *sm, sce_slot_index_t instance,",
        "sce_link_post_t link_events_auditor_post_refused_audited(link_events_auditor_t *sm, sce_slot_index_t instance,",
        "const link_events_audited_refusal_t *refusal);",
        "        link_events_auditor_audited_refused_payload_t audited_refused;\n",
        "SCE_SM_FN static bool link_events_auditor_refusal_fits_audited_refused(\
         const link_events_audited_refusal_t *refusal) {\n    \
         const link_events_auditor_audited_refused_payload_t *const _row = NULL;\n",
        "SCE_SM_FN static void link_events_auditor_refusal_make_audited_refused(\
         link_events_auditor_audited_refused_payload_t *_row, sce_slot_index_t instance,\n",
        "    _row->link.slot = instance.slot;\n    _row->link.generation = instance.generation;\n    \
         switch (refusal->path) {\n    \
         case LINK_EVENTS_AUDITED_REFUSAL_PATH_LINK_EVENTS_FRAME:\n        \
         _row->path = REFUSAL_PATH_OF_LINK_EVENTS_AUDITED_LINK_EVENTS_FRAME;\n        break;\n",
        "    case LINK_EVENTS_AUDITED_REFUSAL_PATH_NO_ROW:\n        \
         _row->path = REFUSAL_PATH_OF_LINK_EVENTS_AUDITED_NO_ROW;\n        break;\n",
        "    case LINK_EVENTS_AUDITED_REFUSAL_REASON_OVERSIZE:\n        \
         _row->reason = REFUSAL_REASON_OVERSIZE;\n        break;\n    \
         case LINK_EVENTS_AUDITED_REFUSAL_REASON_UNMATCHED:\n        \
         _row->reason = REFUSAL_REASON_UNMATCHED;\n        break;\n    default:\n",
        "        case SCE_FORGE_CODEC_NEED_MORE_BYTES:\n            \
         _row->reason = REFUSAL_REASON_NEED_MORE_BYTES;\n            break;\n",
        "        case SCE_FORGE_CODEC_LINE_BAD_VALUE:\n            \
         _row->reason = REFUSAL_REASON_LINE_BAD_VALUE;\n            break;\n        \
         default:\n            _row->reason = REFUSAL_REASON_OTHER;\n            break;\n",
        "    _row->offset = sce_forge_length_within_bound(refusal->offset, UINT32_MAX) \
         ? (uint32_t)refusal->offset : UINT32_MAX;\n    _row->closes = false;\n    \
         _row->header.present = refusal->header != NULL;\n    \
         if (refusal->header != NULL) {\n        \
         _row->header.value.msg_id = (*refusal->header).msg_id;\n        \
         _row->header.value.payload_len = (*refusal->header).payload_len;\n    }\n",
        "    if (!link_events_auditor_refusal_fits_audited_refused(refusal)) {\n        \
         return false;\n    }\n    \
         memset(&sm->received.audited_refused, 0, sizeof(sm->received.audited_refused));\n    \
         link_events_auditor_refusal_make_audited_refused(&sm->received.audited_refused, instance, \
         refusal);\n    \
         return link_events_auditor_lend_audited_refused(sm, &sm->received.audited_refused);\n",
        "SCE_SM_FN static bool link_events_auditor_lend_audited_refused(link_events_auditor_t *sm, \
         const link_events_auditor_audited_refused_payload_t *payload) {",
        "    case LINK_EVENTS_AUDITOR_PAYLOAD_AUDITED_REFUSED:\n        \
         return sce_link_holds(sm->links.audited_entries, 1u,",
        "    input->as.event.event = LINK_EVENTS_AUDITOR_EVENT_AUDITED_REFUSED;\n    \
         input->as.event.payload.tag = LINK_EVENTS_AUDITOR_PAYLOAD_AUDITED_REFUSED;\n    \
         link_events_auditor_refusal_make_audited_refused(&input->as.event.payload.as.audited_refused, \
         posted->instance, posted->refusal);\n",
        "    if (sm == NULL || refusal == NULL || !link_events_auditor_refusal_fits_audited_refused(refusal)) {\n        \
         return SCE_LINK_POST_UNFIT;\n",
    ] {
        assert!(c11.contains(written), "the C11 machine writes {written}:\n{c11}");
    }
    // docs/adr/0086, section 8, item 8: a save leaves out the record of a
    // refusal, as it leaves out a row's.
    let saved = c11_function(
        &c11,
        "SCE_SM_FN static bool link_events_auditor_saved_holds_link_record(\
         const link_events_auditor_queued_event_t *queued) {\n",
    );
    assert!(
        saved.contains("    case LINK_EVENTS_AUDITOR_PAYLOAD_AUDITED_REFUSED:\n"),
        "a save tells the entry that holds a refusal's record:\n{saved}"
    );
    // A refusal is held to the paths the link declares, and its header, of
    // numbers alone, to no bound.
    let fits = c11_function(
        &c11,
        "SCE_SM_FN static bool link_events_auditor_refusal_fits_audited_refused(",
    );
    assert!(
        fits.ends_with(
            "    switch (refusal->path) {\n    \
             case LINK_EVENTS_AUDITED_REFUSAL_PATH_LINK_EVENTS_FRAME:\n    \
             case LINK_EVENTS_AUDITED_REFUSAL_PATH_LINK_EVENTS_GREETING:\n    \
             case LINK_EVENTS_AUDITED_REFUSAL_PATH_LINK_EVENTS_BATCH:\n    \
             case LINK_EVENTS_AUDITED_REFUSAL_PATH_NO_ROW:\n        break;\n    \
             default:\n        return false;\n    }\n    return true;"
        ),
        "a refusal is held to the link's paths:\n{fits}"
    );
    for seam in [
        "link_events_auditor_raise_audited_refused_typed(",
        "link_events_auditor_process_audited_refused_with(",
    ] {
        assert!(
            !c11.contains(seam),
            "no inject seam or lend of a host raises a refusal: {seam}"
        );
    }
    let sessions = c11_of(committed("link_events_sessions.scxml"))
        .unwrap_or_else(|refused| panic!("it is written: {refused:?}"));
    assert!(
        !sessions.contains("link_events_sessions_refused_session("),
        "a link that posts no refusal is told none"
    );
}

/// Each of `parts` is in `text`, one after the other.
fn in_order(text: &str, parts: &[&str]) {
    let mut from = 0;
    for part in parts {
        let at = text[from..]
            .find(part)
            .unwrap_or_else(|| panic!("`{part}` follows what is written before it:\n{text}"));
        from += at + part.len();
    }
}

/// docs/adr/0111, D2, "A refusal is never lost", as amended 2026-12-08: the
/// inbox of a C11 machine is bounded, so its coupling holds a refusal the
/// inbox has no room for in the latch of its instance, one beside each entry
/// of the link's table with the record it orders. A post of a refusal is
/// counted into the one the latch holds before it is offered to the inbox,
/// held where the inbox has no room, and counted as a post the inbox refused
/// only where the latch stands for another instance; a row's event does not
/// pass a refusal held. The machine's drain posts what the latches hold, the
/// record's `untold` written in the step that empties the latch, and an entry
/// is minted with its latch. Red if a refusal's post drops what the inbox
/// refuses, if the count is read before the slot is the refusal's, or if a
/// table with latches is minted past them.
#[test]
fn the_c11_machine_holds_a_refusal_its_inbox_has_no_room_for_in_a_latch() {
    let c11 = c11_of(auditor()).unwrap_or_else(|refused| panic!("it is written: {refused:?}"));
    for written in [
        "#include \"sce/link_latch.h\"",
        "    sce_link_latch_t audited_latches[1];\n    \
         link_events_auditor_audited_refused_payload_t audited_held[1];\n",
        "    link_events_auditor_link_latches_t link_latches;\n",
        "SCE_SM_FN static void link_latches_flush(link_events_auditor_t *sm);",
        "    return sce_link_mint_latched(sm->links.audited_entries, \
         sm->link_latches.audited_latches, 1u,\n",
        "    if (!link_mint_audited(sm, &minted)) {\n        return SCE_LINK_FULL;\n",
        "    if (instance.slot < 1u &&\n        \
         sce_link_latch_holds(&sm->link_latches.audited_latches[instance.slot], \
         instance.generation)) {\n        sce_inbox_count_refusal(&sm->inbox);\n        \
         return SCE_LINK_POST_FULL;\n    }\n",
        "    input->as.event.payload.as.audited_refused = *latched->held;\n    \
         input->as.event.payload.as.audited_refused.untold = \
         sce_link_latch_taken(latched->latch);\n",
    ] {
        assert!(
            c11.contains(written),
            "the C11 machine writes {written}:\n{c11}"
        );
    }
    let post = c11_function(
        &c11,
        "SCE_SM_FN sce_link_post_t link_events_auditor_post_refused_audited(",
    );
    in_order(
        post,
        &[
            "latch = instance.slot < 1u ? &sm->link_latches.audited_latches[instance.slot] : NULL;",
            "if (latch != NULL && sce_link_latch_count(latch, instance.generation)) {\n        \
             return SCE_LINK_POST_HELD;",
            "if (sce_inbox_offer_with(",
            "return SCE_LINK_POST_TAKEN;",
            "switch (sce_link_latch_hold(latch, instance.generation)) {",
            "case SCE_LINK_LATCH_HOLD_WRITE: {",
            "memset(held, 0, sizeof(*held));",
            "link_events_auditor_refusal_make_audited_refused(held, instance, refusal);",
            "sce_link_latch_publish(latch);",
            "sce_inbox_wake(&sm->inbox);",
            "return SCE_LINK_POST_HELD;",
            "case SCE_LINK_LATCH_HOLD_COUNTED:\n            return SCE_LINK_POST_HELD;",
            "sce_inbox_count_refusal(&sm->inbox);\n    return SCE_LINK_POST_FULL;",
        ],
    );
    assert!(
        !post.contains("sce_inbox_post_with("),
        "a refusal the latch holds is no post the inbox refused:\n{post}"
    );
    let flush = c11_function(
        &c11,
        "SCE_SM_FN static void link_latches_flush(link_events_auditor_t *sm) {",
    );
    in_order(
        flush,
        &[
            "for (uint32_t slot = 0u; slot < 1u; ++slot) {",
            "if (!sce_link_latch_take(latched.latch)) {\n            continue;",
            "if (!sce_inbox_offer_with(",
            "link_events_auditor_link_latched_write_refused_audited, &latched)) {",
            "sce_link_latch_put_back(latched.latch);\n            return;",
        ],
    );
    let drain = c11_function(
        &c11,
        "SCE_SM_FN static void drain_inbox(link_events_auditor_t *sm) {",
    );
    in_order(
        drain,
        &["sm->draining_inbox = false;", "link_latches_flush(sm);"],
    );

    // A link that posts no refusal has no latch, and its table is minted as
    // it stands.
    let sessions = c11_of(committed("link_events_sessions.scxml"))
        .unwrap_or_else(|refused| panic!("it is written: {refused:?}"));
    assert!(
        !sessions.contains("link_latch"),
        "a link that posts no refusal keeps no latch"
    );
    assert!(
        sessions.contains("    return sce_link_mint(sm->links.session_entries, "),
        "and mints its table as it stands:\n{sessions}"
    );
}

/// docs/adr/0086, section 8, items 7 and 8: the event a link's refusals are
/// posted as is the coupling's input of the slot of `_event.data` whether or
/// not a transition takes it, and says how it arrives. The machine takes a
/// refusal as its typed record, lent under the drive and kept by a post, so an
/// entry holds the record and none holds its text. Red if the event is sized
/// as a row's or as one any host hands the machine as text, left out where no
/// transition takes it, or said to be held as text by an entry.
#[test]
fn the_c11_slot_of_event_data_holds_a_refusal_as_its_coupling_s_input() {
    let input = |c11: &str| -> String {
        let opening = format!("`{REFUSED}` (");
        c11.lines()
            .find(|line| line.trim_start().starts_with(&opening))
            .unwrap_or_else(|| panic!("{REFUSED} is an input of the slot:\n{c11}"))
            .to_string()
    };
    let taken = c11_of(auditor()).unwrap_or_else(|refused| panic!("it is written: {refused:?}"));
    let untaken = c11_of(
        read_beside(&document(AUDITED, ""), &[])
            .unwrap_or_else(|error| panic!("the document parses: {error:?}")),
    )
    .unwrap_or_else(|refused| panic!("it is written: {refused:?}"));
    for c11 in [&taken, &untaken] {
        let line = input(c11);
        assert!(
            line.contains("), which the refusals of a link are posted as: ")
                && line.ends_with(" bytes of text, which no entry holds"),
            "{line}"
        );
    }
}
