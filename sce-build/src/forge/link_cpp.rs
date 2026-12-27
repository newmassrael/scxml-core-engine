// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! The links a C++ machine imports (docs/adr/0233, D5 and D6), printed from
//! the plans the Rust and the C11 machines print theirs from: the table of the
//! instances of each link ([`crate::forge::link_dial::table_context`]), the
//! rows each send of the document hands a link
//! ([`crate::forge::link_send::rows_sent_over`]), the instances a close asks
//! closed ([`crate::forge::link_close`]), and the record each row's event
//! carries ([`crate::forge::link_rows::type_rows`]), made of what the link's
//! pump hands on as the Rust coupling makes it
//! ([`crate::forge::link_coupling::rust_coupling`]).
//!
//! The machine's table of each link is the C11 runtime's (`sce/link_table.h`,
//! which C++17 consumes, docs/adr/0233, D1), held in the machine's policy.
//! A row's event is made in the record the machine's typed channel holds it
//! in, beside its JSON, and is processed at once under the drive
//! (`receive<Link>`) or posted into the engine's inbox from another thread
//! (`post<Link>`, docs/adr/0084). A poster reads the listener its instance came
//! in on from the listening word the machine publishes where it opens the
//! instance, a word of the shape the C11 machine publishes
//! (`sce/link_latch.h`), held in a `std::atomic`.
//!
//! What the C++ lane does not print yet is refused by name (docs/adr/0233,
//! D7): a dial, a link's refusal event, its backpressure signal and the
//! backpressure policy `block`. A link pumped over its receive pool is
//! printed, and a row's byte string an argument lends on is held as the view
//! that holds the slot its frame lies in (`sce/lent_bytes.h`), made of the
//! index of the slot the pump hands on with the row; such a row of a link that
//! hands no frame's slot on is refused as the C11 coupling refuses it
//! (docs/adr/0233, D9 step 2).

use std::collections::BTreeMap;

use crate::forge::composed_lowering::{
    self as composed, ComposedSpelling, CppCarrier, CppComposed, CppTwins, MachineEnum, RecordEnv,
};
use crate::forge::error::GenerateError;
use crate::forge::link_dial::{LinkKindContext, LinkTableContext};
use crate::forge::link_rows::{row_alias, HEADER_FIELD, LINK_FIELD, LISTENER_FIELD};
use crate::forge::model::SceType;
use crate::forge::static_lowering::StaticEnumType;
use crate::forge::value_type::ValueType;
use crate::language::Language;
use crate::model::{LinkKind, SCXMLModel};

/// The name the machine gives a link it imports as `alias`: the suffix of
/// each member a host reaches the link's table by (`openLink<Name>`) and of
/// each member of the policy that holds it.
pub fn kind_name(alias: &str) -> String {
    crate::letter_case::to_pascal_case(alias.to_string())
}

/// The policy's member a send of the row `event` over the link imported as
/// `alias` calls (`<send type="sce:link">`, docs/adr/0111, D3): the one
/// spelling the template declares it by and the static lowering calls it by.
pub fn send_fn(alias: &str, event: &str) -> String {
    format!(
        "sceLinkSend{}{}",
        kind_name(alias),
        crate::letter_case::to_pascal_case(event.to_string())
    )
}

/// The policy's member a close of the link imported as `alias` calls
/// (`<sce:link-close>`, docs/adr/0111, D3, as amended 2026-12-14).
pub fn close_fn(alias: &str) -> String {
    format!("sceLinkClose{}", kind_name(alias))
}

/// What a C++ machine names the document `document` by, which a link it
/// imports names and it does not import itself: the sibling convention every
/// import uses (`#include "<document>.h"`, `::SCE::Generated::<Pascal>`).
fn sibling(document: &str) -> crate::forge::import_identity::ImportIdentity {
    crate::forge::import_identity::forge_import_identity(
        document,
        &Language::Cpp,
        false,
        &crate::compile_options::ForgeCompileOptions::default(),
    )
}

/// The C++ type of the value the codec whose document names itself `codec`
/// encodes, which a send makes one of.
pub fn value_type(codec: &str) -> String {
    sibling(codec).member_type
}

/// The sentence of the reason row `row` of the one table every lane's
/// sentences come from ([`crate::forge::c11_reasons`]), filled with `holes`.
/// The template writes it into a string literal, where the door every
/// template enters through escapes it (`crate::literal_text`).
fn sentence(row: &str, holes: &[&str]) -> Result<String, GenerateError> {
    crate::forge::c11_reasons::row(row)
        .and_then(|reason| reason.fill(holes))
        .map_err(|why| GenerateError::unsupported(why.to_string()))
}

/// The links a C++ machine imports, as its templates write their tables, the
/// sends and the closes of its statements, and the coupling of each row.
#[derive(Debug, Clone, serde::Serialize)]
pub struct CppLinks {
    /// Each link the document imports, in the order it imports them.
    pub kinds: Vec<CppLinkKind>,
    /// The host registers a dialer for each link, which the machine tells each
    /// instance it asks closed and each one no transition claimed.
    pub dialers: bool,
    /// The line that includes each link's header, by the sibling convention,
    /// each once.
    pub includes: Vec<String>,
}

/// One link a C++ machine imports.
#[derive(Debug, Clone, serde::Serialize)]
pub struct CppLinkKind {
    /// The table of its instances, as every lane's template writes it.
    #[serde(flatten)]
    pub table: LinkKindContext,
    /// The link's own namespace (`::SCE::Generated::<Pascal>`), whose
    /// `Received`, `Sent` and `SendResult` the machine names.
    pub link: String,
    /// The type of the framer's value its pump hands on beside each event.
    pub framer: String,
    /// The member a close of the link calls ([`close_fn`]).
    pub close: String,
    /// The sentence of a close no host serves a dialer for.
    pub close_unserved: String,
    /// The listener of each position the table keeps, counted from one: the
    /// machine's value of it, qualified by its type.
    pub listeners: Vec<String>,
    /// Each row the document sends over the link, in the order the link
    /// declares them; empty for a link it sends nothing over.
    pub sent: Vec<CppLinkSentRow>,
    /// Each row whose event the link raises, in the order the rows first name
    /// them; empty for a link that declares none.
    pub rows: Vec<CppLinkRow>,
    /// The receive pool the link is pumped over, where a row's byte string is
    /// lent on as the view of the slot its frame lies in; none for a link no
    /// row of which lends one.
    pub frames: Option<CppLinkFrames>,
}

/// The receive pool a link is pumped over, whose slots the records of its rows
/// hold where an argument lends a byte string of them on (docs/adr/0111, D7;
/// docs/adr/0233, D9 step 2).
#[derive(Debug, Clone, serde::Serialize)]
pub struct CppLinkFrames {
    /// The pool's C name, the prefix of its lending type and operations
    /// (`<pool>_over_t`, `<pool>_over_lender`).
    pub pool: String,
}

/// A byte string of a row's record lent on (docs/adr/0111, D7): held as the
/// view that holds the slot the row's frame lies in, made of the bytes the
/// row's value views there.
#[derive(Debug, Clone, serde::Serialize)]
pub struct CppLentField {
    /// The accessor of the row's value that views the bytes.
    pub accessor: String,
    /// The local the view of the slot is made into.
    pub view: String,
    /// The member of the record that holds it.
    pub member: String,
}

/// One row a C++ machine sends over a link.
#[derive(Debug, Clone, serde::Serialize)]
pub struct CppLinkSentRow {
    /// The event the row's `<sce:outbound>` declares.
    pub event: String,
    /// The member of the policy a send of the row calls ([`send_fn`]).
    pub send: String,
    /// The link's enumerator of the row (`Outbound::<Variant>`).
    pub outbound: String,
    /// The member of the link's `Sent` that points at the row's value.
    pub member: String,
    /// The type of the value the row's codec encodes.
    pub value: String,
    /// The sentence of each way the send can fail, in the order the machine
    /// asks them: the instance is not one the machine may use, no host serves
    /// a sender, the codec refused the value, the driver dropped the frame
    /// under its backpressure, and the driver did not send it.
    pub stale: String,
    pub unserved: String,
    pub encode: String,
    pub backpressure: String,
    pub failed: String,
}

/// One row whose event a link raises, as a C++ machine makes its record.
#[derive(Debug, Clone, serde::Serialize)]
pub struct CppLinkRow {
    /// The event.
    pub event: String,
    /// The link's enumerator of the event (`Inbound::<Variant>`).
    pub inbound: String,
    /// The member of the link's `Received` that points at the row's value.
    pub member: String,
    /// The machine's enumerator of the event.
    pub event_enum: String,
    /// The struct the machine's typed channel holds the event's record in.
    pub payload: String,
    /// The tag the typed channel names the event's record by.
    pub tag: String,
    /// The policy's member the typed channel binds the record into.
    pub pending: String,
    /// Each field of the record, made of the handle `instance`, the listener
    /// `cameInOn` where the link names its listeners, the framer's value
    /// `header` and the row's value `value`, in the record's order: written
    /// where the event's carrier holds the record.
    pub fields: Vec<CppLinkField>,
    /// The record's JSON, written from the record `scePayload`, as the
    /// machine's typed seam of the event writes it.
    pub data: String,
    /// The row's value is read, so the coupling binds it.
    pub reads_value: bool,
    /// Each byte string of the record lent on, in the record's order; empty
    /// for a record that holds none.
    pub lent: Vec<CppLentField>,
}

/// One field of the record a row's event carries.
#[derive(Debug, Clone, serde::Serialize)]
pub struct CppLinkField {
    /// The record's member.
    pub member: String,
    /// The value it holds.
    pub value: String,
}

/// The C++ machine's spelling of the links `model` imports, the machine
/// `machine`; none for a document that imports no link. `table` is the plan
/// every lane writes the tables from, spelled for C++, and `static_enums` the
/// enums the machine's static lowering declared. `data` is the JSON each
/// row's event's record is written as, by event, as the machine's typed
/// channel writes it (`forge::generator::build_cpp_event_payload`).
pub fn machine_links(
    model: &SCXMLModel,
    machine: &str,
    table: Option<LinkTableContext>,
    static_enums: &[StaticEnumType],
    data: &BTreeMap<String, String>,
) -> Result<Option<CppLinks>, GenerateError> {
    let Some(table) = table else {
        return Ok(None);
    };
    refuse_unprinted(model, &table)?;
    let sent = crate::forge::link_send::rows_sent_over(model);
    let records = composed::StatechartRecords::of(model);
    let enums: BTreeMap<String, MachineEnum> = static_enums
        .iter()
        .map(|e| (e.alias.clone(), e.machine_enum()))
        .collect();
    let twins = CppTwins::of(model, machine);
    let mut kinds = Vec::with_capacity(table.kinds.len());
    let mut includes: Vec<String> = Vec::new();
    for context in table.kinds {
        let kind = &model.link_kinds[context.index];
        let link = sibling(&kind.link);
        let unmade = |why: String| {
            GenerateError::unsupported(format!(
                "the C++ coupling of machine '{}' to the link it imports as '{}' cannot be \
                 written: {why} (docs/adr/0111, D2)",
                model.name, kind.alias
            ))
        };
        let sent_rows = match sent.get(&context.index) {
            Some(events) => rows_sent(kind, events)?,
            None => Vec::new(),
        };
        let mut rows = Vec::with_capacity(kind.rows.len());
        for event in &kind.rows {
            // docs/adr/0111, D7: a byte string an argument lends on is a view of
            // the frame's slot, which only an event that holds the slot holds.
            let lent_on = crate::forge::payload_fields::cpp_rows_lent_on(model, event);
            if !lent_on.is_empty()
                && crate::forge::link_coupling::c11_frame_held(model, event).is_none()
            {
                return Err(unmade(format!(
                    "an argument lends on a byte string of the record {}, which holds no \
                     view of its frame's slot: a row's byte string is lent on where its link is \
                     pumped over an rx-pool, it hands the row's value on as the value that \
                     borrows, and the machine's own readers read typed data (docs/adr/0111, D7)",
                    row_alias(event)
                )));
            }
            let record_data = data.get(event).ok_or_else(|| {
                unmade(format!(
                    "the event {event} rides no typed channel of the machine, which the \
                     record its row makes is held in"
                ))
            })?;
            // The record is made in the types the event's payload is held in.
            let spelling = CppComposed {
                machine,
                carrier: CppCarrier::Json,
                held: twins.place(model.grown.events.contains(event)),
            };
            rows.push(
                row(
                    model,
                    kind,
                    event,
                    &lent_on,
                    &records,
                    &enums,
                    &spelling,
                    record_data.clone(),
                )
                .map_err(unmade)?,
            );
        }
        // docs/adr/0233, D9 step 2: the pool whose slots the rows' records hold
        // where a byte string of them is lent on.
        let frames = kind
            .frames_pool
            .as_deref()
            .filter(|_| rows.iter().any(|row| !row.lent.is_empty()))
            .map(|pool| CppLinkFrames {
                pool: crate::letter_case::to_snake_case(pool.to_string()),
            });
        if let Some(frames) = &frames {
            let include = format!("#include \"{}_over.h\"", frames.pool);
            if !includes.contains(&include) {
                includes.push(include);
            }
        }
        let listeners = context
            .listener
            .as_ref()
            .map(|listener| {
                listener
                    .variants
                    .iter()
                    .map(|variant| format!("{}::{variant}", listener.ty))
                    .collect()
            })
            .unwrap_or_default();
        if (!sent_rows.is_empty() || !rows.is_empty()) && !includes.contains(&link.include_stmt) {
            includes.push(link.include_stmt.clone());
        }
        kinds.push(CppLinkKind {
            link: format!("::{}", link.namespace),
            framer: if kind.framer.is_empty() {
                String::new()
            } else {
                value_type(&kind.framer)
            },
            close: close_fn(&kind.alias),
            close_unserved: sentence("link_close_unserved", &["<sce:link-close>", &kind.alias])?,
            listeners,
            sent: sent_rows,
            rows,
            frames,
            table: context,
        });
    }
    Ok(Some(CppLinks {
        kinds,
        dialers: table.dialers,
        includes,
    }))
}

/// Refuse by name what of the links the C++ lane does not print yet
/// (docs/adr/0233, D7).
fn refuse_unprinted(model: &SCXMLModel, table: &LinkTableContext) -> Result<(), GenerateError> {
    // docs/adr/0233, D1: a C++ machine that imports a link is a `sce-static`
    // one, whose statements the static lowering writes, a send's and a
    // close's among them.
    if model.datamodel != crate::model::Datamodel::SceStatic {
        if let Some(kind) = model.link_kinds.first() {
            return Err(GenerateError::unsupported(format!(
                "<sce:import kind=\"link\" as=\"{}\"> in '{}': a C++ machine imports a link \
                 under datamodel=\"sce-static\" alone (docs/adr/0233, D1)",
                kind.alias, model.name
            )));
        }
    }
    let refused = |alias: &str, what: &str| {
        GenerateError::unsupported(format!(
            "<sce:import kind=\"link\" as=\"{alias}\"> in '{}': {what} is not printed by the \
             C++ machine yet (docs/adr/0233, D7); generate this machine with `--lang rust` or \
             `--lang c11`",
            model.name
        ))
    };
    if let Some(dial) = table.dials.first() {
        let alias = &model.link_kinds[dial.kind].alias;
        return Err(refused(
            alias,
            &format!("the dial <invoke id=\"{}\">", dial.id),
        ));
    }
    for kind in &model.link_kinds {
        if let Some(event) = &kind.refused {
            return Err(refused(
                &kind.alias,
                &format!("the event its refusals are posted as, {event}"),
            ));
        }
        if let Some(event) = &kind.backpressure_event {
            return Err(refused(
                &kind.alias,
                &format!("the event its backpressure is signalled by, {event}"),
            ));
        }
        if kind.blocks && !kind.rows.is_empty() {
            return Err(refused(&kind.alias, "the backpressure policy `block`"));
        }
    }
    Ok(())
}

/// The rows `events` the document sends over `kind`, in the order the link
/// declares them.
fn rows_sent(
    kind: &LinkKind,
    events: &std::collections::BTreeSet<String>,
) -> Result<Vec<CppLinkSentRow>, GenerateError> {
    let link = sibling(&kind.link);
    let mut rows = Vec::with_capacity(events.len());
    for row in kind
        .transmit
        .rows
        .iter()
        .filter(|row| events.contains(&row.event))
    {
        let statement = crate::forge::link_send::construct(&row.event);
        let value = row.value.as_ref().map_err(|why| {
            GenerateError::unsupported(format!(
                "{statement}: a statechart says no value of the row {} of the link {}: \
                 {why} (docs/adr/0111, D3)",
                row.event, kind.alias
            ))
        })?;
        let constant = crate::forge::payload_names::c11_event_constant(&row.event);
        rows.push(CppLinkSentRow {
            event: row.event.clone(),
            send: send_fn(&kind.alias, &row.event),
            outbound: format!(
                "::{}::Outbound::{}",
                link.namespace,
                crate::letter_case::to_pascal_case(row.event.clone())
            ),
            member: crate::forge::payload_names::c11_value_member(&constant),
            value: value_type(&value.codec),
            stale: sentence("link_send_stale", &[&statement])?,
            unserved: sentence("link_send_unserved", &[&statement, &kind.alias])?,
            encode: sentence("link_send_encode_refused", &[&statement])?,
            backpressure: sentence("link_send_backpressure", &[&statement])?,
            failed: sentence("link_send_failed", &[&statement])?,
        });
    }
    Ok(rows)
}

/// How a value is reached from the place that holds it: a member of a C
/// struct (the handle of an instance), or the accessor of a C++ codec's value
/// (docs/adr/0081, step 4).
#[derive(Debug, Clone, Copy)]
enum Access {
    Member,
    Accessor,
}

impl Access {
    fn of(self, place: &str, id: &str) -> String {
        match self {
            Self::Member => format!("{place}.{id}"),
            Self::Accessor => format!("{place}.{id}()"),
        }
    }
}

/// The coupling of the row `event` of `kind`: the record its event carries,
/// made of what the link's pump hands on.
#[allow(clippy::too_many_arguments)]
fn row(
    model: &SCXMLModel,
    kind: &LinkKind,
    event: &str,
    lent_on: &std::collections::BTreeSet<String>,
    records: &composed::StatechartRecords,
    enums: &BTreeMap<String, MachineEnum>,
    spelling: &CppComposed<'_>,
    data: String,
) -> Result<CppLinkRow, String> {
    let alias = row_alias(event);
    let held = records.record(None, &alias)?;
    let mut fields = Vec::with_capacity(held.schema.fields.len());
    let mut reads_value = false;
    let mut lent = Vec::new();
    for field in &held.schema.fields {
        let id = field.id.as_str();
        let member = crate::forge::local_spelling::event_schema_field_ident(id, Language::Cpp);
        // docs/adr/0111, D7; docs/adr/0233, D9 step 2: a byte string an
        // argument lends on is held as the view that holds the slot the frame
        // lies in, made of the bytes the row's value views there, and nothing
        // is copied.
        if lent_on.contains(id) {
            reads_value = true;
            let view = format!("sceView_{member}");
            fields.push(CppLinkField {
                member: member.clone(),
                value: format!("{}({view})", crate::forge::type_spelling::CPP_LENT_BYTES),
            });
            lent.push(CppLentField {
                accessor: Access::Accessor.of("value", id),
                view,
                member,
            });
            continue;
        }
        let value = match id {
            LINK_FIELD => made(
                &field.sce_type,
                Some(held.alias),
                "instance",
                Access::Member,
                0,
                records,
                enums,
                spelling,
            ),
            // docs/adr/0111, amendment of 2026-12-14: the listener the
            // instance came in on, by its position among those the link
            // names, which the policy reads back as its enum.
            LISTENER_FIELD => Ok(format!(
                "PolicyType::sceLinkListener{}(cameInOn)",
                kind_name(&kind.alias)
            )),
            HEADER_FIELD => made(
                &field.sce_type,
                Some(held.alias),
                "header",
                Access::Accessor,
                0,
                records,
                enums,
                spelling,
            ),
            _ => {
                reads_value = true;
                made(
                    &field.sce_type,
                    Some(held.alias),
                    &Access::Accessor.of("value", id),
                    Access::Accessor,
                    0,
                    records,
                    enums,
                    spelling,
                )
            }
        }
        .map_err(|why| format!("the field '{id}' of the record {alias}: {why}"))?;
        fields.push(CppLinkField { member, value });
    }
    let variant = crate::member_spelling::to_event_variant(event.to_string());
    let machine = crate::letter_case::to_pascal_case(model.name.clone());
    let constant = crate::forge::payload_names::c11_event_constant(event);
    Ok(CppLinkRow {
        event: event.to_string(),
        inbound: format!(
            "::{}::Inbound::{}",
            sibling(&kind.link).namespace,
            crate::letter_case::to_pascal_case(event.to_string())
        ),
        member: crate::forge::payload_names::c11_value_member(&constant),
        event_enum: crate::member_spelling::to_cpp_event_variant(std::borrow::Cow::Borrowed(event)),
        payload: format!("{machine}{variant}Payload"),
        tag: format!("{machine}PayloadTag::{variant}"),
        pending: format!("pending{variant}Payload_"),
        fields,
        data,
        reads_value,
        lent,
    })
}

/// The machine's value of `ty`, written in the scope `within` names, made of
/// the link's value at `place`, whose parts are reached by `access`: as
/// the Rust coupling makes it ([`crate::forge::link_coupling::rust_coupling`]),
/// a text and a byte string copied into the machine's own of the bound the
/// codec states, the record a post queues owning its data as every queued
/// event's does. `depth` names the bindings of each nested lambda, so none
/// hides its holder's.
#[allow(clippy::too_many_arguments)]
fn made(
    ty: &ValueType,
    within: Option<&str>,
    place: &str,
    access: Access,
    depth: usize,
    records: &composed::StatechartRecords,
    enums: &BTreeMap<String, MachineEnum>,
    spelling: &CppComposed<'_>,
) -> Result<String, String> {
    Ok(match ty {
        ValueType::Scalar(SceType::Enum(_)) => {
            return Err("it is of an enumeration, which a link's record view does not hold".into())
        }
        ValueType::Scalar(_) => place.to_string(),
        // The explicit copy of the runtime's bounded type, whose bounds are
        // the codec's: a view of a frame's bytes made into the record's own.
        ValueType::Text { max } | ValueType::Regexp { max } => {
            format!("{}({place})", spelling.text_type(max.max))
        }
        ValueType::Bytes { max } => format!("{}({place})", spelling.bytes_type(max.max)),
        ValueType::Record { alias } => {
            let held = records.record(within, alias)?;
            let mut fields = Vec::with_capacity(held.schema.fields.len());
            for field in &held.schema.fields {
                fields.push((
                    crate::forge::local_spelling::event_schema_field_ident(
                        &field.id,
                        Language::Cpp,
                    ),
                    made(
                        &field.sce_type,
                        Some(held.alias),
                        &access.of(place, &field.id),
                        access,
                        depth,
                        records,
                        enums,
                        spelling,
                    )?,
                ));
            }
            format!(
                "{}{{{}}}",
                spelling.record_type(held.alias),
                crate::forge::value_spelling::cpp_positional_init(&fields)
            )
        }
        // A codec presents a value a gate may leave out as an optional view.
        ValueType::Optional { elem } => {
            let present = format!("scePresent{depth}");
            let held = composed::machine_type(ty, within, records, enums, spelling)?;
            let inner = made(
                elem,
                within,
                &format!("(*{present})"),
                access,
                depth + 1,
                records,
                enums,
                spelling,
            )?;
            format!(
                "([&]() -> {held} {{ const auto {present} = {place}; if (!{present}) {{ return \
                 {held}(); }} return {held}({inner}); }})()"
            )
        }
        // A codec presents a list as a view of its entries, each a value of
        // the entry's codec, which the machine's own list holds a copy of.
        ValueType::List { elem, .. } => {
            let list = format!("sceList{depth}");
            let entry = format!("sceEntry{depth}");
            let held = composed::machine_type(ty, within, records, enums, spelling)?;
            let inner = made(
                elem,
                within,
                &entry,
                Access::Accessor,
                depth + 1,
                records,
                enums,
                spelling,
            )?;
            format!(
                "([&]() -> {held} {{ {held} {list}; for (const auto &{entry} : {place}) {{ \
                 (void){list}.push({inner}); }} return {list}; }})()"
            )
        }
        other => {
            return Err(format!(
                "it is of the type {other}, which a link's record view does not hold"
            ))
        }
    })
}
