// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! `<send type="sce:revocation">`: a person a keyed session says stands no more,
//! whose delegations end with the write that keeps the state that says so
//! (docs/adr/0238, step 8; docs/adr/0116, D6).
//!
//! ```xml
//! <send type="sce:revocation" event="person.revoked">
//!   <param name="issuer" expr="issuer"/>
//!   <param name="subject" expr="subject"/>
//! </send>
//! ```
//!
//! The event is that of a schema the document imports whose record is the one of the
//! library's `sce:std/auth/person_revoked.scxml`: an issuer and a subject, which
//! together are one person (docs/adr/0116, D1). The type is that of an Event I/O
//! Processor SCE serves, as it serves a dial of a link: a document that says one
//! needs no declaration, and a host can declare none of that name
//! ([`crate::host_processor_analyzer::is_reserved_type`]). The processor is the
//! keyed pool's. It keeps the person until the write of the checkpoint that holds
//! the run, and that write ends every incarnation that acts for them. A machine no
//! pool runs has no such processor, so the send is `error.execution` there, as a
//! send to any processor nobody registered is.
//!
//! The build does two things with it:
//!
//! - **It refuses what names no person** ([`resolve`]): the send under any data
//!   model but `sce-static`; one that names its event by an expression, or a target,
//!   a delay, an id, a type expression, a `namelist` or a `<content>`; an event of no
//!   schema the document imports, or of one whose record is not an issuer and a
//!   subject; and an issuer or a subject that no `<param>` gives, or that two give.
//!   Each is `scxml/static-datamodel-rule`, on the send.
//! - **It refuses what no write would carry out** ([`refuse_unserved`]): a lane whose
//!   host core keeps no members, by name, which is every backend but the Rust one, and
//!   the Interpreter; and on every lane a child session that says one, since a pool
//!   serves the processor to its sessions and a child is none. A machine a deployment
//!   runs as no pool is refused with the deployment
//!   ([`crate::mesh::topology::check_revocations`]).

use crate::forge::error::{ForgeError, GenerateError, Located};
use crate::forge::journal::{locate, Refused};
use crate::forge::model::EventSchemaModel;
use crate::forge::standard_host::HostLane;
use crate::forge::value_type::ValueType;
use crate::generator::Language;
use crate::model::{Action, Datamodel, LocalChild, SCXMLModel};

/// The `type` of a send that says a person stands no more.
pub const SEND_TYPE: &str = "sce:revocation";

/// The record of the library a revocation is.
pub const REVOKED_RECORD: &str = "sce:std/auth/person_revoked.scxml";

/// The lanes whose host core keeps the members of open machines and the persons they
/// act for (docs/adr/0116): the Rust one.
pub const REVOCATION_LANES: &[HostLane] = &[HostLane::Generated(Language::Rust)];

/// The fields that name a person.
const PERSON: [&str; 2] = ["issuer", "subject"];

/// Whether `action` is a send that says a person stands no more.
pub fn is_revocation(action: &Action) -> bool {
    action.action_type == "send" && action.send_type == SEND_TYPE
}

/// The first send of `model` that says a person stands no more, as
/// [`SCXMLModel::sends`] lists them; `None` for a document that says none.
pub fn first(model: &SCXMLModel) -> Option<&Action> {
    model
        .sends()
        .into_iter()
        .map(|(_, send)| send)
        .find(|send| is_revocation(send))
}

/// The first child `model` can start that says a person stands no more, at any depth.
fn first_child_revoking(model: &SCXMLModel) -> Option<LocalChild<()>> {
    model.first_local_child(
        |child| child.child_revokes.then_some(()),
        |candidate| candidate.child_revokes.then_some(()),
    )
}

/// Whether `model`, or a child it can start, at any depth, says that a person stands
/// no more: what the parse records of a child its parent starts.
pub fn said_in_tree(model: &SCXMLModel) -> bool {
    first(model).is_some() || first_child_revoking(model).is_some()
}

/// Judge every revocation of `model` against the schemas its imports resolved to.
/// Refused as `scxml/static-datamodel-rule` on the send, or on the attribute it
/// stands on.
pub fn resolve(model: &SCXMLModel, diag_label: &str) -> Result<(), Located<ForgeError>> {
    for (state, send) in model.sends() {
        if is_revocation(send) {
            judge(model, send)
                .map_err(|refused| locate(model, state, send, refused, diag_label))?;
        }
    }
    Ok(())
}

/// Whether `action` names a person, or why it names none.
fn judge(model: &SCXMLModel, action: &Action) -> Result<(), Refused> {
    if model.datamodel != Datamodel::SceStatic {
        return Err(Refused::whole(
            "a revocation is a record of a declared schema, typed where the document is read, \
             which only datamodel=\"sce-static\" types (docs/adr/0238, step 8)",
        ));
    }
    if !action.eventexpr.is_empty() || action.event.is_empty() {
        return Err(Refused::on(
            "eventexpr",
            &action.eventexpr,
            "the send names its event by `event`, the event of a schema the document imports, \
             so the record that names the person is known where the document is read",
        ));
    }
    let written: [(&'static str, &str); 8] = [
        ("target", action.target.as_str()),
        ("targetexpr", action.targetexpr.as_str()),
        ("typeexpr", action.typeexpr.as_str()),
        ("delay", action.delay.as_str()),
        ("delayexpr", action.delayexpr.as_str()),
        ("id", action.id.as_str()),
        ("idlocation", action.idlocation.as_str()),
        ("namelist", action.namelist.as_str()),
    ];
    if let Some((attr, value)) = written.into_iter().find(|(_, value)| !value.is_empty()) {
        return Err(Refused::on(
            attr,
            value,
            "a revocation is no message: the write that keeps the run that says it carries it \
             out, so it has no target, is not delayed and is never cancelled, and it names its \
             person by a <param> for the issuer and one for the subject",
        ));
    }
    if !action.content.is_empty() || !action.contentexpr.is_empty() {
        return Err(Refused::whole(
            "a revocation names its person by a <param> for the issuer and one for the subject, \
             and a <content> names none",
        ));
    }
    let event = action.event.as_str();
    let Some(schema) = model.imported_event_schemas.get(event) else {
        return Err(Refused::on(
            "event",
            event,
            format!(
                "`{event}` is the event of no event schema the document imports, and a \
                 revocation is a record of one: import `{REVOKED_RECORD}`"
            ),
        ));
    };
    if !names_a_person(schema) {
        return Err(Refused::on(
            "event",
            event,
            format!(
                "the record of `{event}` is not the one of `{REVOKED_RECORD}`: a person is an \
                 `issuer` and a `subject`, each a text, and a revocation says nothing else"
            ),
        ));
    }
    for field in PERSON {
        let given = action
            .params
            .iter()
            .filter(|param| param.name == field)
            .count();
        if given != 1 {
            return Err(Refused::whole(format!(
                "`{field}` is given by {given} <param>s, and a person is one issuer and one \
                 subject"
            )));
        }
    }
    Ok(())
}

/// Whether the record of `schema` is an issuer and a subject and nothing else, each a
/// text that is always there.
fn names_a_person(schema: &EventSchemaModel) -> bool {
    schema.fields.len() == PERSON.len()
        && PERSON.iter().all(|name| {
            schema
                .fields
                .iter()
                .any(|field| field.id == *name && is_text(&field.sce_type))
        })
}

/// Whether a value of `held` is a text.
fn is_text(held: &ValueType) -> bool {
    matches!(held, ValueType::Text { .. })
}

/// Refuse `model` on `lane` when it says a person stands no more and the lane's host
/// core keeps no members, so that no write of it could end what the send names, or
/// when the record that names the person was never read: a send of a document read
/// without its imports, which nothing judged ([`resolve`]). Refuse it too, on the
/// `<invoke>`, for a child it can start that says one, whose engine a pool serves no
/// processor for it.
pub fn refuse_unserved(model: &SCXMLModel, lane: HostLane) -> Result<(), GenerateError> {
    if let Some(LocalChild { child, at, .. }) = first_child_revoking(model) {
        return Err(GenerateError::unsupported_at(
            format!(
                "the child '{child}' says that a person stands no more (<send \
                 type=\"{SEND_TYPE}\">): the write of a pool's session carries it out, and a \
                 child is no session of a pool. Let the child tell its parent, and the parent \
                 say it (docs/adr/0238, step 8)"
            ),
            at,
        ));
    }
    let refused = model.sends().into_iter().find_map(|(_, send)| {
        if !is_revocation(send) {
            return None;
        }
        if !REVOCATION_LANES.contains(&lane) {
            let why = format!(
                "the {} lane keeps no members of an open machine and none of the persons they \
                 act for; the Rust host core keeps them",
                lane.wire_name()
            );
            return Some((send, why));
        }
        (!model.imported_event_schemas.contains_key(&send.event)).then(|| {
            let why = "the event's schema was not resolved, so nothing says that its record \
                       names a person: read the document with its imports"
                .to_string();
            (send, why)
        })
    });
    match refused {
        None => Ok(()),
        Some((send, why)) => Err(GenerateError::unsupported_at(
            format!(
                "<send type=\"{SEND_TYPE}\" event=\"{}\">: {why} (docs/adr/0238, step 8)",
                send.event
            ),
            send.source_location.clone(),
        )),
    }
}
