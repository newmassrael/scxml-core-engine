// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! The receive coupling of a machine to the links it imports
//! (docs/adr/0111, D2, as amended 2026-12-07): what a host hands the machine of
//! each event the pump of an instance of a link raises, processed at once under
//! the drive or posted from another thread.
//!
//! The machine names the link's module and its framer's by the sibling
//! convention every import uses (`super::<document>`). Each row's event is made
//! of what the pump hands on, the value the row carries and the framer's value,
//! with the handle of the instance it came in on, into the record the event
//! carries ([`crate::forge::link_rows::type_rows`]). Under the drive the record
//! is lent to the one call that processes the event, by reference
//! (docs/adr/0124, as amended 2026-12-07); off it, the record is posted into
//! the engine's inbox (docs/adr/0084). The engine holds the handle to the
//! link's table where it takes the event, through the policy's `link_row`.
//!
//! A link that names the event its refusals are posted as (`<sce:refused
//! event>`) hands the machine each frame, or value of one, its pump refused
//! the same two ways: the coupling makes the event's record of the link's own
//! refusal, its path and its reason each a value of the machine's enum for it
//! and its header the framer's value where the framer read it.
//!
//! A C11 machine is coupled under the drive and off it ([`c11_coupling`], as
//! amended 2026-12-08): `<machine>_receive_<link>` makes the record in the
//! machine's own storage and lends it to the call that processes the event
//! (docs/adr/0124, D2), and `<machine>_post_<link>` makes it in the slot of
//! the machine's inbox that holds the event until the machine takes it
//! (docs/adr/0084). Both copy a text into the record's buffer, since a C
//! machine reads a text as a buffer that ends in a NUL. A byte string the
//! row's record holds as a field of its own is lent and never copied
//! ([`c11_lent_bytes`]): the record holds it as a view, under the drive of the
//! bytes the pump decoded in its slot. A post, whose event the machine takes
//! after the pump's call returned, keeps the bytes themselves in the slot of
//! the entry that holds the record, and the machine aims the view at them
//! where it takes the event (docs/adr/0086, section 8, item 8); in a machine
//! whose own readers read the text of every event the post hands the event on
//! as its JSON instead, which the machine lifts where it takes it. The machine
//! holds the handle to the link's table where it takes the event. A
//! refusal reaches it the same two ways, through `<machine>_refused_<link>`
//! and `<machine>_post_refused_<link>`, its record made of the refusal the
//! link's header declares: the path and the reason each matched to the
//! machine's own enumerator for it, a codec's refusal by its status.
//!
//! A refusal is never lost (docs/adr/0111, D2, as amended 2026-12-08). The
//! inbox a C11 machine is posted into is bounded, so a refusal it has no room
//! for is made in the latch of its instance instead (`sce/link_latch.h`), one
//! beside each entry of the link's table, and the machine posts it into its
//! own inbox once a drain made room, before any later event of the instance;
//! the refusals that come meanwhile are counted into it, and the record's
//! `untold` tells the count. The inbox a Rust coupling posts into takes every
//! refusal, so its record's `untold` is always zero.
//!
//! A link whose backpressure is `signal-event` names the event a machine is
//! told by of the events of its rows the inbox had no room for (docs/adr/0111,
//! D2, as amended 2026-12-08). A C11 machine counts each in the tally of its
//! instance (`sce/link_latch.h`), and posts the event into its own inbox once
//! a drain made room, its record made of the handle of the instance and the
//! count ([`C11CouplingSignal`]). The inbox a Rust coupling posts into takes
//! every event, so a Rust machine holds the event's type and is never told it.

use std::collections::BTreeMap;

use crate::forge::codec_failure::CodecFailure;
use crate::forge::composed_lowering::{ComposedSpelling, RustCarrier, RustComposed};
use crate::forge::error::GenerateError;
use crate::forge::link_rows::{
    listener_alias, row_alias, CLOSES_FIELD, HEADER_FIELD, LINK_FIELD, LISTENER_FIELD, LOST_FIELD,
    NO_ROW_PATH, NO_ROW_VARIANT, OFFSET_FIELD, PATH_FIELD, REASON_FIELD, REASON_OTHER,
    REASON_OVERSIZE, REASON_UNMATCHED, UNTOLD_FIELD,
};
use crate::forge::model::SceType;
use crate::forge::static_lowering::StaticEnumType;
use crate::forge::value_type::ValueType;
use crate::language::Language;
use crate::model::{LinkKind, SCXMLModel};

/// The sentence the door of a machine refuses a delivery with that is named
/// as an event the coupling of a link raises and carries no record of it
/// (docs/adr/0086, section 8, item 8): text a host or a peer handed the
/// machine under the event's name, an entry of a save an earlier build wrote,
/// an event whose lend ended before the machine's turn reached it. The lanes
/// that couple a link say it behind the event's name, as they say the sentence
/// a payload's reader refuses with, so a document's handler reads one text
/// from either.
pub const NO_RECORD_OF_ITS_LINK: &str =
    "the event is its link's to raise, and this delivery carries no record of its link";

/// Whether the door of a machine reads the record of `event` out of the text
/// a delivery carries when no record rode with it (docs/adr/0086, section
/// 4.2). It reads none of an event the coupling of a link raises, for a row,
/// for a refusal or for its backpressure (section 8, item 8): the coupling is
/// the one producer whose delivery is read, and it hands the machine the
/// record, so a delivery under the name that carries none is refused with
/// [`NO_RECORD_OF_ITS_LINK`]. `reads_text` says the machine's own readers
/// read the text of every event (a script engine, an autoforwarded child): the
/// C11 coupling of such a machine posts a row whose record lends a byte string
/// as that text alone, so text under the name is read there, in both lanes.
pub fn door_lifts(model: &SCXMLModel, event: &str, reads_text: bool) -> bool {
    reads_text || model.link_raised_by(event).is_none()
}

/// One field of the record a row's event carries, with the expression that
/// makes it of what the pump handed on.
#[derive(Debug, Clone, serde::Serialize)]
pub struct RustCouplingField {
    pub id: String,
    pub made: String,
}

/// One event of a link's rows, as the coupling makes it.
#[derive(Debug, Clone, serde::Serialize)]
pub struct RustCouplingRow {
    /// The variant of the link's `Received` the pump hands the row's value in.
    pub received: String,
    /// The variant of the machine's event, payload and event data.
    pub variant: String,
    /// The struct the machine holds the event's data in.
    pub payload: String,
    /// The name the value is bound by, `_` where no field of the record is
    /// made of it.
    pub value: &'static str,
    /// The owned record, as a post makes it.
    pub fields: Vec<RustCouplingField>,
    /// The borrowed form of the record ([`lent_row`]) the drive lends, empty
    /// for a row whose record holds no text or byte string, which the drive
    /// lends as the owned record it makes.
    pub lent: String,
    /// The borrowed form's members, made of what the pump handed on.
    pub lent_fields: Vec<RustCouplingField>,
    /// The record as a post makes it where the event holds its frame's slot
    /// ([`rust_frame_held`]): each text and byte string a view of the frame
    /// that holds the slot, and every other member as the borrowed form makes
    /// it. Empty for a row whose post holds nothing, which is posted as the
    /// owned record.
    pub framed_fields: Vec<RustCouplingField>,
    /// The byte strings of the record an argument lends on (docs/adr/0111,
    /// D7), each a view the drive makes of the hold of the frame's slot it
    /// takes, which the borrowed form reads as `sce_lent_<id>`. Empty for a
    /// row none of whose byte strings is lent on.
    pub lent_on: Vec<RustCouplingField>,
}

/// The pool the events a link's post makes hold their frame's slot in
/// (docs/adr/0111, amendment of 2026-12-09): the link's rx-pool, which the
/// post is handed in its lending type with the index of the slot.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct RustCouplingFrames {
    /// The pool's type, by the sibling path, whatever storage it is over.
    pub pool: String,
    /// The bound of that storage, by the sibling path: the pool's own
    /// `SlotStore`.
    pub store: String,
}

/// One value of a link's enum with the machine's value for it: an arm of a
/// match a coupling writes.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct CouplingArm {
    /// The link's value, as a pattern.
    pub from: String,
    /// The machine's value.
    pub to: String,
}

/// The refusals of a link, as the coupling makes the event they are posted as
/// (docs/adr/0111, D2).
#[derive(Debug, Clone, serde::Serialize)]
pub struct RustCouplingRefusal {
    /// The type the link's pump hands a refusal in, by the sibling path.
    pub refusal: String,
    /// The variant of the machine's event, payload and event data.
    pub variant: String,
    /// The struct the machine holds the event's data in.
    pub payload: String,
    /// The record's `link`, made of the handle of the instance.
    pub link: String,
    /// Each path of the link with the machine's value for it, a frame no row
    /// holds for last.
    pub paths: Vec<CouplingArm>,
    /// Each reason of the link's own with the machine's value for it.
    pub reasons: Vec<CouplingArm>,
    /// The link's reason that holds a codec's refusal, as the pattern that
    /// binds it is opened.
    pub codec: String,
    /// Each failure a codec's decode answers with the machine's value for it.
    pub failures: Vec<CouplingArm>,
    /// The machine's value for a codec's refusal outside that vocabulary.
    pub other: String,
    /// The record's `header`, made of the refusal's; empty for a record that
    /// holds none, its framer saying no field.
    pub header: String,
    /// Whether a text or a byte string of the framer's value can fail to fit
    /// the record's.
    pub fallible: bool,
    /// The link's refusal says whether the instance closes for it
    /// (`crate::model::LinkKind::refusal_closes`), which the record's
    /// `closes` is then; the refusal of any other link has no such member,
    /// and the record says the instance stays open.
    pub closes: bool,
}

/// The names a function of the coupling binds what a pump hands on by: the
/// handle of the instance and the framer's value. Each is its field's name
/// where a row the function makes holds that field or the function hands it
/// on, and the name with `_` before it where neither: a pump hands both on
/// whatever the link's records hold.
#[derive(Debug, Clone, Copy, serde::Serialize)]
pub struct CouplingNames {
    /// The name the handle of the instance is bound by.
    pub link: &'static str,
    /// The name the framer's value is bound by.
    pub header: &'static str,
}

impl CouplingNames {
    /// The names of a function that reads a field where `reads` says so. A
    /// function of a link that names its listeners reads the handle too
    /// (`listened`): it asks the book of the machine's link tables which
    /// listener the instance came in on.
    fn reading(listened: bool, reads: impl Fn(&str) -> bool) -> Self {
        Self {
            link: if listened || reads(LINK_FIELD) {
                LINK_FIELD
            } else {
                "_link"
            },
            header: if reads(HEADER_FIELD) {
                HEADER_FIELD
            } else {
                "_header"
            },
        }
    }
}

/// Whether `fields` holds the field `id`.
fn holds_field(fields: &[RustCouplingField], id: &str) -> bool {
    fields.iter().any(|field| field.id == id)
}

/// One link the machine imports whose rows raise events, as the coupling
/// receives them.
#[derive(Debug, Clone, serde::Serialize)]
pub struct RustCouplingKind {
    /// Its position among the links the document imports.
    pub index: usize,
    /// The alias the document imports it under.
    pub alias: String,
    /// The suffix of the methods a host receives and posts its events by:
    /// the alias in snake case.
    pub method: String,
    /// The type its pump hands each event's value in, by the sibling path.
    pub received: String,
    /// The type of its framer's value, by the sibling path.
    pub framer: String,
    /// The names `received_<method>`, the maker of the owned record, binds
    /// the handle and the framer's value by.
    pub received_names: CouplingNames,
    /// The names `sce_framed_<method>`, the maker of a record that holds its
    /// frame's slot, binds them by.
    pub framed_names: CouplingNames,
    /// The names `receive_<method>`, the call a pump hands an event to under
    /// the drive, binds them by.
    pub receive_names: CouplingNames,
    /// Whether the maker of the owned record answers none for some value: a
    /// text, a byte string or a list that does not fit the record its event
    /// carries, held to the bound the codec's decode holds it to, which the
    /// decode therefore refuses first; and, of a link whose posted events hold
    /// their frame's slot (`frames`), a row that holds, whose record the owned
    /// maker does not make.
    pub fallible: bool,
    /// Whether a row of it is lent in its borrowed form under the drive.
    pub lends: bool,
    /// Whether a row of it is lent as the owned record the coupling makes.
    pub owns: bool,
    /// Whether an argument lends a byte string of a row of it on
    /// (docs/adr/0111, D7): the call under the drive is then handed the pool
    /// and the index of the frame's slot, as the post is, and answers whether
    /// it processed the event.
    pub lends_on: bool,
    pub rows: Vec<RustCouplingRow>,
    /// Its refusals, where the link names the event they are posted as.
    pub refusal: Option<RustCouplingRefusal>,
    /// The listener each of its records holds, where the link names its
    /// listeners.
    pub listener: Option<RustCouplingListener>,
    /// The pool its posted events hold their frame's slot in, where a row of
    /// it holds ([`rust_frame_held`]): the post is then handed the pool and
    /// the index, for every row.
    pub frames: Option<RustCouplingFrames>,
}

/// The listener the records of a link that names its listeners hold after the
/// handle (docs/adr/0111, amendment of 2026-12-14), as the Rust coupling makes
/// it of what the book of the machine's link tables says of an instance
/// (`listening`, the engine's and the inbox's `link_listening`): none where
/// the book names another instance of the entry, `Some(None)` for an instance
/// the machine dialed, and the name of the listener the host accepted it on.
#[derive(Debug, Clone, serde::Serialize)]
pub struct RustCouplingListener {
    /// The type of the record's `listener`: the machine's enum of the link's
    /// listeners, or an `Option` of it where the machine dials the link too.
    pub ty: String,
    /// The body of `listener_of_<method>`, the value of [`Self::ty`] made of
    /// `listening`; none where the book names another instance, whose events
    /// the engine discards when it takes them.
    pub of: String,
}

/// The name the coupling of a Rust machine binds the listener an instance came
/// in on by, and the field of a record that holds it is made of.
const CAME_IN_ON: &str = "came_in_on";

/// The listener of `kind` as the Rust coupling makes it, where the records of
/// the link hold one ([`crate::forge::link_rows`]), read off the record
/// `record` of one of its events: the machine's enum of it is one of
/// `static_enums`.
fn rust_listener(
    kind: &LinkKind,
    record: &crate::forge::value_type::ScopedRecord,
    static_enums: &[StaticEnumType],
) -> Result<Option<RustCouplingListener>, String> {
    let Some((_, ty)) = record.fields.iter().find(|(id, _)| id == LISTENER_FIELD) else {
        return Ok(None);
    };
    let held_as = listener_alias(&kind.alias);
    let held = static_enums
        .iter()
        .find(|held| held.alias == held_as)
        .ok_or_else(|| {
            format!(
                "its records hold the listener an instance came in on, and the machine declares \
                 no type for {held_as}"
            )
        })?;
    let named = &held.ty;
    Ok(Some(match ty {
        ValueType::Optional { .. } => RustCouplingListener {
            ty: format!("::core::option::Option<{named}>"),
            of: format!(
                "match listening? {{ ::core::option::Option::Some(name) => \
                 {named}::from_sce_name(name).map(::core::option::Option::Some), \
                 ::core::option::Option::None => \
                 ::core::option::Option::Some(::core::option::Option::None) }}"
            ),
        },
        _ => RustCouplingListener {
            ty: named.clone(),
            of: format!("listening?.and_then({named}::from_sce_name)"),
        },
    }))
}

/// The coupling of a Rust machine to the links it imports, as its template
/// writes it.
#[derive(Debug, Clone, serde::Serialize)]
pub struct RustCoupling {
    pub kinds: Vec<RustCouplingKind>,
    /// The machine's own readers read the `_event.data` wire too (a script
    /// engine, an autoforwarded child), so the data is written there as well,
    /// by the payload's `row_wire`.
    pub wire: bool,
}

/// The type a Rust machine names a document it does not import itself by,
/// which a link it imports does: the sibling convention every import uses, the
/// document's module beside the machine's with the type of its name
/// (`super::<document>::<Document>`). The prefix, too, of each type the
/// module of a link names after it.
pub fn rust_sibling(document: &str) -> String {
    format!(
        "super::{}::{}",
        crate::letter_case::to_snake_case(document.to_string()),
        crate::letter_case::to_pascal_case(document.to_string())
    )
}

/// An expression of the machine's value made of the link's, and whether it
/// fails by `?` where a text, a byte string or a list does not fit the bound of
/// the machine's type.
struct Made {
    text: String,
    fallible: bool,
}

/// The Rust coupling of `model`, the machine `machine`, to the links it
/// imports; none for a machine that imports no link whose rows raise events.
/// `wire` says the machine's own readers read the `_event.data` wire too, and
/// `static_enums` are the enums its static lowering declared, which a
/// refusal's path and reason are values of.
///
/// Every row's event rides the typed channel
/// ([`crate::forge::static_lowering`]), so its payload struct and its variant
/// of the machine's event data exist; a record the coupling cannot make is a
/// routing defect, refused by name.
pub fn rust_coupling(
    model: &SCXMLModel,
    machine: &str,
    wire: bool,
    static_enums: &[StaticEnumType],
) -> Result<Option<RustCoupling>, GenerateError> {
    let spelling = RustComposed {
        machine,
        carrier: RustCarrier::Json,
    };
    let mut kinds = Vec::new();
    // docs/adr/0111, D7: the byte strings of each row an argument lends on.
    let rows_lent_on = crate::forge::lent::rows_lent_on(model);
    for (index, kind) in model.link_kinds.iter().enumerate() {
        if kind.rows.is_empty() {
            continue;
        }
        let unmade = |why: String| {
            GenerateError::unsupported(format!(
                "the coupling of machine '{}' to the link it imports as '{}' cannot be \
                 written: {why} (docs/adr/0111, D2)",
                model.name, kind.alias
            ))
        };
        let mut rows = Vec::with_capacity(kind.rows.len());
        let mut fallible = false;
        for event in &kind.rows {
            let alias = row_alias(event);
            let record = model
                .imported_type_scope
                .records
                .get(&alias)
                .ok_or_else(|| unmade(format!("the event {event} carries no record {alias}")))?;
            let mut value_read = false;
            let mut fields = Vec::with_capacity(record.fields.len());
            for (id, ty) in &record.fields {
                if id == LISTENER_FIELD {
                    fields.push(RustCouplingField {
                        id: id.clone(),
                        made: CAME_IN_ON.to_string(),
                    });
                    continue;
                }
                let place = match id.as_str() {
                    LINK_FIELD => LINK_FIELD.to_string(),
                    HEADER_FIELD => HEADER_FIELD.to_string(),
                    _ => {
                        value_read = true;
                        format!("value.{id}")
                    }
                };
                let made = made(ty, &place, false, 0, model, &spelling).map_err(|why| {
                    unmade(format!("the field '{id}' of the record {alias}: {why}"))
                })?;
                fallible |= made.fallible;
                fields.push(RustCouplingField {
                    id: id.clone(),
                    made: made.text,
                });
            }
            // docs/adr/0111, D7: a byte string an argument lends on is a view of
            // the frame's slot, which only an event that holds the slot holds.
            let lent_on = rows_lent_on.get(event);
            if lent_on.is_some_and(|fields| !fields.is_empty())
                && rust_frame_held(model, machine, event).is_none()
            {
                return Err(unmade(format!(
                    "an argument lends on a byte string of the record {alias}, which holds no \
                     view of its frame's slot: a row's byte string is lent on where its link is \
                     pumped over an rx-pool whose sharing is shared and the machine's own readers \
                     read typed data (docs/adr/0111, D7)"
                )));
            }
            let lends_field = |id: &str| lent_on.is_some_and(|fields| fields.contains(id));
            let mut lent_on_fields = Vec::new();
            // A record that holds a text or a byte string is lent in its
            // borrowed form, each member made of what the pump handed on in
            // place.
            let (lent, lent_fields) = match lent_row(model, machine, event) {
                None => (String::new(), Vec::new()),
                Some(members) => {
                    if let Err(why) = members {
                        return Err(unmade(format!("the record {alias}: {why}")));
                    }
                    let mut lent_fields = Vec::with_capacity(record.fields.len());
                    for (id, ty) in &record.fields {
                        if id == LISTENER_FIELD {
                            lent_fields.push(RustCouplingField {
                                id: id.clone(),
                                made: CAME_IN_ON.to_string(),
                            });
                            continue;
                        }
                        let place = match id.as_str() {
                            LINK_FIELD | HEADER_FIELD => id.clone(),
                            _ => format!("value.{id}"),
                        };
                        // The view the drive makes of the hold it takes, which
                        // the form borrows for the call.
                        if lends_field(id) {
                            lent_on_fields.push(RustCouplingField {
                                id: id.clone(),
                                made: format!("frame.bytes_of(&{place}[..])"),
                            });
                            lent_fields.push(RustCouplingField {
                                id: id.clone(),
                                made: format!("&sce_lent_{id}"),
                            });
                            continue;
                        }
                        let made = lent_made(ty, &place, model, &spelling).map_err(|why| {
                            unmade(format!("the field '{id}' of the record {alias}: {why}"))
                        })?;
                        lent_fields.push(RustCouplingField {
                            id: id.clone(),
                            made,
                        });
                    }
                    (
                        crate::forge::payload_names::rust_data_struct(machine, event),
                        lent_fields,
                    )
                }
            };
            // docs/adr/0111, amendment of 2026-12-09: a post of a row that
            // holds its frame's slot makes each text and byte string a view
            // of the frame, and copies none.
            let mut framed_fields = Vec::new();
            if rust_frame_held(model, machine, event).is_some() {
                for (id, ty) in &record.fields {
                    if id == LISTENER_FIELD {
                        framed_fields.push(RustCouplingField {
                            id: id.clone(),
                            made: CAME_IN_ON.to_string(),
                        });
                        continue;
                    }
                    let place = match id.as_str() {
                        LINK_FIELD | HEADER_FIELD => id.clone(),
                        _ => format!("value.{id}"),
                    };
                    let made = framed_made(ty, &place, model, &spelling).map_err(|why| {
                        unmade(format!("the field '{id}' of the record {alias}: {why}"))
                    })?;
                    framed_fields.push(RustCouplingField {
                        id: id.clone(),
                        made,
                    });
                }
            }
            rows.push(RustCouplingRow {
                received: crate::letter_case::to_pascal_case(event.clone()),
                variant: crate::member_spelling::to_event_variant(event.clone()),
                payload: crate::forge::payload_names::rust_payload_struct(machine, event),
                value: if value_read { "value" } else { "_" },
                fields,
                lent,
                lent_fields,
                framed_fields,
                lent_on: lent_on_fields,
            });
        }
        let lends = rows.iter().any(|row| !row.lent.is_empty());
        let lends_on = rows.iter().any(|row| !row.lent_on.is_empty());
        let owns = rows.iter().any(|row| row.lent.is_empty());
        // Every record of a link that names its listeners holds the listener,
        // so the first row's says whether the link's do.
        let first = kind
            .rows
            .first()
            .and_then(|event| model.imported_type_scope.records.get(&row_alias(event)));
        let listener = match first {
            Some(record) => rust_listener(kind, record, static_enums).map_err(unmade)?,
            None => None,
        };
        let listened = listener.is_some();
        // The owned maker makes every row whose record holds no frame; the
        // framed maker each that does, and hands the rest to the owned maker;
        // the call under the drive lends each lent row and hands the rest, or
        // every row where none is lent, to the owned maker.
        let received_names = CouplingNames::reading(listened, |id| {
            rows.iter()
                .any(|row| row.framed_fields.is_empty() && holds_field(&row.fields, id))
        });
        let framed_names = CouplingNames::reading(listened, |id| {
            owns || rows.iter().any(|row| holds_field(&row.framed_fields, id))
        });
        let receive_names = CouplingNames::reading(listened, |id| {
            !lends
                || owns
                || rows
                    .iter()
                    .any(|row| !row.lent.is_empty() && holds_field(&row.lent_fields, id))
        });
        let frames = kind
            .frames_pool
            .as_deref()
            .filter(|_| rows.iter().any(|row| !row.framed_fields.is_empty()))
            .map(|pool| RustCouplingFrames {
                pool: rust_sibling(pool),
                store: format!(
                    "super::{}::SlotStore",
                    crate::letter_case::to_snake_case(pool.to_string())
                ),
            });
        let refusal = match &kind.refused {
            Some(event) => Some(
                rust_refusal(
                    model,
                    machine,
                    kind,
                    event,
                    &rust_sibling(&kind.link),
                    static_enums,
                )
                .map_err(unmade)?,
            ),
            None => None,
        };
        kinds.push(RustCouplingKind {
            index,
            alias: kind.alias.clone(),
            method: crate::letter_case::to_snake_case(kind.alias.clone()),
            received: format!("{}Received", rust_sibling(&kind.link)),
            framer: rust_sibling(&kind.framer),
            received_names,
            framed_names,
            receive_names,
            fallible: fallible || frames.is_some(),
            lends,
            owns,
            lends_on,
            rows,
            refusal,
            listener,
            frames,
        });
    }
    Ok((!kinds.is_empty()).then_some(RustCoupling { kinds, wire }))
}

/// The enums a refusal's `path` and `reason` are values of, as a machine's
/// static lowering declared them.
struct RefusalEnums<'e> {
    path: &'e StaticEnumType,
    reason: &'e StaticEnumType,
}

/// The enums of the refusal record the statechart holds as `record`, among
/// `static_enums`: read from the walk over the record that declared its
/// members' types, so a coupling names the very types its typed channel
/// holds.
fn refusal_enums<'e>(
    model: &SCXMLModel,
    record: &str,
    static_enums: &'e [StaticEnumType],
    spelling: &dyn ComposedSpelling,
) -> Result<RefusalEnums<'e>, String> {
    use crate::forge::composed_lowering as composed;
    let records = composed::StatechartRecords::of(model);
    let enums: BTreeMap<String, composed::MachineEnum> = static_enums
        .iter()
        .map(|held| (held.alias.clone(), held.machine_enum()))
        .collect();
    let members: BTreeMap<String, String> =
        composed::record_members(record, &records, &enums, spelling)?
            .into_iter()
            .collect();
    let held = |field: &str| {
        let ty = members
            .get(field)
            .ok_or_else(|| format!("the record {record} holds no `{field}`"))?;
        static_enums
            .iter()
            .find(|held| held.ty == *ty)
            .ok_or_else(|| format!("the machine declares no enum {ty} for its `{field}`"))
    };
    Ok(RefusalEnums {
        path: held(PATH_FIELD)?,
        reason: held(REASON_FIELD)?,
    })
}

/// The identifier the machine's enum `held` gives the variant its document
/// declares as `declared`.
fn variant_of<'e>(held: &'e StaticEnumType, declared: &str) -> Result<&'e str, String> {
    held.variants
        .iter()
        .find(|variant| variant.declared == declared)
        .map(|variant| variant.ident.as_str())
        .ok_or_else(|| format!("the enum {} has no `{declared}`", held.ty))
}

/// Hold the fields of the refusal record `record`, the statechart's `alias`,
/// that a coupling writes of the link's refusal as they stand to the types
/// it writes them in: how many bytes were read and how many refusals the
/// latch counted into it are each a `uint32` and whether the instance closes
/// a `bool`, the record holds the count, and it holds no field a coupling
/// does not make.
fn refusal_fields_are_made(
    alias: &str,
    record: &crate::forge::value_type::ScopedRecord,
) -> Result<(), String> {
    for (id, ty) in &record.fields {
        let held = match id.as_str() {
            LINK_FIELD | LISTENER_FIELD | PATH_FIELD | REASON_FIELD | HEADER_FIELD => continue,
            OFFSET_FIELD | UNTOLD_FIELD => matches!(ty, ValueType::Scalar(SceType::Uint32)),
            CLOSES_FIELD => matches!(ty, ValueType::Scalar(SceType::Bool)),
            _ => {
                return Err(format!(
                    "the field '{id}' of the record {alias} is none a coupling makes of a refusal"
                ))
            }
        };
        if !held {
            return Err(format!(
                "the field '{id}' of the record {alias} is of the type {ty}, which a coupling \
                 does not make of a refusal"
            ));
        }
    }
    // Every coupling writes how many refusals the latch counted into the one
    // it tells, a lane whose inbox takes every refusal as zero.
    if !record.fields.iter().any(|(id, _)| id == UNTOLD_FIELD) {
        return Err(format!(
            "the record {alias} holds no `{UNTOLD_FIELD}`, which a coupling writes of a refusal"
        ));
    }
    Ok(())
}

/// Hold the fields of `record`, the statechart's `alias`, the record of the
/// event a link signals its backpressure by, to what a machine writes of it:
/// the handle of the instance, the listener it came in on where the link names
/// its listeners, and how many events were lost, a `uint32`, and no field a
/// machine does not make.
fn signal_fields_are_made(
    alias: &str,
    record: &crate::forge::value_type::ScopedRecord,
) -> Result<(), String> {
    for (id, ty) in &record.fields {
        match id.as_str() {
            LINK_FIELD | LISTENER_FIELD => {}
            LOST_FIELD if matches!(ty, ValueType::Scalar(SceType::Uint32)) => {}
            LOST_FIELD => {
                return Err(format!(
                    "the field '{id}' of the record {alias} is of the type {ty}, which a machine \
                     does not write a count of lost events in"
                ))
            }
            _ => {
                return Err(format!(
                    "the field '{id}' of the record {alias} is none a machine makes of the \
                     events its inbox lost"
                ))
            }
        }
    }
    if !record.fields.iter().any(|(id, _)| id == LOST_FIELD) {
        return Err(format!(
            "the record {alias} holds no `{LOST_FIELD}`, which a machine writes of the events \
             its inbox lost"
        ));
    }
    Ok(())
}

/// The refusals of `kind`, posted as `event`, as the Rust coupling of
/// `machine` makes them; `sibling` names the link's module and its types'
/// prefix.
fn rust_refusal(
    model: &SCXMLModel,
    machine: &str,
    kind: &LinkKind,
    event: &str,
    sibling: &str,
    static_enums: &[StaticEnumType],
) -> Result<RustCouplingRefusal, String> {
    let spelling = RustComposed {
        machine,
        carrier: RustCarrier::Json,
    };
    // A refusal is posted through `post_refused_<link>`, which the rows of a
    // link imported under that very name would be posted through too.
    let method = crate::letter_case::to_snake_case(kind.alias.clone());
    if let Some(other) = model.link_kinds.iter().find(|other| {
        crate::letter_case::to_snake_case(other.alias.clone()) == format!("refused_{method}")
    }) {
        return Err(format!(
            "its refusals are posted through `post_refused_{method}`, the name the rows of the \
             link imported as '{}' are posted through",
            other.alias
        ));
    }
    let alias = row_alias(event);
    let record = model
        .imported_type_scope
        .records
        .get(&alias)
        .ok_or_else(|| format!("the event {event} carries no record {alias}"))?;
    refusal_fields_are_made(&alias, record)?;
    let RefusalEnums { path, reason } = refusal_enums(model, &alias, static_enums, &spelling)?;
    let value = |held: &StaticEnumType, declared: &str| {
        variant_of(held, declared).map(|ident| format!("{}::{ident}", held.ty))
    };
    let field = |id: &str| {
        record
            .fields
            .iter()
            .find(|(held, _)| held == id)
            .map(|(_, ty)| ty)
    };
    let link = field(LINK_FIELD)
        .ok_or_else(|| format!("the record {alias} holds no `{LINK_FIELD}`"))
        .and_then(|ty| made(ty, LINK_FIELD, false, 0, model, &spelling))?
        .text;
    let (header, fallible) = match field(HEADER_FIELD) {
        None => (String::new(), false),
        Some(ValueType::Optional { elem }) => {
            let made = made(elem, HEADER_FIELD, false, 0, model, &spelling)?;
            let text = if made.fallible {
                format!(
                    "match refusal.{HEADER_FIELD} {{ ::core::option::Option::Some({HEADER_FIELD}) \
                     => ::core::option::Option::Some({}), ::core::option::Option::None => \
                     ::core::option::Option::None }}",
                    made.text
                )
            } else {
                format!("refusal.{HEADER_FIELD}.map(|{HEADER_FIELD}| {})", made.text)
            };
            (text, made.fallible)
        }
        Some(other) => {
            return Err(format!(
                "the field '{HEADER_FIELD}' of the record {alias} is of the type {other}, and a \
                 refusal holds its framer's value where the framer read it, an optional"
            ))
        }
    };
    let path_type = format!("{sibling}RefusalPath");
    let mut paths = Vec::with_capacity(kind.refusal_codecs.len() + 1);
    for codec in &kind.refusal_codecs {
        paths.push(CouplingArm {
            from: format!(
                "{path_type}::{}",
                crate::letter_case::to_pascal_case(codec.clone())
            ),
            to: value(path, codec)?,
        });
    }
    paths.push(CouplingArm {
        from: format!("{path_type}::{NO_ROW_PATH}"),
        to: value(path, NO_ROW_VARIANT)?,
    });
    let reason_type = format!("{sibling}RefusalReason");
    let reasons = vec![
        CouplingArm {
            from: format!("{reason_type}::Oversize"),
            to: value(reason, REASON_OVERSIZE)?,
        },
        CouplingArm {
            from: format!("{reason_type}::Unmatched"),
            to: value(reason, REASON_UNMATCHED)?,
        },
    ];
    // A failure the Rust runtime does not declare is none a decode answers
    // there (`CodecFailure::declared_on`), so the arm a refusal outside the
    // vocabulary takes, `other`, holds it.
    let failures = CodecFailure::ALL
        .iter()
        .filter(|failure| failure.declared_on(Language::Rust))
        .map(|failure| {
            Ok(CouplingArm {
                from: format!(
                    "::sce_forge_runtime::codec::{}",
                    failure.symbol(Language::Rust)
                ),
                to: value(reason, &failure.refusal_reason())?,
            })
        })
        .collect::<Result<Vec<_>, String>>()?;
    Ok(RustCouplingRefusal {
        refusal: format!("{sibling}Refusal"),
        variant: crate::member_spelling::to_event_variant(event.to_string()),
        payload: crate::forge::payload_names::rust_payload_struct(machine, event),
        link,
        paths,
        reasons,
        codec: format!("{reason_type}::Codec"),
        failures,
        other: value(reason, REASON_OTHER)?,
        header,
        fallible,
        closes: kind.refusal_closes,
    })
}

/// The machine's value of `ty` made of the link's value at `place`: a place of
/// the value itself, or, where `by_ref`, of a reference to it. `depth` names
/// the bindings of each nested closure and loop, so none hides its holder's.
fn made(
    ty: &ValueType,
    place: &str,
    by_ref: bool,
    depth: usize,
    model: &SCXMLModel,
    spelling: &RustComposed<'_>,
) -> Result<Made, String> {
    const PORTABLE: &str = "::sce_rust_runtime::portable";
    Ok(match ty {
        ValueType::Scalar(SceType::Enum(_)) => {
            return Err("it is of an enumeration, which a link's record view does not hold".into())
        }
        ValueType::Scalar(_) => Made {
            text: if by_ref {
                format!("*{place}")
            } else {
                place.to_string()
            },
            fallible: false,
        },
        // A text and a byte string are copied into the record's own, of the
        // bound the codec states: the record a post queues owns its data, as
        // every queued event's does. The storage is the record's type's, in
        // place or on the heap ([`rust_heap_copies`]), which the call infers.
        ValueType::Text { .. } | ValueType::Regexp { .. } => Made {
            text: format!("{PORTABLE}::SceString::from_text(&{place}[..]).ok()?"),
            fallible: true,
        },
        ValueType::Bytes { .. } => Made {
            text: format!("{PORTABLE}::BoundedList::from_slice(&{place}[..]).ok()?"),
            fallible: true,
        },
        ValueType::Record { alias } => {
            let record = model
                .imported_type_scope
                .records
                .get(alias)
                .ok_or_else(|| format!("it names the record {alias}, which is not derived"))?;
            let mut fallible = false;
            let mut fields = Vec::with_capacity(record.fields.len());
            for (id, field) in &record.fields {
                let made = made(
                    field,
                    &format!("{place}.{id}"),
                    false,
                    depth,
                    model,
                    spelling,
                )?;
                fallible |= made.fallible;
                fields.push(format!("{id}: {}", made.text));
            }
            Made {
                text: format!(
                    "{} {{ {} }}",
                    spelling.record_type(alias),
                    fields.join(", ")
                ),
                fallible,
            }
        }
        ValueType::Optional { elem } => {
            let present = format!("sce_present{depth}");
            let inner = made(elem, &present, true, depth + 1, model, spelling)?;
            let text = if inner.text == format!("*{present}") {
                format!("{place}.as_option().copied()")
            } else if !inner.fallible {
                format!("{place}.as_option().map(|{present}| {})", inner.text)
            } else {
                format!(
                    "match {place}.as_option() {{ ::core::option::Option::Some({present}) => \
                     ::core::option::Option::Some({}), ::core::option::Option::None => \
                     ::core::option::Option::None }}",
                    inner.text
                )
            };
            Made {
                text,
                fallible: inner.fallible,
            }
        }
        ValueType::List { elem, .. } => {
            let (list, entry) = (format!("sce_list{depth}"), format!("sce_entry{depth}"));
            let inner = made(elem, &entry, true, depth + 1, model, spelling)?;
            Made {
                text: format!(
                    "{{ let mut {list} = {PORTABLE}::BoundedList::new(); for {entry} in \
                     {place}.list_iter() {{ {list}.push({}).ok()?; }} {list} }}",
                    inner.text
                ),
                fallible: true,
            }
        }
        other => {
            return Err(format!(
                "it is of the type {other}, which a link's record view does not hold"
            ))
        }
    })
}

/// One member of the borrowed form of the record a row's event carries
/// (docs/adr/0124, as amended 2026-12-07): its type, which borrows for `'e`
/// where it is a text or a byte string, and the owned record's reading of its
/// own member as it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LentMember {
    pub id: String,
    pub ty: String,
    pub read: String,
}

/// The members of the borrowed form of the record `event` carries on the Rust
/// machine `machine`, where a row of a link the machine imports raises `event`
/// and the record holds a text or a byte string: the form every reader of the
/// event's data reads it through, lent by the drive in place of the slot the
/// frame was decoded in, and read of the owned record a post queues
/// (docs/adr/0124, as amended 2026-12-07). `None` for an event no row raises,
/// and for a record that holds no text or byte string, which is lent as the
/// owned record by reference: its every value is copied as it is read, and
/// there is nothing of the slot to borrow. `Err` names a member the borrowed
/// form does not hold yet: a list, a union, and a record that holds a text or
/// a byte string of its own.
pub fn lent_row(
    model: &SCXMLModel,
    machine: &str,
    event: &str,
) -> Option<Result<Vec<LentMember>, String>> {
    if !model
        .link_kinds
        .iter()
        .any(|kind| kind.rows.iter().any(|row| row == event))
    {
        return None;
    }
    let record = model.imported_type_scope.records.get(&row_alias(event))?;
    if !record
        .fields
        .iter()
        .any(|(_, ty)| holds_a_buffer(ty, model))
    {
        return None;
    }
    let spelling = RustComposed {
        machine,
        carrier: RustCarrier::Json,
    };
    // docs/adr/0111, D7: a byte string an argument lends on is read as the view
    // that holds the frame's slot.
    let lent_on = crate::forge::lent::rows_lent_on(model)
        .remove(event)
        .unwrap_or_default();
    Some(
        record
            .fields
            .iter()
            .map(|(id, ty)| lent_member(id, ty, lent_on.contains(id), model, &spelling))
            .collect(),
    )
}

/// Whether a value of `ty` holds a text or a byte string at any depth.
fn holds_a_buffer(ty: &ValueType, model: &SCXMLModel) -> bool {
    match ty {
        ValueType::Text { .. } | ValueType::Regexp { .. } | ValueType::Bytes { .. } => true,
        ValueType::Optional { elem } | ValueType::List { elem, .. } => holds_a_buffer(elem, model),
        ValueType::Record { alias } => {
            model
                .imported_type_scope
                .records
                .get(alias)
                .is_some_and(|record| {
                    record
                        .fields
                        .iter()
                        .any(|(_, field)| holds_a_buffer(field, model))
                })
        }
        _ => false,
    }
}

/// Whether `scalar` is a number or a truth value, which every form holds by
/// copy.
fn copied_scalar(scalar: &SceType) -> bool {
    !matches!(scalar, SceType::String | SceType::Bytes | SceType::Enum(_))
}

/// Whether the record `alias` is plain data, each field a number or a truth
/// value or an optional one, which the machine holds in a type that is `Copy`
/// and every form holds by copy.
fn plain_record(alias: &str, model: &SCXMLModel) -> bool {
    model
        .imported_type_scope
        .records
        .get(alias)
        .is_some_and(|record| {
            record.fields.iter().all(|(_, field)| match field {
                ValueType::Scalar(scalar) => copied_scalar(scalar),
                ValueType::Optional { elem } => {
                    matches!(&**elem, ValueType::Scalar(scalar) if copied_scalar(scalar))
                }
                _ => false,
            })
        })
}

/// The member `id` of `ty` of a borrowed form ([`lent_row`]); `lent_on` says
/// an argument lends it on (docs/adr/0111, D7), so a byte string is the view
/// that holds the frame's slot, which the record of an event that holds the
/// slot holds ([`rust_frame_held`]) and the drive makes of the frame.
fn lent_member(
    id: &str,
    ty: &ValueType,
    lent_on: bool,
    model: &SCXMLModel,
    spelling: &RustComposed<'_>,
) -> Result<LentMember, String> {
    let member = |ty: String, read: String| LentMember {
        id: id.to_string(),
        ty,
        read,
    };
    let unheld = |ty: &ValueType| {
        format!(
            "the field '{id}' is of the type {ty}, which the borrowed form of a row's record \
             does not hold yet"
        )
    };
    // The owned text and byte string deref to the slices the form holds.
    let borrowed = |ty: &ValueType| match ty {
        ValueType::Text { .. } | ValueType::Regexp { .. } => Some("&'e str"),
        ValueType::Bytes { .. } => Some("&'e [u8]"),
        _ => None,
    };
    let copied = |ty: &ValueType| match ty {
        ValueType::Scalar(scalar) if copied_scalar(scalar) => {
            Some(crate::forge::type_spelling::rust_type(scalar).to_string())
        }
        // The machine's enum is `Copy`: the listener a record of a link that
        // names its listeners holds (docs/adr/0111, amendment of 2026-12-14).
        ValueType::Scalar(SceType::Enum(reference)) => Some(
            crate::forge::static_lowering::rust_enum_type(spelling.machine, &reference.alias),
        ),
        ValueType::Record { alias } if plain_record(alias, model) => {
            Some(spelling.record_type(alias))
        }
        _ => None,
    };
    if lent_on {
        return match ty {
            ValueType::Bytes { .. } => Ok(member(
                format!("&'e {}", crate::forge::type_spelling::RUST_FRAME_BYTES),
                format!("&self.{id}"),
            )),
            _ => Err(format!(
                "the field '{id}' is of the type {ty}, and only a byte string is lent on \
                 (docs/adr/0111, D7)"
            )),
        };
    }
    if let Some(slice) = borrowed(ty) {
        return Ok(member(slice.to_string(), format!("&self.{id}")));
    }
    if let Some(held) = copied(ty) {
        return Ok(member(held, format!("self.{id}")));
    }
    let ValueType::Optional { elem } = ty else {
        return Err(unheld(ty));
    };
    if let Some(slice) = borrowed(elem) {
        return Ok(member(
            format!("::core::option::Option<{slice}>"),
            format!("self.{id}.as_deref()"),
        ));
    }
    match copied(elem) {
        Some(held) => Ok(member(
            format!("::core::option::Option<{held}>"),
            format!("self.{id}"),
        )),
        None => Err(unheld(ty)),
    }
}

/// The member of a borrowed form ([`lent_row`]) of `ty` made of the link's
/// value at `place`: a text and a byte string, present or optional, borrowed
/// as the slice the codec decoded in place, and every other value copied as
/// the owned record makes it ([`made`]), which for a value the form holds
/// cannot fail.
fn lent_made(
    ty: &ValueType,
    place: &str,
    model: &SCXMLModel,
    spelling: &RustComposed<'_>,
) -> Result<String, String> {
    match ty {
        ValueType::Text { .. } | ValueType::Regexp { .. } | ValueType::Bytes { .. } => {
            return Ok(format!("&{place}[..]"))
        }
        ValueType::Optional { elem }
            if matches!(
                **elem,
                ValueType::Text { .. } | ValueType::Regexp { .. } | ValueType::Bytes { .. }
            ) =>
        {
            return Ok(format!(
                "{place}.as_option().map(|sce_present0| &sce_present0[..])"
            ))
        }
        _ => {}
    }
    let made = made(ty, place, false, 0, model, spelling)?;
    if made.fallible {
        return Err(format!(
            "it is of the type {ty}, which the borrowed form of a row's record does not hold yet"
        ));
    }
    Ok(made.text)
}

/// The link whose row raises `event`, where the event a post of the Rust
/// machine `machine` makes of it holds its frame's slot (docs/adr/0111,
/// amendment of 2026-12-09): the link is pumped over its rx-pool
/// ([`LinkKind::frames_pool`]), that pool is `shared`
/// ([`LinkKind::frames_shared`]), the event's record holds a text or a byte
/// string ([`lent_row`]), and the machine's own readers read typed data. The
/// record then holds each of them as a view of the frame that holds the slot
/// ([`frame_view`]), and no byte of the frame is copied.
///
/// None for a row whose record lends nothing, which is posted as the record
/// it owns; for a link that receives into no pool, or into an `owner`'s, a
/// pool that is not `Sync`, so that no value that names it is `Send` and an
/// inbox takes none; and for a machine whose own readers read the text of
/// every event, whose post writes that text, which is a copy.
///
/// The coupling, which writes the post, and the typed channel, which declares
/// the record, both read it here.
pub(crate) fn rust_frame_held<'m>(
    model: &'m SCXMLModel,
    machine: &str,
    event: &str,
) -> Option<&'m LinkKind> {
    if crate::forge::payload_names::reads_event_wire(model) {
        return None;
    }
    let kind = model.link_kinds.iter().find(|kind| {
        kind.frames_pool.is_some() && kind.frames_shared && kind.rows.iter().any(|row| row == event)
    })?;
    matches!(lent_row(model, machine, event), Some(Ok(_))).then_some(kind)
}

/// The type the record of an event that holds its frame's slot
/// ([`rust_frame_held`]) holds a member of `ty` in, where the member is a view
/// of the frame: a text and a byte string, present or optional, each a view
/// that holds the slot it lies in (`sce_portable_bytes::FrameText`,
/// `FrameBytes`). None for every other member, which the record holds as the
/// value it is.
pub(crate) fn frame_view(ty: &ValueType) -> Option<String> {
    const PORTABLE: &str = "::sce_rust_runtime::portable";
    let view = |ty: &ValueType| match ty {
        ValueType::Text { .. } | ValueType::Regexp { .. } => Some("FrameText"),
        ValueType::Bytes { .. } => Some("FrameBytes"),
        _ => None,
    };
    if let Some(held) = view(ty) {
        return Some(format!("{PORTABLE}::{held}"));
    }
    let ValueType::Optional { elem } = ty else {
        return None;
    };
    view(elem).map(|held| format!("::core::option::Option<{PORTABLE}::{held}>"))
}

/// The members of the record `event` carries that the Rust machine `machine`
/// holds as views of the event's frame, each with the type it is held in
/// ([`frame_view`]); empty for an event whose post holds nothing of a slot
/// ([`rust_frame_held`]).
pub(crate) fn rust_frame_views(
    model: &SCXMLModel,
    machine: &str,
    event: &str,
) -> BTreeMap<String, String> {
    if rust_frame_held(model, machine, event).is_none() {
        return BTreeMap::new();
    }
    let Some(record) = model.imported_type_scope.records.get(&row_alias(event)) else {
        return BTreeMap::new();
    };
    record
        .fields
        .iter()
        .filter_map(|(id, ty)| frame_view(ty).map(|held| (id.clone(), held)))
        .collect()
}

/// The type the record of a row's event holds a member of `ty` in where a
/// post copies it out of the slot it was decoded in: a text and a byte
/// string, present or optional, each the portable type of its bound held on
/// the heap (`::sce_rust_runtime::portable::Heap`), which keeps the bytes the
/// value has and never more than the bound. None for every other member,
/// which the record holds as the machine holds it.
pub(crate) fn heap_copy(ty: &ValueType) -> Option<String> {
    const PORTABLE: &str = "::sce_rust_runtime::portable";
    let copy = |ty: &ValueType| match ty {
        ValueType::Text { max } | ValueType::Regexp { max } => {
            Some(format!("{PORTABLE}::SceString<{}, {RUST_HEAP}>", max.max))
        }
        ValueType::Bytes { max } => Some(format!("{PORTABLE}::SceBytes<{}, {RUST_HEAP}>", max.max)),
        _ => None,
    };
    if let Some(held) = copy(ty) {
        return Some(held);
    }
    let ValueType::Optional { elem } = ty else {
        return None;
    };
    copy(elem).map(|held| format!("::core::option::Option<{held}>"))
}

/// The storage a copied member is held in ([`heap_copy`]): the portable
/// crate's heap, which holds the bytes a value has and never more than its
/// bound.
const RUST_HEAP: &str = "::sce_rust_runtime::portable::Heap";

/// The reader of a member of `ty` held on the heap ([`heap_copy`]) out of the
/// JSON value at `value`, as `spelling` writes the reader of each other
/// member: a text and a byte string, present or optional, read by the
/// runtime's reader of their bound into the storage of the heap. None for
/// every other member, which is read as the machine holds it.
pub(crate) fn heap_read(
    ty: &ValueType,
    value: &str,
    spelling: &RustComposed<'_>,
) -> Option<String> {
    let read = |ty: &ValueType, value: &str| match ty {
        ValueType::Text { max } => Some(crate::forge::composed_lowering::rust_read_text(
            max.max, value, RUST_HEAP,
        )),
        ValueType::Regexp { max } => Some(crate::forge::composed_lowering::rust_read_regexp(
            max.max,
            crate::forge::regexp_literal::nfa_state_bound(),
            value,
            RUST_HEAP,
        )),
        ValueType::Bytes { max } => Some(crate::forge::composed_lowering::rust_read_bytes(
            max.max, value, RUST_HEAP,
        )),
        _ => None,
    };
    if let Some(read) = read(ty, value) {
        return Some(read);
    }
    let ValueType::Optional { elem } = ty else {
        return None;
    };
    // A Rust closure's types are inferred, so the element's type is not spelled.
    read(elem, spelling.read_binding()).map(|elem| spelling.read_optional(value, &elem, ""))
}

/// The members of the record `event` carries that the Rust machine
/// `machine` holds on the heap, each with the type it is held in
/// ([`heap_copy`]): the record a post copies a row's value into, where the
/// record holds a text or a byte string and has a borrowed form
/// ([`lent_row`]), the post holds no slot of the frame
/// ([`rust_frame_held`]), and the machine's own readers read typed data
/// (docs/adr/0111, amendment of 2026-12-09, "A copy holds the bytes it has").
/// A link that receives into no pool, or into an `owner`'s, leaves the post
/// no slot to view, so it copies; held at the bound in place, the copy would
/// make every entry and every event of the machine the size of its largest
/// row, on every stack that holds one. Each reader reads the record through
/// its borrowed form, as a slice, so none reads the storage.
///
/// A machine whose door reads the record out of the text of every event
/// ([`door_lifts`]) holds the record so too: its post copies, never viewing
/// a frame ([`rust_frame_held`]), and its lift reads each such member out of
/// the text onto the heap ([`rust_heap_reads`]), so neither makes a value of
/// the member's bound on the stack.
///
/// Empty for an event whose post views its frame and for a record that holds
/// no text or byte string.
pub(crate) fn rust_heap_copies(
    model: &SCXMLModel,
    machine: &str,
    event: &str,
) -> BTreeMap<String, String> {
    if rust_frame_held(model, machine, event).is_some()
        || !matches!(lent_row(model, machine, event), Some(Ok(_)))
    {
        return BTreeMap::new();
    }
    let Some(record) = model.imported_type_scope.records.get(&row_alias(event)) else {
        return BTreeMap::new();
    };
    record
        .fields
        .iter()
        .filter_map(|(id, ty)| heap_copy(ty).map(|held| (id.clone(), held)))
        .collect()
}

/// The members of the record `event` carries that the Rust machine
/// `machine` holds in another type than the one its static lowering names
/// for the member's type, each with that type: a view of the frame where the
/// post holds its slot ([`rust_frame_views`]), and a copy on the heap where
/// it copies ([`rust_heap_copies`]). Either way the record is a few words
/// whatever the bound of what it holds, and dereferences to the slice its
/// borrowed form reads. The typed channel declares the record by it.
pub fn rust_row_held(model: &SCXMLModel, machine: &str, event: &str) -> BTreeMap<String, String> {
    let views = rust_frame_views(model, machine, event);
    if !views.is_empty() {
        return views;
    }
    rust_heap_copies(model, machine, event)
}

/// The reader each member the record of `event` holds on the heap
/// ([`rust_heap_copies`]) is lifted by out of the event's text, as
/// `spelling` binds the field's value ([`heap_read`]): what a machine whose
/// door reads the record out of text ([`door_lifts`]) lifts the row by, into
/// the heap where the record holds the member, not into an array of its bound
/// on the stack. Empty where the record holds nothing on the heap.
pub fn rust_heap_reads(
    model: &SCXMLModel,
    machine: &str,
    event: &str,
    spelling: &RustComposed<'_>,
) -> BTreeMap<String, String> {
    let copies = rust_heap_copies(model, machine, event);
    let Some(record) = model.imported_type_scope.records.get(&row_alias(event)) else {
        return BTreeMap::new();
    };
    record
        .fields
        .iter()
        .filter(|(id, _)| copies.contains_key(id.as_str()))
        .filter_map(|(id, ty)| {
            heap_read(ty, spelling.read_binding(), spelling).map(|read| (id.clone(), read))
        })
        .collect()
}

/// The member of the record a post makes of a row that holds its frame's slot
/// ([`rust_frame_held`]), of `ty`, made of the link's value at `place` and of
/// `frame`, the hold of the slot the post took: a text and a byte string,
/// present or optional, the view of the slice the codec decoded in place
/// ([`frame_view`]), which fails by `?` where that slice does not lie in the
/// slot; and every other value as the borrowed form makes it ([`lent_made`]).
fn framed_made(
    ty: &ValueType,
    place: &str,
    model: &SCXMLModel,
    spelling: &RustComposed<'_>,
) -> Result<String, String> {
    let view = |ty: &ValueType| match ty {
        ValueType::Text { .. } | ValueType::Regexp { .. } => Some("text_of"),
        ValueType::Bytes { .. } => Some("bytes_of"),
        _ => None,
    };
    if let Some(of) = view(ty) {
        return Ok(format!("frame.{of}(&{place}[..])?"));
    }
    if let ValueType::Optional { elem } = ty {
        if let Some(of) = view(elem) {
            return Ok(format!(
                "match {place}.as_option() {{ ::core::option::Option::Some(sce_present0) => \
                 ::core::option::Option::Some(frame.{of}(&sce_present0[..])?), \
                 ::core::option::Option::None => ::core::option::Option::None }}"
            ));
        }
    }
    lent_made(ty, place, model, spelling)
}

/// One event of a link's rows, as a C11 machine's coupling makes it.
#[derive(Debug, Clone, serde::Serialize)]
pub struct C11CouplingRow {
    /// The event, as the link's document names it.
    pub name: String,
    /// The enumerator of the link's `_inbound_t` the pump hands the event under.
    pub inbound: String,
    /// The event's constant in the machine's event enum.
    pub event: String,
    /// The struct the machine holds the event's data in.
    pub payload: String,
    /// The member of the machine's payload, event data and storage of received
    /// rows the event's record is held in.
    pub member: String,
    /// The tag of the event's data.
    pub tag: String,
    /// The machine's function that processes the event with its record lent
    /// ([`crate::forge::payload_names::c11_row_lend`]).
    pub lend: String,
    /// The machine's function that writes the record as the JSON its event
    /// carries ([`crate::forge::payload_names::c11_payload_wire_fn`]).
    pub wire: String,
    /// The machine's function that answers whether the record holds what the
    /// pump handed on.
    pub fits: String,
    /// The machine's function that makes the record of what the pump handed
    /// on, once `fits` answered that the record holds it.
    pub make: String,
    /// The statements of `fits`: each bound of the record at `_row`, which they
    /// read by `sizeof` alone, and the bound of each byte string the record
    /// holds lent, which they name, held against the value the pump handed on
    /// in `received` and the framer's value at `header`, a value past one a
    /// `return false;`.
    pub checks: String,
    /// The statements of `make`: the record at `_row`, zeroed by its holder,
    /// written of the handle `instance`, the value in `received` and the
    /// framer's value at `header`. None of them fails.
    pub writes: String,
    /// The byte strings the record holds lent ([`c11_lent_bytes`]), in the
    /// order the record declares them; none for a record that copies all it
    /// holds. Each is a view of the bytes the pump decoded, which are the
    /// pump's once its call returns, so a post keeps the bytes themselves in
    /// the slot of the entry that holds the record, end to end in this order
    /// (docs/adr/0086, section 8, item 8), where the machine's own readers
    /// read an event's typed data alone ([`C11Coupling::kept`]).
    pub lent: Vec<C11LentBytes>,
    /// The most bytes an entry keeps of them: the sum of their bounds
    /// ([`c11_lent_max_len`]).
    pub lent_max_len: u64,
    /// An entry of the event holds the slot of the receive pool its frame is
    /// in ([`c11_frame_held`]): a post keeps the record with its views aimed
    /// at that slot, the slot's index beside it, and no byte in the entry's
    /// own slot.
    pub framed: bool,
    /// The statements by which a post holds each byte string of the value in
    /// `received` to the slot `slot` its frame is in ([`c11_within`]), a byte
    /// string that lies elsewhere a `return false;`; empty for a row whose
    /// entry holds no slot.
    pub within: String,
    /// The byte strings of the record an argument lends on (docs/adr/0111,
    /// D7), in the order the record declares them, each lent to the host as a
    /// view of the slot its frame is in ([`C11LentOn`]): the drive is then
    /// handed the frame's index, as the post is, and holds the bytes to the
    /// slot first. Empty for a row none of whose byte strings is lent on.
    pub lent_on: Vec<String>,
}

/// A byte string of a row's record an argument lends on in a C11 machine
/// (docs/adr/0111, D7), as the machine makes the view it hands the host: of the
/// slot of the receive pool the event's frame is in, which the event's entry
/// holds where the event was posted, and the delivery holds for its call where
/// the event was driven.
#[derive(Debug, Clone, serde::Serialize)]
pub struct C11LentOn {
    /// The row's event, as the link's document names it.
    pub event: String,
    /// The alias the document imports the link under.
    pub alias: String,
    /// The name of the link's member among the pools the host registered.
    pub link: String,
    /// The prefix of the pool's functions ([`C11CouplingFrames::pool`]).
    pub pool: String,
    /// The struct the machine holds the event's data in.
    pub payload: String,
    /// The member of the machine's event data the event's record is read
    /// through.
    pub row: String,
    /// The field of the record that holds the byte string.
    pub id: String,
    /// The member of the machine's views lent on that holds this one.
    pub member: String,
    /// The machine's function that makes the view and answers it
    /// ([`c11_lent_on_fn`]).
    pub function: String,
}

/// The function of the C11 machine `sm` that makes the view of the byte string
/// `id` of the record of `event` an argument lends on (docs/adr/0111, D7): the
/// coupling defines it, and the lowering of the argument calls it.
pub(crate) fn c11_lent_on_fn(sm: &str, event: &str, id: &str) -> String {
    format!(
        "{sm}_lent_on_{}_{id}",
        crate::forge::payload_names::c11_event_token(event).to_lowercase()
    )
}

/// A byte string a C11 machine is lent ([`c11_lent_bytes`]): the field of the
/// record that holds it, and the bound of the field's type.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct C11LentBytes {
    pub id: String,
    pub max: u32,
}

/// The most bytes of the byte strings `lent` at once: the sum of their bounds,
/// which an entry that keeps them end to end holds (docs/adr/0086, section 8,
/// item 8).
pub fn c11_lent_max_len(lent: &[C11LentBytes]) -> u64 {
    lent.iter().map(|bytes| u64::from(bytes.max)).sum()
}

/// The bound of the byte string the field `id` of a row's record, of the type
/// `ty`, holds lent in a C11 machine; none for a field that is copied. A byte
/// string the record holds as a field of its own is lent. The handle and the
/// framer's value are records, made field by field, and a byte string inside a
/// record, a list or an optional value is held in the type its holder
/// declares, a buffer of its bound, so it is copied with its holder.
fn c11_lends(id: &str, ty: &ValueType) -> Option<u32> {
    match (id, ty) {
        (LINK_FIELD | HEADER_FIELD, _) => None,
        (_, ValueType::Bytes { max }) => Some(max.max),
        _ => None,
    }
}

/// The byte strings the record of `event` holds lent in the C11 machine
/// `model` (docs/adr/0111, D2, as amended 2026-12-08): those a row of a link
/// the document imports carries as fields of its record's own; none for any
/// other event.
///
/// The record holds each as a view of bytes another holder keeps
/// ([`crate::forge::composed_lowering::C11_LENT_BYTES`]), whose `data` and `len`
/// a reader names as it names a buffer's. Under the drive the coupling aims it
/// at the bytes of the value the link's pump handed on, which stand until the
/// pump's call returns, and the event is processed within that call: nothing
/// is copied, and the record holds no buffer of the bound. Where the link
/// hands on the value that borrows ([`crate::model::LinkKind::lent_rows`])
/// those bytes are the frame's own, where the link received it; any other
/// value owns them in its array, a copy the link's decode made. A post keeps the
/// bytes in the slot of the entry that holds the record, and the view is
/// aimed at them where the machine takes the event (docs/adr/0086, section 8,
/// item 8). A machine whose own readers read an event's data as JSON is
/// posted the record as that text, which it lifts into its own buffer of the
/// field, the view aimed at that
/// (`forge::generator::build_c11_event_payload`); no other machine
/// holds such a buffer, since none lifts the record of a link's event
/// ([`door_lifts`]).
pub fn c11_lent_bytes(model: &SCXMLModel, event: &str) -> Vec<C11LentBytes> {
    if !model.is_link_row(event) {
        return Vec::new();
    }
    model
        .imported_type_scope
        .records
        .get(&row_alias(event))
        .map(|record| {
            record
                .fields
                .iter()
                .filter_map(|(id, ty)| {
                    c11_lends(id, ty).map(|max| C11LentBytes {
                        id: id.clone(),
                        max,
                    })
                })
                .collect()
        })
        .unwrap_or_default()
}

/// What a C11 coupling makes a byte string the record holds lent with
/// ([`c11_lends`]): the view at `out` aimed at the bytes of the link's value
/// at `input`, once their count was held to `max`, the bound of the field's
/// type. Nothing is copied.
///
/// `viewed` says which value the link handed on
/// ([`crate::model::LinkKind::lent_rows`]). The value that owns its bytes holds
/// them in an array at `input`, their count beside it (`<field>_len`), and
/// the view is of that array, which is the link's own for the call. The value
/// that borrows (docs/adr/0111, amendment of 2026-12-08) holds a view at
/// `input` already, of the frame where the link received it, and the record's
/// view is aimed where that one points: at the slot of the receive pool, for
/// a link pumped over one.
fn c11_lent(out: &str, input: &str, max: u32, pad: &str, viewed: bool) -> C11Made {
    let (data, len) = if viewed {
        (format!("{input}.data"), format!("{input}.len"))
    } else {
        (input.to_string(), format!("(size_t){input}_len"))
    };
    C11Made {
        checks: format!("{pad}if ({len} > {max}u) {{\n{pad}    return false;\n{pad}}}\n"),
        writes: format!("{pad}{out}.data = {data};\n{pad}{out}.len = {len};\n"),
        texts: false,
    }
}

/// The link whose receive pool an entry of `event` holds a slot of in the C11
/// machine `model` (docs/adr/0111, amendments of 2026-12-08): the link is
/// pumped over its rx-pool ([`LinkKind::frames_pool`]), it hands the event's
/// value on as the value that borrows ([`LinkKind::lent_rows`]), so each byte
/// string the record lends ([`c11_lent_bytes`]) is a view of the frame in the
/// slot, and the machine's own readers read an event's typed data alone. A
/// post of such an event takes a hold of the slot, and the entry is the record
/// and the slot's index.
///
/// None for any other event: a row of a link that receives into no pool, a row
/// whose value owns its bytes (the framer's own value, a codec whose decode
/// lends nothing), whose views are of the delivery's copy, a row whose record
/// lends nothing, and every event of a machine whose own readers read the text
/// of an event's data, which a post writes into the entry's slot. A post keeps
/// such a row as on a link with no pool.
///
/// The coupling, which writes the post, and the slot of `_event.data`, which
/// holds nothing of such an event (`forge::generator::c11_data_slot`),
/// both read it here.
pub fn c11_frame_held<'m>(model: &'m SCXMLModel, event: &str) -> Option<&'m LinkKind> {
    if crate::forge::payload_names::reads_event_wire(model)
        || c11_lent_bytes(model, event).is_empty()
    {
        return None;
    }
    model
        .link_kinds
        .iter()
        .find(|kind| kind.frames_pool.is_some() && kind.lent_rows.iter().any(|lent| lent == event))
}

/// The statement by which a post of the machine `sm` holds the byte string
/// the link's value views at `input` to the slot its frame is in, `slot`, the
/// span the pool answers of the frame's index (docs/adr/0111, amendment of
/// 2026-12-08, "The views are held to the slot"): an entry keeps the view past
/// the post, and holds that slot alone for it.
fn c11_within(sm: &str, input: &str, pad: &str) -> String {
    format!(
        "{pad}if (!{sm}_link_lies_in(slot.ptr, slot.len, {input}.data, {input}.len)) {{\n{pad}    return \
         false;\n{pad}}}\n"
    )
}

/// The refusals of a link, as a C11 machine's coupling makes the record of the
/// event they are posted as (docs/adr/0111, D2).
#[derive(Debug, Clone, serde::Serialize)]
pub struct C11CouplingRefusal {
    /// The event, as the link's document names it.
    pub name: String,
    /// The event's constant in the machine's event enum.
    pub event: String,
    /// The struct the machine holds the event's data in.
    pub payload: String,
    /// The member of the machine's payload, event data and storage of received
    /// rows the event's record is held in.
    pub member: String,
    /// The tag of the event's data.
    pub tag: String,
    /// The machine's function that processes the event with its record lent
    /// ([`crate::forge::payload_names::c11_row_lend`]).
    pub lend: String,
    /// The machine's function that writes the record as the JSON its event
    /// carries ([`crate::forge::payload_names::c11_payload_wire_fn`]).
    pub wire: String,
    /// The type the link's pump hands a refusal in.
    pub refusal: String,
    /// The machine's function that answers whether the record holds the
    /// refusal the pump handed on.
    pub fits: String,
    /// The machine's function that makes the record of that refusal, once
    /// `fits` answered that the record holds it.
    pub make: String,
    /// The statements of `fits`: the path held to those the link declares, and
    /// each bound of the record at `_row`, which they read by `sizeof` alone,
    /// held against the framer's value where `refusal` holds it, a value past
    /// one a `return false;`.
    pub checks: String,
    /// The statements of `make`: the record at `_row`, zeroed by its holder,
    /// written of the handle `instance` and of `refusal`. None of them fails.
    pub writes: String,
    /// The record's member that holds how many refusals the latch of the
    /// instance counted into this one (sce/link_latch.h): zero as `make`
    /// leaves it, and written by the machine where it posts a refusal out of
    /// a latch.
    pub untold: String,
}

/// The event a link signals its backpressure by, as a C11 machine makes its
/// record (docs/adr/0111, D2): the machine posts it into its own inbox once a
/// drain made room, for the events of an instance's rows the inbox had no room
/// for, counted in the tally of the instance (sce/link_latch.h).
#[derive(Debug, Clone, serde::Serialize)]
pub struct C11CouplingSignal {
    /// The event, as the link's document names it.
    pub name: String,
    /// The event's constant in the machine's event enum.
    pub event: String,
    /// The struct the machine holds the event's data in.
    pub payload: String,
    /// The member of the machine's payload and event data the event's record
    /// is held in.
    pub member: String,
    /// The tag of the event's data.
    pub tag: String,
    /// The machine's function that writes the record as the JSON its event
    /// carries ([`crate::forge::payload_names::c11_payload_wire_fn`]).
    pub wire: String,
    /// The statements that write the handle `instance` into the record at
    /// `_row`, which its holder zeroed.
    pub writes: String,
    /// The record's member that holds how many events were lost, which the
    /// machine writes of the tally it takes.
    pub lost: String,
}

/// One link a C11 machine imports whose rows raise events, as its coupling
/// receives them.
#[derive(Debug, Clone, serde::Serialize)]
pub struct C11CouplingKind {
    /// The alias the document imports it under.
    pub alias: String,
    /// The alias as a C identifier: the suffix of the functions a host
    /// receives and posts its events by, and the name of the machine's table
    /// of it.
    pub name: String,
    /// How many instances its table holds at once.
    pub capacity: u32,
    /// The line that includes the link's header, by the sibling convention
    /// every import uses.
    pub include: String,
    /// The type its pump hands each event's value in.
    pub received: String,
    /// The type of its framer's value.
    pub framer: String,
    pub rows: Vec<C11CouplingRow>,
    /// Its refusals, where the link names the event they are posted as.
    pub refusal: Option<C11CouplingRefusal>,
    /// Its backpressure is `block`: an event of a row the inbox has no room
    /// for is kept by the link's pump and handed on again, so the post that
    /// offered it counts no refusal ([`crate::model::LinkKind::blocks`]).
    pub blocks: bool,
    /// The event it signals its backpressure by, where its policy is
    /// `signal-event`: an event of a row the inbox has no room for is counted
    /// in the tally of its instance, and the machine is told the count.
    pub signal: Option<C11CouplingSignal>,
    /// The pool the link's instances receive into, where an entry of one of
    /// its rows holds its frame's slot ([`C11CouplingRow::framed`]): the host
    /// registers it with the machine, and the link's post is handed each
    /// frame's index.
    pub frames: Option<C11CouplingFrames>,
    /// Each record of the link's events holds the listener an instance came
    /// in on (docs/adr/0111, amendment of 2026-12-14): each function that
    /// makes one is handed `came_in_on`, the listener's position among those
    /// the link names counted from one, zero for an instance the machine
    /// dialed, which the drive reads of the machine's table and a post of the
    /// listening word of the instance's entry (sce/link_latch.h).
    pub listened: bool,
    /// Whether an argument lends a byte string of a row of it on
    /// (docs/adr/0111, D7): the call under the drive is then handed the index
    /// of the frame's slot, as the post is.
    pub lends_on: bool,
}

/// The receive pool of a link whose posted events hold their frame's slot in a
/// C11 machine (docs/adr/0111, D4), as the machine names its lending form.
#[derive(Debug, Clone, serde::Serialize)]
pub struct C11CouplingFrames {
    /// The prefix of the pool's functions and types, whose lending form is
    /// `<pool>_over_t`.
    pub pool: String,
    /// The line that includes the header of the pool's lending form,
    /// `<pool>_over.h`.
    pub include: String,
    /// The type of the function the link's pump over the pool injects an event
    /// through, which hands each event the index of its frame's slot.
    pub inject: String,
}

/// A row of a link whose entry in a C11 machine holds its frame's slot
/// ([`c11_frame_held`]), as the machine releases that slot where the entry
/// ends.
#[derive(Debug, Clone, serde::Serialize)]
pub struct C11CouplingFramed {
    /// The tag of the event's data.
    pub tag: String,
    /// The name of the link's member among the pools the host registered.
    pub link: String,
    /// The prefix of the pool's functions ([`C11CouplingFrames::pool`]).
    pub pool: String,
}

/// An event a C11 machine's coupling raises whose data a step of its run trace
/// says (docs/adr/0156, D17), as the trace port writes the text of that data
/// (docs/adr/0086, section 8, item 8).
#[derive(Debug, Clone, serde::Serialize)]
pub struct C11CouplingTraced {
    /// The tag of the event's data.
    pub tag: String,
    /// The member of the machine's event data the event's record is read
    /// through.
    pub member: String,
    /// The machine's function that writes the record as the JSON its event
    /// carries ([`crate::forge::payload_names::c11_payload_wire_fn`]).
    pub wire: String,
}

/// A row of a link whose entry in a C11 machine keeps the byte strings its
/// record lends in its slot (docs/adr/0086, section 8, item 8), as the
/// machine counts those bytes where an entry copies them and aims the
/// record's views at them where it takes the event.
#[derive(Debug, Clone, serde::Serialize)]
pub struct C11CouplingKept {
    /// The tag of the event's data.
    pub tag: String,
    /// The member of the machine's payload the event's record is held in.
    pub member: String,
    /// The byte strings the record lends, in the order it declares them.
    pub lent: Vec<C11LentBytes>,
}

/// The coupling of a C11 machine to the links it imports, as its templates
/// write it.
#[derive(Debug, Clone, serde::Serialize)]
pub struct C11Coupling {
    pub kinds: Vec<C11CouplingKind>,
    /// A record holds a text, which the machine holds to its buffer and copies
    /// into it through two functions of its source.
    pub texts: bool,
    /// The machine's own readers read an event's data as JSON
    /// ([`crate::forge::payload_names::reads_event_wire`]), so the coupling
    /// writes the record's beside it in every build; any other machine's
    /// writes none, and its trace port writes the text where it reads it.
    pub wire: bool,
    /// The events the coupling raises whose data the run trace says, in the
    /// order of the links and, within one, its rows, its refusals and its
    /// signal: the trace port of a build that has one writes the text of each
    /// from its record, where the step that takes the event is opened
    /// (docs/adr/0086, section 8, item 8). None for a machine whose own readers
    /// read the text, whose trace reads it out of the entry as they do.
    pub traced: Vec<C11CouplingTraced>,
    /// The rows whose entry keeps bytes in its slot beside the record, in the
    /// order of the links and their rows: those whose record holds a byte
    /// string lent, which a post keeps as the bytes themselves and whose
    /// views the machine aims at its own slot where it takes the event
    /// (docs/adr/0086, section 8, item 8). None for a machine whose own
    /// readers read the text, whose post keeps such a row as that text.
    pub kept: Vec<C11CouplingKept>,
    /// The rows whose entry holds its frame's slot, in the order of the links
    /// and their rows; none of them is among `kept`.
    pub framed: Vec<C11CouplingFramed>,
    /// The byte strings an argument lends on, in the order of the links, their
    /// rows and the fields of each record (docs/adr/0111, D7); each of a row
    /// among `framed`.
    pub lent_on: Vec<C11LentOn>,
}

/// What a C11 coupling makes a value of the machine's with: the statements
/// that hold the link's value to the bounds of the machine's, each a
/// `return false;` past one, the statements that write it once they held, and
/// whether one of them copies a text.
#[derive(Debug, Default)]
struct C11Made {
    checks: String,
    writes: String,
    texts: bool,
}

impl C11Made {
    /// `part`, after what is made already.
    fn push(&mut self, part: C11Made) {
        self.checks.push_str(&part.checks);
        self.writes.push_str(&part.writes);
        self.texts |= part.texts;
    }
}

/// What a C11 coupling writes its statements of: the machine's symbol, which
/// names the functions that hold a text to its buffer and copy it, and the
/// model whose records it reads.
struct C11Maker<'a> {
    sm: &'a str,
    model: &'a SCXMLModel,
}

/// The C11 coupling of `model` to the links it imports, the machine's symbols
/// carrying `csym_prefix`; none for a machine that imports no link whose rows
/// raise events (docs/adr/0111, D2, as amended 2026-12-08).
///
/// The machine includes each link's header and names its types by the sibling
/// convention every import uses (`#include "<document>.h"`, `<document>_t`).
/// Each row's event is made of what the pump hands on (the handle of the
/// instance, the value the row carries and the framer's value) into the record
/// the event carries: in the machine's own storage, lent to the call that
/// processes it (docs/adr/0124, D2), or in the slot of the machine's inbox a
/// post writes (docs/adr/0084). A text is copied into the record's buffer of
/// its bound: a C machine reads a text as a buffer that ends in a NUL, and the
/// codec's text in the slot ends in none. A byte string the record holds as a
/// field of its own is lent ([`c11_lent_bytes`]): the record's view is aimed
/// at the bytes in the pump's slot, and the record copies nothing of them. A
/// post, which outlives the pump's call, keeps them in the slot of its entry
/// ([`C11Coupling::kept`]).
///
/// A record is made in two steps, each a function of the machine's source: the
/// value is held to every bound of the record, and written once it held. The
/// inbox writes an input where it keeps it through a writer that cannot fail,
/// so a post holds the value before it posts and its writer writes alone; the
/// drive makes its record by the same two. A record the coupling cannot make
/// is refused by name.
///
/// A link that names the event its refusals are posted as hands the machine
/// each of them the same two ways ([`C11CouplingRefusal`]): the record is made
/// of the link's own refusal, its path and its reason each the machine's value
/// for it, among `static_enums`, the enums the machine's static lowering
/// declared.
pub fn c11_coupling(
    model: &SCXMLModel,
    csym_prefix: &str,
    static_enums: &[StaticEnumType],
) -> Result<Option<C11Coupling>, GenerateError> {
    let sm = format!("{csym_prefix}{}", model.name);
    let maker = C11Maker { sm: &sm, model };
    let sibling = |document: &str| {
        crate::forge::import_identity::forge_import_identity(
            document,
            &crate::language::Language::C11,
            false,
            &crate::compile_options::ForgeCompileOptions::default(),
        )
    };
    let mut kinds = Vec::new();
    let mut texts = false;
    let rows_lent_on = crate::forge::lent::rows_lent_on(model);
    for kind in &model.link_kinds {
        if kind.rows.is_empty() {
            continue;
        }
        let unmade = |why: String| {
            GenerateError::unsupported(format!(
                "the C11 coupling of machine '{}' to the link it imports as '{}' cannot be \
                 written: {why} (docs/adr/0111, D2)",
                model.name, kind.alias
            ))
        };
        let link = crate::letter_case::to_snake_case(kind.link.clone());
        let link_upper = link.to_uppercase();
        let mut rows = Vec::with_capacity(kind.rows.len());
        // Every record of a link that names its listeners holds the listener.
        let mut listened = false;
        for event in &kind.rows {
            // docs/adr/0111, amendment of 2026-12-08: the link hands this
            // event's value on as the value that borrows its byte string.
            let viewed = kind.lent_rows.contains(event);
            // docs/adr/0111, D4: an entry of this event holds its frame's slot.
            let framed = c11_frame_held(model, event).is_some();
            let mut within = String::new();
            let alias = row_alias(event);
            let record = model
                .imported_type_scope
                .records
                .get(&alias)
                .ok_or_else(|| unmade(format!("the event {event} carries no record {alias}")))?;
            // docs/adr/0111, D7: a byte string an argument lends on is a view of
            // the frame's slot, which only an event that holds the slot holds.
            let lent_on: Vec<String> = rows_lent_on
                .get(event)
                .map(|fields| {
                    record
                        .fields
                        .iter()
                        .filter(|(id, _)| fields.contains(id))
                        .map(|(id, _)| id.clone())
                        .collect()
                })
                .unwrap_or_default();
            if !lent_on.is_empty() && !framed {
                return Err(unmade(format!(
                    "an argument lends on a byte string of the record {alias}, which holds no \
                     view of its frame's slot: a row's byte string is lent on where its link is \
                     pumped over an rx-pool, it hands the row's value on as the value that \
                     borrows, and the machine's own readers read typed data (docs/adr/0111, D7)"
                )));
            }
            let constant = crate::forge::payload_names::c11_event_constant(event);
            let value_member = crate::forge::payload_names::c11_value_member(&constant);
            let member = crate::forge::payload_names::c11_event_token(event).to_lowercase();
            let mut made = C11Made::default();
            for (id, ty) in &record.fields {
                let out = format!("_row->{id}");
                let field_of =
                    |why: String| unmade(format!("the field '{id}' of the record {alias}: {why}"));
                match id.as_str() {
                    // The handle of the instance, whose record is the runtime's
                    // index field for field.
                    LINK_FIELD => {
                        made.writes
                            .push_str(&maker.handle(&alias, ty, &out).map_err(unmade)?);
                    }
                    // docs/adr/0111, amendment of 2026-12-14: the listener the
                    // instance came in on.
                    LISTENER_FIELD => {
                        made.writes.push_str(
                            &maker
                                .listener(kind, &alias, ty, static_enums)
                                .map_err(unmade)?,
                        );
                    }
                    HEADER_FIELD => {
                        made.push(
                            maker
                                .made(ty, &out, "(*header)", 0, "    ")
                                .map_err(field_of)?,
                        );
                    }
                    _ => {
                        let input = format!(
                            "received->value.{value_member}->{}",
                            crate::letter_case::to_snake_case(id.clone())
                        );
                        made.push(match c11_lends(id, ty) {
                            Some(max) => {
                                if framed {
                                    within.push_str(&c11_within(&sm, &input, "    "));
                                }
                                c11_lent(&out, &input, max, "    ", viewed)
                            }
                            None => maker.made(ty, &out, &input, 0, "    ").map_err(field_of)?,
                        });
                    }
                }
            }
            texts |= made.texts;
            listened |= record.fields.iter().any(|(id, _)| id == LISTENER_FIELD);
            let lent = c11_lent_bytes(model, event);
            rows.push(C11CouplingRow {
                name: event.clone(),
                inbound: format!("{link_upper}_INBOUND_{constant}"),
                event: crate::forge::payload_names::c11_event_const(&sm, event),
                payload: crate::forge::payload_names::c11_payload_struct(&model.name, event),
                tag: crate::forge::payload_names::c11_payload_tag(&model.name, event),
                lend: crate::forge::payload_names::c11_row_lend(&sm, event),
                wire: crate::forge::payload_names::c11_payload_wire_fn(&sm, event),
                fits: format!("{sm}_row_fits_{member}"),
                make: format!("{sm}_row_make_{member}"),
                checks: made.checks,
                writes: made.writes,
                lent_max_len: c11_lent_max_len(&lent),
                lent,
                member,
                framed,
                within,
                lent_on,
            });
        }
        let refusal = match &kind.refused {
            Some(event) => {
                let (refusal, holds_text) =
                    maker.refusal(kind, event, static_enums).map_err(unmade)?;
                texts |= holds_text;
                Some(refusal)
            }
            None => None,
        };
        let lends_on = rows.iter().any(|row| !row.lent_on.is_empty());
        let frames = kind
            .frames_pool
            .as_deref()
            .filter(|_| rows.iter().any(|row| row.framed))
            .map(|pool| {
                let pool = crate::letter_case::to_snake_case(pool.to_string());
                C11CouplingFrames {
                    include: format!("#include \"{pool}_over.h\""),
                    inject: format!("{link}_inject_over_fn"),
                    pool,
                }
            });
        kinds.push(C11CouplingKind {
            alias: kind.alias.clone(),
            name: crate::member_spelling::to_c11_lower_ident(kind.alias.as_str().into()),
            capacity: kind.capacity,
            include: sibling(&kind.link).include_stmt,
            received: format!("{link}_received_t"),
            framer: sibling(&kind.framer).member_type,
            rows,
            refusal,
            blocks: kind.blocks,
            signal: kind
                .backpressure_event
                .as_deref()
                .map(|event| maker.signal(kind, event, static_enums))
                .transpose()
                .map_err(unmade)?,
            lends_on,
            frames,
            listened,
        });
    }
    let wire = crate::forge::payload_names::reads_event_wire(model);
    let traced = if wire {
        Vec::new()
    } else {
        // The events a step of the run trace says the data of: those the
        // document's model gives a type, of the events the machine names
        // (`trace_port_event_data`, c/microstep.jinja2).
        let said = crate::forge::held_kinds::events_with_data(model);
        kinds
            .iter()
            .flat_map(|kind| {
                let rows = kind
                    .rows
                    .iter()
                    .map(|row| (&row.name, &row.tag, &row.member, &row.wire));
                let refusal = kind
                    .refusal
                    .iter()
                    .map(|refusal| (&refusal.name, &refusal.tag, &refusal.member, &refusal.wire));
                let signal = kind
                    .signal
                    .iter()
                    .map(|signal| (&signal.name, &signal.tag, &signal.member, &signal.wire));
                rows.chain(refusal).chain(signal)
            })
            .filter(|(name, ..)| {
                model.events.contains(name.as_str()) && said.iter().any(|held| held == *name)
            })
            .map(|(_, tag, member, wire)| C11CouplingTraced {
                tag: tag.clone(),
                member: member.clone(),
                wire: wire.clone(),
            })
            .collect()
    };
    let kept = if wire {
        Vec::new()
    } else {
        kinds
            .iter()
            .flat_map(|kind| &kind.rows)
            .filter(|row| !row.lent.is_empty() && !row.framed)
            .map(|row| C11CouplingKept {
                tag: row.tag.clone(),
                member: row.member.clone(),
                lent: row.lent.clone(),
            })
            .collect()
    };
    let framed = kinds
        .iter()
        .flat_map(|kind| {
            kind.frames.iter().flat_map(move |frames| {
                kind.rows
                    .iter()
                    .filter(|row| row.framed)
                    .map(move |row| C11CouplingFramed {
                        tag: row.tag.clone(),
                        link: kind.name.clone(),
                        pool: frames.pool.clone(),
                    })
            })
        })
        .collect();
    let sm_name = sm.as_str();
    let lent_on = kinds
        .iter()
        .flat_map(|kind| {
            kind.frames.iter().flat_map(move |frames| {
                kind.rows.iter().flat_map(move |row| {
                    row.lent_on.iter().map(move |id| C11LentOn {
                        event: row.name.clone(),
                        alias: kind.alias.clone(),
                        link: kind.name.clone(),
                        pool: frames.pool.clone(),
                        payload: row.payload.clone(),
                        row: row.member.clone(),
                        id: id.clone(),
                        member: format!("{}_{id}", row.member),
                        function: c11_lent_on_fn(sm_name, &row.name, id),
                    })
                })
            })
        })
        .collect();
    Ok((!kinds.is_empty()).then_some(C11Coupling {
        kinds,
        texts,
        wire,
        traced,
        kept,
        framed,
        lent_on,
    }))
}

impl C11Maker<'_> {
    /// The statements that write the listener the instance came in on into the
    /// field `listener` of the record `alias`, of the type `ty` (docs/adr/0111,
    /// amendment of 2026-12-14), of `came_in_on`: the listener's position among
    /// those `kind` names counted from one, which is the machine's value of the
    /// listener of that name, one of `static_enums`, and zero for an instance
    /// the machine dialed, which a `listener` that is optional holds as absent.
    fn listener(
        &self,
        kind: &LinkKind,
        alias: &str,
        ty: &ValueType,
        static_enums: &[StaticEnumType],
    ) -> Result<String, String> {
        let held_as = listener_alias(&kind.alias);
        let held = static_enums
            .iter()
            .find(|held| held.alias == held_as)
            .ok_or_else(|| {
                format!(
                    "the record {alias} holds the listener an instance came in on, and the \
                     machine declares no type for {held_as}"
                )
            })?;
        let mut writes = String::new();
        let place = match ty {
            ValueType::Optional { .. } => {
                writes.push_str(&format!(
                    "    _row->{LISTENER_FIELD}.present = came_in_on != 0u;\n"
                ));
                format!("_row->{LISTENER_FIELD}.value")
            }
            _ => format!("_row->{LISTENER_FIELD}"),
        };
        writes.push_str("    switch (came_in_on) {\n");
        for (at, name) in kind.listeners.iter().enumerate() {
            writes.push_str(&format!(
                "    case {}u:\n        {place} = {};\n        break;\n",
                at + 1,
                variant_of(held, name)?
            ));
        }
        writes.push_str(
            "    default:\n        /* An instance the machine dialed, which came in on no \
             listener. */\n        break;\n    }\n",
        );
        Ok(writes)
    }

    /// The statements that write the handle `instance` into `out`, the field
    /// `link` of the record `alias`, whose type is `ty`: the record of the
    /// runtime's index, field for field.
    fn handle(&self, alias: &str, ty: &ValueType, out: &str) -> Result<String, String> {
        let ValueType::Record { alias: slot } = ty else {
            return Err(format!(
                "the field '{LINK_FIELD}' of the record {alias} is no record"
            ));
        };
        let slot = self
            .model
            .imported_type_scope
            .records
            .get(slot)
            .ok_or_else(|| format!("the record {slot} of a handle is not derived"))?;
        Ok(slot
            .fields
            .iter()
            .map(|(field, _)| format!("    {out}.{field} = instance.{field};\n"))
            .collect())
    }

    /// The refusals of `kind`, posted as `event`, as the C11 coupling makes
    /// their record, and whether a text of the framer's value is copied into
    /// it. The record's `path` and `reason` are values of the enums the
    /// machine declared for them, among `static_enums`: each path of the link
    /// is matched to the machine's value for it, each of the link's own two
    /// reasons to its, and a codec's refusal, the link's third reason, by its
    /// status, one outside the vocabulary the C runtime declares
    /// ([`CodecFailure::declared_on`]) being the enum's `other`. How many bytes were
    /// read is held to the 32 bits of the record's, and the framer's value is
    /// made where the link's refusal points at one.
    fn refusal(
        &self,
        kind: &LinkKind,
        event: &str,
        static_enums: &[StaticEnumType],
    ) -> Result<(C11CouplingRefusal, bool), String> {
        use crate::forge::payload_names::{
            c11_event_const, c11_event_token, c11_payload_struct, c11_payload_tag,
            c11_payload_wire_fn, c11_row_lend,
        };
        let (sm, model) = (self.sm, self.model);
        // A refusal is posted through `_post_refused_<link>`, which the rows of
        // a link imported under that very name would be posted through too.
        let ident = |alias: &str| crate::member_spelling::to_c11_lower_ident(alias.into());
        let name = ident(&kind.alias);
        if let Some(other) = model
            .link_kinds
            .iter()
            .find(|other| ident(&other.alias) == format!("refused_{name}"))
        {
            return Err(format!(
                "its refusals are posted through `_post_refused_{name}`, the name the rows of the \
                 link imported as '{}' are posted through",
                other.alias
            ));
        }
        let alias = row_alias(event);
        let record = model
            .imported_type_scope
            .records
            .get(&alias)
            .ok_or_else(|| format!("the event {event} carries no record {alias}"))?;
        refusal_fields_are_made(&alias, record)?;
        let spelling = crate::forge::composed_lowering::C11Composed::new(
            sm,
            static_enums
                .iter()
                .map(|held| (held.alias.clone(), held.ty.clone()))
                .collect(),
        );
        let RefusalEnums { path, reason } = refusal_enums(model, &alias, static_enums, &spelling)?;
        let field = |id: &str| {
            record
                .fields
                .iter()
                .find(|(held, _)| held == id)
                .map(|(_, ty)| ty)
        };
        let link = crate::letter_case::to_snake_case(kind.link.clone());
        let link_upper = link.to_uppercase();

        let mut writes = field(LINK_FIELD)
            .ok_or_else(|| format!("the record {alias} holds no `{LINK_FIELD}`"))
            .and_then(|ty| self.handle(&alias, ty, &format!("_row->{LINK_FIELD}")))?;
        if let Some(ty) = field(LISTENER_FIELD) {
            writes.push_str(&self.listener(kind, &alias, ty, static_enums)?);
        }

        // Where: each path of the link's own, the framer's first and a frame no
        // row holds for last, as the link's header numbers them.
        let paths = kind
            .refusal_codecs
            .iter()
            .map(|codec| {
                (
                    crate::letter_case::to_upper_snake_case(codec.clone()),
                    codec.as_str(),
                )
            })
            .chain(std::iter::once(("NO_ROW".to_string(), NO_ROW_VARIANT)));
        let mut checks = String::from("    switch (refusal->path) {\n");
        writes.push_str("    switch (refusal->path) {\n");
        for (constant, declared) in paths {
            let from = format!("{link_upper}_REFUSAL_PATH_{constant}");
            checks.push_str(&format!("    case {from}:\n"));
            writes.push_str(&format!(
                "    case {from}:\n        _row->{PATH_FIELD} = {};\n        break;\n",
                variant_of(path, declared)?
            ));
        }
        checks.push_str("        break;\n    default:\n        return false;\n    }\n");
        writes.push_str(
            "    default:\n        /* The path is one the link declares, which the record was \
             held to. */\n        break;\n    }\n",
        );

        // Why: the link's own two reasons, and a codec's refusal by its status.
        writes.push_str("    switch (refusal->reason) {\n");
        for (constant, declared) in [
            ("OVERSIZE", REASON_OVERSIZE),
            ("UNMATCHED", REASON_UNMATCHED),
        ] {
            writes.push_str(&format!(
                "    case {link_upper}_REFUSAL_REASON_{constant}:\n        _row->{REASON_FIELD} = \
                 {};\n        break;\n",
                variant_of(reason, declared)?
            ));
        }
        writes.push_str(
            "    default:\n        /* A codec's own refusal, which `status` names. */\n        \
             switch (refusal->status) {\n",
        );
        // A status the C runtime does not declare is no case of the switch
        // (`CodecFailure::declared_on`): `other` holds it.
        for failure in CodecFailure::ALL
            .into_iter()
            .filter(|failure| failure.declared_on(Language::C11))
        {
            writes.push_str(&format!(
                "        case {}:\n            _row->{REASON_FIELD} = {};\n            break;\n",
                failure.symbol(Language::C11),
                variant_of(reason, &failure.refusal_reason())?
            ));
        }
        writes.push_str(&format!(
            "        default:\n            _row->{REASON_FIELD} = {};\n            break;\n        \
             }}\n        break;\n    }}\n",
            variant_of(reason, REASON_OTHER)?
        ));

        // How far the frame was read, a `size_t` held to the record's 32 bits
        // by the function that compares a length of any width
        // (sce/c/forge/codec.h), and whether the instance closes: what the
        // link's refusal says where it has the member, a link whose stream
        // can lose where its frames start, and that it stays open for the
        // refusal of any other.
        let closes = if kind.refusal_closes {
            "refusal->closes"
        } else {
            "false"
        };
        writes.push_str(&format!(
            "    _row->{OFFSET_FIELD} = sce_forge_length_within_bound(refusal->offset, UINT32_MAX) \
             ? (uint32_t)refusal->offset : UINT32_MAX;\n    \
             _row->{CLOSES_FIELD} = {closes};\n"
        ));

        // The framer's value, where the framer read it: the link's refusal
        // points at it, or at nothing.
        let mut texts = false;
        match field(HEADER_FIELD) {
            None => {}
            Some(ValueType::Optional { elem }) => {
                let made = self.made(
                    elem,
                    &format!("_row->{HEADER_FIELD}.value"),
                    "(*refusal->header)",
                    0,
                    "        ",
                )?;
                if !made.checks.is_empty() {
                    checks.push_str(&format!(
                        "    if (refusal->header != NULL) {{\n{}    }}\n",
                        made.checks
                    ));
                }
                writes.push_str(&format!(
                    "    _row->{HEADER_FIELD}.present = refusal->header != NULL;\n    \
                     if (refusal->header != NULL) {{\n{}    }}\n",
                    made.writes
                ));
                texts = made.texts;
            }
            Some(other) => {
                return Err(format!(
                    "the field '{HEADER_FIELD}' of the record {alias} is of the type {other}, \
                     and a refusal holds its framer's value where the framer read it, an \
                     optional"
                ))
            }
        }

        let member = c11_event_token(event).to_lowercase();
        Ok((
            C11CouplingRefusal {
                name: event.to_string(),
                event: c11_event_const(sm, event),
                payload: c11_payload_struct(&model.name, event),
                tag: c11_payload_tag(&model.name, event),
                lend: c11_row_lend(sm, event),
                wire: c11_payload_wire_fn(sm, event),
                refusal: format!("{link}_refusal_t"),
                fits: format!("{sm}_refusal_fits_{member}"),
                make: format!("{sm}_refusal_make_{member}"),
                checks,
                writes,
                untold: UNTOLD_FIELD.to_string(),
                member,
            },
            texts,
        ))
    }

    /// The event `event` the link `kind` signals its backpressure by, as the
    /// C11 machine makes its record: the handle of the instance written into
    /// its `link`, the listener it came in on into its `listener` where the
    /// record holds one ([`Self::listener`]), and the count of the tally into
    /// its `lost`.
    fn signal(
        &self,
        kind: &LinkKind,
        event: &str,
        static_enums: &[StaticEnumType],
    ) -> Result<C11CouplingSignal, String> {
        use crate::forge::payload_names::{
            c11_event_const, c11_event_token, c11_payload_struct, c11_payload_tag,
            c11_payload_wire_fn,
        };
        let (sm, model) = (self.sm, self.model);
        let alias = row_alias(event);
        let record = model
            .imported_type_scope
            .records
            .get(&alias)
            .ok_or_else(|| format!("the event {event} carries no record {alias}"))?;
        signal_fields_are_made(&alias, record)?;
        let mut writes = record
            .fields
            .iter()
            .find(|(held, _)| held == LINK_FIELD)
            .ok_or_else(|| format!("the record {alias} holds no `{LINK_FIELD}`"))
            .and_then(|(_, ty)| self.handle(&alias, ty, &format!("_row->{LINK_FIELD}")))?;
        if let Some((_, ty)) = record
            .fields
            .iter()
            .find(|(held, _)| held == LISTENER_FIELD)
        {
            writes.push_str(&self.listener(kind, &alias, ty, static_enums)?);
        }
        Ok(C11CouplingSignal {
            name: event.to_string(),
            event: c11_event_const(sm, event),
            payload: c11_payload_struct(&model.name, event),
            member: c11_event_token(event).to_lowercase(),
            tag: c11_payload_tag(&model.name, event),
            wire: c11_payload_wire_fn(sm, event),
            writes,
            lost: LOST_FIELD.to_string(),
        })
    }

    /// What makes the machine's value of `ty` at `out` of the link's value at
    /// `input`, each statement written after `pad`: a number copied, a text
    /// and a byte string copied into the buffer of their bound, a record field
    /// by field, an optional one where it is present, and a list of records
    /// entry by entry. A text past its buffer or holding a NUL, a byte string
    /// past its buffer and a list past its bound are what the checks refuse by
    /// `return false;`; the writes write what the checks held and fail
    /// nowhere. `depth` numbers the index of each loop, so none hides its
    /// holder's.
    fn made(
        &self,
        ty: &ValueType,
        out: &str,
        input: &str,
        depth: usize,
        pad: &str,
    ) -> Result<C11Made, String> {
        let sm = self.sm;
        // A text of the bytes at `data` and the length `len`, held to the
        // buffer that ends it in a NUL and copied into it.
        let text = |into: &str, data: &str, len: &str, pad: &str| C11Made {
            checks: format!(
                "{pad}if (!{sm}_received_text_fits(sizeof({into}.data), {data}, {len})) {{\n\
                 {pad}    return false;\n{pad}}}\n"
            ),
            writes: format!("{pad}{sm}_received_text({into}.data, {data}, {len});\n"),
            texts: true,
        };
        let bytes = |into: &str, data: &str, len: &str, pad: &str| C11Made {
            checks: format!(
                "{pad}if ({len} > sizeof({into}.data)) {{\n{pad}    return false;\n{pad}}}\n"
            ),
            writes: format!("{pad}memcpy({into}.data, {data}, {len});\n{pad}{into}.len = {len};\n"),
            texts: false,
        };
        Ok(match ty {
            ValueType::Scalar(SceType::Enum(_)) => {
                return Err(
                    "it is of an enumeration, which a link's record view does not hold".into(),
                )
            }
            ValueType::Scalar(_) => C11Made {
                checks: String::new(),
                writes: format!("{pad}{out} = {input};\n"),
                texts: false,
            },
            // A codec holds a text and a byte string as the bytes of the field
            // and their count beside them (`<field>_len`).
            ValueType::Text { .. } | ValueType::Regexp { .. } => {
                text(out, input, &format!("(size_t){input}_len"), pad)
            }
            ValueType::Bytes { .. } => bytes(out, input, &format!("(size_t){input}_len"), pad),
            ValueType::Record { alias } => {
                let record = self
                    .model
                    .imported_type_scope
                    .records
                    .get(alias)
                    .ok_or_else(|| format!("it names the record {alias}, which is not derived"))?;
                let mut made = C11Made::default();
                for (id, field) in &record.fields {
                    made.push(self.made(
                        field,
                        &format!("{out}.{id}"),
                        &format!("{input}.{}", crate::letter_case::to_snake_case(id.clone())),
                        depth,
                        pad,
                    )?);
                }
                made
            }
            // A codec holds a value a flag gates in the optional value of
            // `sce/c/forge/optional.h`, a text and a byte string in the buffer of
            // their bound with its count (`data`, `len`).
            ValueType::Optional { elem } => {
                let inner = format!("{pad}    ");
                let present = match &**elem {
                    ValueType::Scalar(scalar) if !matches!(scalar, SceType::Enum(_)) => C11Made {
                        checks: String::new(),
                        writes: format!("{inner}{out}.value = {input}.value;\n"),
                        texts: false,
                    },
                    ValueType::Text { .. } | ValueType::Regexp { .. } => text(
                        &format!("{out}.value"),
                        &format!("(const char *){input}.value.data"),
                        &format!("{input}.value.len"),
                        &inner,
                    ),
                    ValueType::Bytes { .. } => bytes(
                        &format!("{out}.value"),
                        &format!("{input}.value.data"),
                        &format!("{input}.value.len"),
                        &inner,
                    ),
                    other => {
                        return Err(format!(
                            "it is an optional value of the type {other}, which the C11 coupling \
                             does not make yet"
                        ))
                    }
                };
                // A value that is absent is held by every bound.
                let checks = if present.checks.is_empty() {
                    String::new()
                } else {
                    format!("{pad}if ({input}.present) {{\n{}{pad}}}\n", present.checks)
                };
                C11Made {
                    checks,
                    writes: format!(
                        "{pad}{out}.present = {input}.present;\n{pad}if ({input}.present) {{\n\
                         {}{pad}}}\n",
                        present.writes
                    ),
                    texts: present.texts,
                }
            }
            // A codec holds a list as its entries and their count beside them
            // (`<field>_len`), the machine as its count and its entries
            // (`len`, `data`).
            ValueType::List { elem, .. } => {
                if !matches!(**elem, ValueType::Record { .. }) {
                    return Err(format!(
                        "it is a list of the type {elem}, which a link's record view does not hold"
                    ));
                }
                let at = format!("sce_at{depth}");
                let entry = self.made(
                    elem,
                    &format!("{out}.data[{at}]"),
                    &format!("{input}[{at}]"),
                    depth + 1,
                    &format!("{pad}    "),
                )?;
                let each =
                    format!("{pad}for (size_t {at} = 0u; {at} < (size_t){input}_len; ++{at}) {{\n");
                let mut checks = format!(
                    "{pad}if ((size_t){input}_len > sizeof({out}.data) / sizeof({out}.data[0])) {{\n\
                     {pad}    return false;\n{pad}}}\n"
                );
                // The entries are walked only where one of them has a bound.
                if !entry.checks.is_empty() {
                    checks.push_str(&format!("{each}{}{pad}}}\n", entry.checks));
                }
                C11Made {
                    checks,
                    writes: format!(
                        "{pad}{out}.len = (size_t){input}_len;\n{each}{}{pad}}}\n",
                        entry.writes
                    ),
                    texts: entry.texts,
                }
            }
            other => {
                return Err(format!(
                    "it is of the type {other}, which a link's record view does not hold"
                ))
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::{
        c11_frame_held, c11_lends, c11_lent, c11_lent_max_len, c11_within, frame_view, framed_made,
        heap_copy, heap_read, lent_made, lent_member, made, refusal_fields_are_made, row_alias,
        rust_frame_held, rust_frame_views, rust_heap_copies, rust_heap_reads, rust_row_held,
        signal_fields_are_made, C11LentBytes, C11Maker, LentMember, LinkKind, RustCarrier,
        RustComposed, SCXMLModel, SceType, ValueType, CLOSES_FIELD, HEADER_FIELD, LINK_FIELD,
        LOST_FIELD, OFFSET_FIELD, UNTOLD_FIELD,
    };
    use crate::forge::value_type::{Bound, ScopedRecord};

    /// A machine that imports one link as `g`, whose rows raise `g.message`, a
    /// record of an address and a body of at most 64 bytes, and `g.keepalive`,
    /// a record of a number. `pool` is the pool the link is pumped over, and
    /// `lent` the events whose value the link hands on as the one that borrows.
    fn gathering(pool: Option<&str>, lent: &[&str]) -> SCXMLModel {
        let record = |fields: &[(&str, ValueType)]| ScopedRecord {
            fields: fields
                .iter()
                .map(|(id, ty)| (id.to_string(), ty.clone()))
                .collect(),
            ..ScopedRecord::default()
        };
        let mut model = SCXMLModel::default();
        model.link_kinds.push(LinkKind {
            alias: "g".to_string(),
            rows: vec!["g.message".to_string(), "g.keepalive".to_string()],
            lent_rows: lent.iter().map(|event| (*event).to_string()).collect(),
            frames_pool: pool.map(str::to_string),
            ..LinkKind::default()
        });
        model.imported_type_scope.records.insert(
            row_alias("g.message"),
            record(&[
                ("address", ValueType::Scalar(SceType::Uint16)),
                ("body", ValueType::Bytes { max: Bound::of(64) }),
            ]),
        );
        model.imported_type_scope.records.insert(
            row_alias("g.keepalive"),
            record(&[("seq", ValueType::Scalar(SceType::Uint16))]),
        );
        model
    }

    /// docs/adr/0111, D4, amendments of 2026-12-08: an entry of a row's event
    /// holds its frame's slot where the link is pumped over a pool, hands the
    /// event's value on as the one that borrows, the record lends a byte
    /// string, and the machine's own readers read typed data. Red if a row of
    /// a link with no pool, a row whose value owns its bytes, a row whose
    /// record lends nothing or a machine that reads the text of every event is
    /// said to hold a slot: its entry would keep a view of bytes it holds no
    /// slot for, or a slot it reads nothing of.
    #[test]
    fn an_entry_holds_its_frame_s_slot_where_its_record_views_the_frame_in_a_pool() {
        let held = gathering(Some("rx_pool"), &["g.message"]);
        assert_eq!(
            c11_frame_held(&held, "g.message").map(|kind| kind.alias.as_str()),
            Some("g"),
            "the message's body is a view of the frame in the pool's slot"
        );
        assert!(
            c11_frame_held(&held, "g.keepalive").is_none(),
            "a record that lends nothing views nothing of the slot"
        );
        assert!(
            c11_frame_held(&held, "g.unraised").is_none(),
            "an event no row raises holds nothing"
        );
        assert!(
            c11_frame_held(&gathering(None, &["g.message"]), "g.message").is_none(),
            "a link that receives into no pool has no slot to hold"
        );
        assert!(
            c11_frame_held(&gathering(Some("rx_pool"), &[]), "g.message").is_none(),
            "a value that owns its bytes is the delivery's copy, not the slot"
        );
        let mut wire = gathering(Some("rx_pool"), &["g.message"]);
        wire.needs_script_engine = true;
        assert!(
            c11_frame_held(&wire, "g.message").is_none(),
            "a machine that reads the text of every event is posted the text"
        );
    }

    /// docs/adr/0111, amendment of 2026-12-08, "The views are held to the
    /// slot": the statement a post holds one byte string of the link's value
    /// to the span of its frame's slot by. Red if it reads the value's bytes
    /// by another spelling than the view's, or answers anything but false for
    /// bytes that lie elsewhere.
    #[test]
    fn a_post_holds_a_view_to_the_span_of_its_frame_s_slot() {
        assert_eq!(
            c11_within("m", "received->value.ev_g_message->body", "    "),
            "    if (!m_link_lies_in(slot.ptr, slot.len, received->value.ev_g_message->body.data, \
             received->value.ev_g_message->body.len)) {\n        return false;\n    }\n"
        );
    }

    /// docs/adr/0111, amendment of 2026-12-09, "Which link holds": the event a
    /// Rust post makes of a row holds its frame's slot where the link is
    /// pumped over a pool that is `shared`, the row's record holds a text or a
    /// byte string, and the machine's own readers read typed data. Red if a
    /// row of an `owner`'s pool is said to hold (its record would name a pool
    /// that is not `Sync`, and no inbox would take it), or a row of no pool,
    /// a row whose record views nothing, an event no row raises, or a row of
    /// a machine that is posted the text of every event.
    #[test]
    fn a_rust_event_holds_its_frame_s_slot_where_the_pool_is_shared_and_its_record_views() {
        let shared = |pool: Option<&str>| {
            let mut model = gathering(pool, &[]);
            model.link_kinds[0].frames_shared = pool.is_some();
            model
        };
        let held = shared(Some("rx_pool"));
        assert_eq!(
            rust_frame_held(&held, "M", "g.message").map(|kind| kind.alias.as_str()),
            Some("g"),
            "the message's body is a view of the frame in the shared pool's slot"
        );
        assert!(
            rust_frame_held(&held, "M", "g.keepalive").is_none(),
            "a record of numbers views nothing of the slot"
        );
        assert!(
            rust_frame_held(&held, "M", "g.unraised").is_none(),
            "an event no row raises holds nothing"
        );
        assert!(
            rust_frame_held(&gathering(Some("rx_pool"), &[]), "M", "g.message").is_none(),
            "no value that names an owner's pool crosses to the thread that drives"
        );
        assert!(
            rust_frame_held(&shared(None), "M", "g.message").is_none(),
            "a link that receives into no pool has no slot to hold"
        );
        let mut wire = shared(Some("rx_pool"));
        wire.needs_script_engine = true;
        assert!(
            rust_frame_held(&wire, "M", "g.message").is_none(),
            "a machine that reads the text of every event is posted the text"
        );

        // The members the record holds as views, each with its type.
        assert_eq!(
            rust_frame_views(&held, "M", "g.message")
                .into_iter()
                .collect::<Vec<_>>(),
            [(
                "body".to_string(),
                "::sce_rust_runtime::portable::FrameBytes".to_string()
            )],
            "the body alone: the address is the number it is"
        );
        assert!(rust_frame_views(&held, "M", "g.keepalive").is_empty());
        assert!(
            rust_frame_views(&gathering(Some("rx_pool"), &[]), "M", "g.message").is_empty(),
            "a record that is posted owned holds no view"
        );
    }

    /// docs/adr/0111, amendment of 2026-12-09, "A copy holds the bytes it
    /// has": a post of a row that holds no slot of its frame, of a link that
    /// receives into no pool or into an `owner`'s, copies each text and byte
    /// string of the record onto the heap, so the record, and the machine's
    /// payload of every event, is a few words whatever the row's bound; a row
    /// whose post views its frame keeps its views. Red if a copied row's
    /// record holds its bytes at the bound in place (every entry and every
    /// event of the machine would be the size of its largest row), if a row
    /// whose post views its frame is said to copy, if a record of numbers is
    /// said to hold anything on the heap, or if a machine whose door lifts the
    /// record out of the text of every event holds it at the bound in place or
    /// lifts it into an array of the bound rather than onto the heap.
    #[test]
    fn a_rust_post_that_holds_no_slot_copies_a_row_s_bytes_onto_the_heap() {
        const HEAP_BODY: &str =
            "::sce_rust_runtime::portable::SceBytes<64, ::sce_rust_runtime::portable::Heap>";
        let copied = gathering(None, &[]);
        assert_eq!(
            rust_heap_copies(&copied, "M", "g.message")
                .into_iter()
                .collect::<Vec<_>>(),
            [("body".to_string(), HEAP_BODY.to_string())],
            "the body alone: the address is the number it is"
        );
        assert!(
            rust_heap_copies(&copied, "M", "g.keepalive").is_empty(),
            "a record of numbers holds nothing on the heap"
        );
        assert!(
            rust_heap_copies(&copied, "M", "g.unraised").is_empty(),
            "an event no row raises is no row's copy"
        );
        assert_eq!(
            rust_heap_copies(&gathering(Some("rx_pool"), &[]), "M", "g.message")
                .into_iter()
                .collect::<Vec<_>>(),
            [("body".to_string(), HEAP_BODY.to_string())],
            "an owner's pool lends its slot to no inbox, so the post copies"
        );

        let mut shared = gathering(Some("rx_pool"), &[]);
        shared.link_kinds[0].frames_shared = true;
        assert!(
            rust_heap_copies(&shared, "M", "g.message").is_empty(),
            "a post that holds its frame's slot copies nothing"
        );
        assert_eq!(
            rust_row_held(&shared, "M", "g.message")
                .into_iter()
                .collect::<Vec<_>>(),
            [(
                "body".to_string(),
                "::sce_rust_runtime::portable::FrameBytes".to_string()
            )],
            "the record of a post that holds its slot views the frame"
        );
        assert_eq!(
            rust_row_held(&copied, "M", "g.message")
                .into_iter()
                .collect::<Vec<_>>(),
            [("body".to_string(), HEAP_BODY.to_string())],
            "the record of a post that copies holds the copy on the heap"
        );

        let mut wire = gathering(None, &[]);
        wire.needs_script_engine = true;
        assert_eq!(
            rust_row_held(&wire, "M", "g.message")
                .into_iter()
                .collect::<Vec<_>>(),
            [("body".to_string(), HEAP_BODY.to_string())],
            "a machine that lifts the record out of text holds the copy on the heap"
        );
        let spelling = RustComposed {
            machine: "M",
            carrier: RustCarrier::Json,
        };
        assert_eq!(
            rust_heap_reads(&wire, "M", "g.message", &spelling)
                .into_iter()
                .collect::<Vec<_>>(),
            [(
                "body".to_string(),
                "v.bytes::<64, ::sce_rust_runtime::portable::Heap>()".to_string()
            )],
            "its lift reads the body out of the text onto the heap"
        );
        assert!(
            rust_heap_reads(&wire, "M", "g.keepalive", &spelling).is_empty(),
            "a number is read as the machine holds it"
        );
        let mut scripted = gathering(Some("rx_pool"), &[]);
        scripted.link_kinds[0].frames_shared = true;
        scripted.needs_script_engine = true;
        assert_eq!(
            rust_row_held(&scripted, "M", "g.message")
                .into_iter()
                .collect::<Vec<_>>(),
            [("body".to_string(), HEAP_BODY.to_string())],
            "a machine that reads text views no frame, so it copies even a shared pool's row"
        );
    }

    /// docs/adr/0111, amendment of 2026-12-09, "A copy holds the bytes it
    /// has": the reader a member held on the heap is lifted by out of a JSON
    /// value. A text and a byte string, present or optional, are read by the
    /// runtime's reader of their bound into the heap; a number is read as the
    /// machine holds it. Red if a lift reads into the machine's storage, which
    /// is an array of the bound in a machine that keeps its storage in place.
    #[test]
    fn a_member_held_on_the_heap_is_lifted_onto_the_heap() {
        let spelling = RustComposed {
            machine: "M",
            carrier: RustCarrier::Json,
        };
        let optional = |elem: ValueType| ValueType::Optional {
            elem: Box::new(elem),
        };
        assert_eq!(
            heap_read(&ValueType::Text { max: Bound::of(8) }, "v", &spelling).as_deref(),
            Some("v.text::<8, ::sce_rust_runtime::portable::Heap>()")
        );
        assert_eq!(
            heap_read(
                &ValueType::Bytes {
                    max: Bound::of(262140)
                },
                "v",
                &spelling
            )
            .as_deref(),
            Some("v.bytes::<262140, ::sce_rust_runtime::portable::Heap>()")
        );
        assert_eq!(
            heap_read(
                &optional(ValueType::Bytes { max: Bound::of(4) }),
                "v",
                &spelling
            )
            .as_deref(),
            Some("v.optional(|v| v.bytes::<4, ::sce_rust_runtime::portable::Heap>())")
        );
        assert_eq!(
            heap_read(&ValueType::Scalar(SceType::Uint16), "v", &spelling),
            None
        );
    }

    /// docs/adr/0111, amendment of 2026-12-09, "A copy holds the bytes it
    /// has": the type a record holds a copied member in. A text and a byte
    /// string, present or optional, are the portable type of their bound on
    /// the heap; a number is the value it is. Red if a copy names the storage
    /// in place, or the bound of another member.
    #[test]
    fn a_copied_text_and_byte_string_are_held_on_the_heap_at_their_bound() {
        let optional = |elem: ValueType| ValueType::Optional {
            elem: Box::new(elem),
        };
        assert_eq!(
            heap_copy(&ValueType::Text { max: Bound::of(8) }).as_deref(),
            Some("::sce_rust_runtime::portable::SceString<8, ::sce_rust_runtime::portable::Heap>")
        );
        assert_eq!(
            heap_copy(&ValueType::Bytes {
                max: Bound::of(262140)
            })
            .as_deref(),
            Some(
                "::sce_rust_runtime::portable::SceBytes<262140, \
                 ::sce_rust_runtime::portable::Heap>"
            )
        );
        assert_eq!(
            heap_copy(&optional(ValueType::Text { max: Bound::of(4) })).as_deref(),
            Some(
                "::core::option::Option<::sce_rust_runtime::portable::SceString<4, \
                 ::sce_rust_runtime::portable::Heap>>"
            )
        );
        assert_eq!(
            heap_copy(&optional(ValueType::Bytes { max: Bound::of(4) })).as_deref(),
            Some(
                "::core::option::Option<::sce_rust_runtime::portable::SceBytes<4, \
                 ::sce_rust_runtime::portable::Heap>>"
            )
        );
        assert_eq!(heap_copy(&ValueType::Scalar(SceType::Uint16)), None);
        assert_eq!(
            heap_copy(&optional(ValueType::Scalar(SceType::Uint16))),
            None
        );
    }

    /// docs/adr/0111, amendment of 2026-12-09, "A view holds": the type a
    /// record holds a member in where the member is a view of the frame, and
    /// the expression a post makes it by. A text and a byte string, present or
    /// optional, are views made of the hold of the frame's slot, each failing
    /// by `?` where its slice does not lie in the slot; a number is the value
    /// the borrowed form makes. Red if a view is made of a copy, if an absent
    /// optional takes a hold, or if a number is held as a view.
    #[test]
    fn a_text_and_a_byte_string_of_a_held_frame_are_views_made_of_its_hold() {
        let text = ValueType::Text { max: Bound::of(8) };
        let bytes = ValueType::Bytes { max: Bound::of(8) };
        let optional = |elem: &ValueType| ValueType::Optional {
            elem: Box::new(elem.clone()),
        };
        let number = ValueType::Scalar(SceType::Uint16);
        assert_eq!(
            frame_view(&text).as_deref(),
            Some("::sce_rust_runtime::portable::FrameText")
        );
        assert_eq!(
            frame_view(&bytes).as_deref(),
            Some("::sce_rust_runtime::portable::FrameBytes")
        );
        assert_eq!(
            frame_view(&optional(&text)).as_deref(),
            Some("::core::option::Option<::sce_rust_runtime::portable::FrameText>")
        );
        assert_eq!(
            frame_view(&optional(&bytes)).as_deref(),
            Some("::core::option::Option<::sce_rust_runtime::portable::FrameBytes>")
        );
        assert_eq!(frame_view(&number), None);
        assert_eq!(frame_view(&optional(&number)), None);

        let made = |ty: &ValueType| {
            framed_made(ty, "value.f", &SCXMLModel::default(), &spelling())
                .unwrap_or_else(|why| panic!("{ty} is made: {why}"))
        };
        assert_eq!(made(&text), "frame.text_of(&value.f[..])?");
        assert_eq!(made(&bytes), "frame.bytes_of(&value.f[..])?");
        assert_eq!(
            made(&optional(&bytes)),
            "match value.f.as_option() { ::core::option::Option::Some(sce_present0) => \
             ::core::option::Option::Some(frame.bytes_of(&sce_present0[..])?), \
             ::core::option::Option::None => ::core::option::Option::None }"
        );
        assert_eq!(
            made(&optional(&text)),
            "match value.f.as_option() { ::core::option::Option::Some(sce_present0) => \
             ::core::option::Option::Some(frame.text_of(&sce_present0[..])?), \
             ::core::option::Option::None => ::core::option::Option::None }"
        );
        assert_eq!(
            made(&number),
            lent_made(&number, "value.f", &SCXMLModel::default(), &spelling())
                .expect("a number is made"),
            "a value that is no view is made as the borrowed form makes it"
        );
    }

    /// docs/adr/0111, D2: the record of the event a link signals its
    /// backpressure by is held to what a machine writes of it, the handle and
    /// a `uint32` count. Red if a record without the count, with a count of
    /// another width, or with a field no machine makes is taken.
    #[test]
    fn a_signal_s_record_is_held_to_what_a_machine_writes_of_it() {
        let record = |fields: &[(&str, ValueType)]| ScopedRecord {
            fields: fields
                .iter()
                .map(|(id, ty)| (id.to_string(), ty.clone()))
                .collect(),
            ..ScopedRecord::default()
        };
        let handle = ValueType::Record {
            alias: "slot_index".to_string(),
        };
        let count = ValueType::Scalar(SceType::Uint32);
        let standard = [(LINK_FIELD, handle), (LOST_FIELD, count.clone())];
        assert_eq!(signal_fields_are_made("S", &record(&standard)), Ok(()));

        let without = signal_fields_are_made("S", &record(&standard[..1]))
            .expect_err("a record without the count is refused");
        assert!(
            without.contains("the record S holds no `lost`"),
            "{without}"
        );
        let narrow = signal_fields_are_made(
            "S",
            &record(&[(LOST_FIELD, ValueType::Scalar(SceType::Uint16))]),
        )
        .expect_err("a count of another width is refused");
        assert!(
            narrow.contains("the field 'lost' of the record S is of the type"),
            "{narrow}"
        );
        let mut spare = standard.to_vec();
        spare.push(("spare", count));
        let extra = signal_fields_are_made("S", &record(&spare))
            .expect_err("a field no machine makes is refused");
        assert!(
            extra.contains("the field 'spare' of the record S is none a machine makes"),
            "{extra}"
        );
    }

    /// docs/adr/0111, D2: the fields of a refusal's record a coupling writes,
    /// each held to the type it writes it in, the count of its latch among
    /// them. Red if a record without the count, with a count of another
    /// width, or with a field no coupling makes is taken.
    #[test]
    fn a_refusal_s_record_is_held_to_what_a_coupling_writes_of_it() {
        let record = |fields: &[(&str, ValueType)]| ScopedRecord {
            fields: fields
                .iter()
                .map(|(id, ty)| (id.to_string(), ty.clone()))
                .collect(),
            ..ScopedRecord::default()
        };
        let count = ValueType::Scalar(SceType::Uint32);
        let closes = ValueType::Scalar(SceType::Bool);
        let standard = [
            (OFFSET_FIELD, count.clone()),
            (CLOSES_FIELD, closes.clone()),
            (UNTOLD_FIELD, count.clone()),
        ];
        assert_eq!(refusal_fields_are_made("R", &record(&standard)), Ok(()));

        let without = refusal_fields_are_made("R", &record(&standard[..2]))
            .expect_err("a record without the latch's count is refused");
        assert!(
            without.contains("the record R holds no `untold`"),
            "{without}"
        );
        let narrow = refusal_fields_are_made(
            "R",
            &record(&[
                (OFFSET_FIELD, count.clone()),
                (CLOSES_FIELD, closes),
                (UNTOLD_FIELD, ValueType::Scalar(SceType::Uint16)),
            ]),
        )
        .expect_err("a count of another width is refused");
        assert!(
            narrow.contains("the field 'untold' of the record R is of the type"),
            "{narrow}"
        );
        let mut spare = standard.to_vec();
        spare.push(("spare", count));
        let extra = refusal_fields_are_made("R", &record(&spare))
            .expect_err("a field no coupling makes is refused");
        assert!(
            extra.contains("the field 'spare' of the record R is none a coupling makes"),
            "{extra}"
        );
    }

    /// The expression that makes the machine's value of `ty` of the link's
    /// value at `value.f`, and whether it fails.
    fn spelled(ty: &ValueType) -> (String, bool) {
        let spelling = RustComposed {
            machine: "M",
            carrier: RustCarrier::Json,
        };
        let made = made(ty, "value.f", false, 0, &SCXMLModel::default(), &spelling)
            .unwrap_or_else(|why| panic!("the value is made: {why}"));
        (made.text, made.fallible)
    }

    fn text() -> ValueType {
        ValueType::Text { max: Bound::of(8) }
    }

    #[test]
    fn a_number_is_copied_and_never_fails() {
        assert_eq!(
            spelled(&ValueType::Scalar(SceType::Uint16)),
            ("value.f".to_string(), false)
        );
    }

    #[test]
    fn an_optional_number_is_copied_out_of_its_presence() {
        let optional = ValueType::Optional {
            elem: Box::new(ValueType::Scalar(SceType::Uint16)),
        };
        assert_eq!(
            spelled(&optional),
            ("value.f.as_option().copied()".to_string(), false)
        );
    }

    #[test]
    fn a_text_is_copied_into_the_record_s_own_and_may_fail() {
        assert_eq!(
            spelled(&text()),
            (
                "::sce_rust_runtime::portable::SceString::from_text(&value.f[..]).ok()?"
                    .to_string(),
                true
            )
        );
        let bytes = ValueType::Bytes { max: Bound::of(8) };
        assert_eq!(
            spelled(&bytes),
            (
                "::sce_rust_runtime::portable::BoundedList::from_slice(&value.f[..]).ok()?"
                    .to_string(),
                true
            )
        );
    }

    #[test]
    fn an_optional_text_is_matched_since_a_closure_cannot_fail_by_its_holder() {
        let (made, fallible) = spelled(&ValueType::Optional {
            elem: Box::new(text()),
        });
        assert!(made.starts_with("match value.f.as_option() {"), "{made}");
        assert!(
            made.contains("SceString::from_text(&sce_present0[..]).ok()?"),
            "{made}"
        );
        assert!(fallible, "a text that may not fit fails its holder");
    }

    #[test]
    fn a_list_is_pushed_entry_by_entry_and_may_fail() {
        let list = ValueType::List {
            elem: Box::new(ValueType::Scalar(SceType::Uint8)),
            max: Bound::of(4),
        };
        assert_eq!(
            spelled(&list),
            (
                "{ let mut sce_list0 = ::sce_rust_runtime::portable::BoundedList::new(); for \
                 sce_entry0 in value.f.list_iter() { sce_list0.push(*sce_entry0).ok()?; } \
                 sce_list0 }"
                    .to_string(),
                true
            )
        );
    }

    #[test]
    fn a_type_no_record_view_holds_is_refused() {
        let spelling = RustComposed {
            machine: "M",
            carrier: RustCarrier::Json,
        };
        let union = ValueType::Union {
            alias: "shape".to_string(),
        };
        let refused = match made(
            &union,
            "value.f",
            false,
            0,
            &SCXMLModel::default(),
            &spelling,
        ) {
            Ok(made) => panic!("a union is made: {}", made.text),
            Err(why) => why,
        };
        assert!(
            refused.contains("which a link's record view does not hold"),
            "{refused}"
        );
    }

    fn spelling() -> RustComposed<'static> {
        RustComposed {
            machine: "M",
            carrier: RustCarrier::Json,
        }
    }

    #[test]
    fn a_lent_text_and_byte_string_are_the_codec_s_slices_and_never_copied() {
        let lent = |ty: &ValueType| {
            lent_made(ty, "value.f", &SCXMLModel::default(), &spelling())
                .unwrap_or_else(|why| panic!("the member is made: {why}"))
        };
        assert_eq!(lent(&text()), "&value.f[..]");
        assert_eq!(
            lent(&ValueType::Bytes { max: Bound::of(4) }),
            "&value.f[..]"
        );
        assert_eq!(
            lent(&ValueType::Optional {
                elem: Box::new(text())
            }),
            "value.f.as_option().map(|sce_present0| &sce_present0[..])"
        );
        assert_eq!(lent(&ValueType::Scalar(SceType::Uint8)), "value.f");
    }

    #[test]
    fn a_list_has_no_borrowed_form_yet() {
        let list = ValueType::List {
            elem: Box::new(ValueType::Scalar(SceType::Uint8)),
            max: Bound::of(4),
        };
        let refused = lent_made(&list, "value.f", &SCXMLModel::default(), &spelling())
            .expect_err("a list is copied, which the borrowed form does not do");
        assert!(
            refused.contains("which the borrowed form of a row's record does not hold yet"),
            "{refused}"
        );
        let refused = lent_member("f", &list, false, &SCXMLModel::default(), &spelling())
            .expect_err("the form holds no list");
        assert!(
            refused.starts_with("the field 'f' is of the type"),
            "{refused}"
        );
    }

    #[test]
    fn the_borrowed_form_borrows_a_text_for_the_turn_and_copies_a_number() {
        let member = |ty: &ValueType| {
            lent_member("f", ty, false, &SCXMLModel::default(), &spelling())
                .unwrap_or_else(|why| panic!("the member is held: {why}"))
        };
        assert_eq!(
            member(&text()),
            LentMember {
                id: "f".to_string(),
                ty: "&'e str".to_string(),
                read: "&self.f".to_string(),
            }
        );
        assert_eq!(
            member(&ValueType::Optional {
                elem: Box::new(ValueType::Bytes { max: Bound::of(4) })
            }),
            LentMember {
                id: "f".to_string(),
                ty: "::core::option::Option<&'e [u8]>".to_string(),
                read: "self.f.as_deref()".to_string(),
            }
        );
        assert_eq!(
            member(&ValueType::Scalar(SceType::Uint16)),
            LentMember {
                id: "f".to_string(),
                ty: "u16".to_string(),
                read: "self.f".to_string(),
            }
        );
    }

    /// docs/adr/0111, D7: a byte string an argument lends on is read as the view
    /// that holds the frame's slot, borrowed for the turn, and nothing else is
    /// lent on. Red if the form reads it as the slice, which no host can keep.
    #[test]
    fn a_byte_string_lent_on_is_the_view_that_holds_its_slot() {
        let lent = lent_member(
            "f",
            &ValueType::Bytes { max: Bound::of(4) },
            true,
            &SCXMLModel::default(),
            &spelling(),
        )
        .unwrap_or_else(|why| panic!("a byte string is lent on: {why}"));
        assert_eq!(
            lent,
            LentMember {
                id: "f".to_string(),
                ty: "&'e ::sce_rust_runtime::portable::FrameBytes".to_string(),
                read: "&self.f".to_string(),
            }
        );
        let refused = lent_member("f", &text(), true, &SCXMLModel::default(), &spelling())
            .expect_err("a text is not lent on");
        assert!(
            refused.contains("only a byte string is lent on"),
            "{refused}"
        );
    }

    /// The checks and the writes a C11 coupling makes the machine's value of
    /// `ty` at `_row->f` with, of the link's value at `value->f`, for a machine
    /// `m` whose records are `model`'s.
    fn c11_in(model: &SCXMLModel, ty: &ValueType) -> (String, String) {
        let maker = C11Maker { sm: "m", model };
        let made = maker
            .made(ty, "_row->f", "value->f", 0, "    ")
            .unwrap_or_else(|why| panic!("the value is made: {why}"));
        (made.checks, made.writes)
    }

    fn c11(ty: &ValueType) -> (String, String) {
        c11_in(&SCXMLModel::default(), ty)
    }

    #[test]
    fn a_c11_number_is_written_and_held_to_no_bound() {
        assert_eq!(
            c11(&ValueType::Scalar(SceType::Uint16)),
            (String::new(), "    _row->f = value->f;\n".to_string())
        );
        let optional = ValueType::Optional {
            elem: Box::new(ValueType::Scalar(SceType::Uint16)),
        };
        assert_eq!(
            c11(&optional),
            (
                String::new(),
                "    _row->f.present = value->f.present;\n    if (value->f.present) {\n        \
                 _row->f.value = value->f.value;\n    }\n"
                    .to_string()
            )
        );
    }

    /// docs/adr/0111, D2, as amended 2026-12-08: a byte string a row's record
    /// holds as a field of its own is lent, the record's view aimed at the
    /// bytes the pump decoded once their count was held to the bound of the
    /// field's type; the handle, the framer's value and a byte string inside
    /// an optional value are made as their holder is. Red if the bound is
    /// read off the view (`sizeof`), if a byte is copied, or if a field the
    /// record holds in a buffer is spelled as a view.
    #[test]
    fn a_c11_byte_string_of_a_row_s_own_is_lent_and_copied_nowhere() {
        let bytes = ValueType::Bytes { max: Bound::of(8) };
        assert_eq!(c11_lends("tag", &bytes), Some(8));
        assert_eq!(c11_lends("tag", &text()), None);
        assert_eq!(
            c11_lends(
                "tag",
                &ValueType::Optional {
                    elem: Box::new(bytes.clone()),
                }
            ),
            None
        );
        assert_eq!(c11_lends(LINK_FIELD, &bytes), None);
        assert_eq!(c11_lends(HEADER_FIELD, &bytes), None);
        let lent = c11_lent("_row->f", "value->f", 8, "    ", false);
        assert_eq!(
            lent.checks,
            "    if ((size_t)value->f_len > 8u) {\n        return false;\n    }\n"
        );
        assert_eq!(
            lent.writes,
            "    _row->f.data = value->f;\n    _row->f.len = (size_t)value->f_len;\n"
        );
        assert!(
            !lent.texts,
            "a lent byte string asks for no helper of a text"
        );
    }

    /// docs/adr/0111, amendment of 2026-12-08, "a C11 decode lends the byte
    /// string it reads": where the link hands on the value that borrows, the
    /// field is a view already, and the record's view is aimed where it points
    /// once its count was held to the bound. Red if the view is read as an
    /// array beside its count (`value->f_len`, which that value has none of),
    /// or if the bound is not held.
    #[test]
    fn a_c11_byte_string_the_link_s_value_views_is_aimed_where_that_view_points() {
        let lent = c11_lent("_row->f", "value->f", 8, "    ", true);
        assert_eq!(
            lent.checks,
            "    if (value->f.len > 8u) {\n        return false;\n    }\n"
        );
        assert_eq!(
            lent.writes,
            "    _row->f.data = value->f.data;\n    _row->f.len = value->f.len;\n"
        );
        assert!(
            !lent.texts,
            "a lent byte string asks for no helper of a text"
        );
    }

    /// docs/adr/0086, section 8, item 8: an entry keeps the byte strings a
    /// record lends end to end, so the most it keeps is the sum of their
    /// bounds, counted where two bounds of 32 bits do not wrap. Red if the
    /// largest bound is taken for the sum, or if the sum is counted in 32
    /// bits.
    #[test]
    fn the_bytes_an_entry_keeps_of_a_record_are_the_sum_of_its_lent_bounds() {
        let lent = |bounds: &[u32]| -> Vec<C11LentBytes> {
            bounds
                .iter()
                .enumerate()
                .map(|(at, max)| C11LentBytes {
                    id: format!("f{at}"),
                    max: *max,
                })
                .collect()
        };
        assert_eq!(c11_lent_max_len(&lent(&[])), 0);
        assert_eq!(c11_lent_max_len(&lent(&[4])), 4);
        assert_eq!(c11_lent_max_len(&lent(&[4, 4096, 12])), 4112);
        assert_eq!(
            c11_lent_max_len(&lent(&[u32::MAX, u32::MAX])),
            2 * u64::from(u32::MAX)
        );
    }

    /// What `made` makes of a value its holder keeps in a buffer: a text
    /// anywhere, and a byte string inside a record, a list or an optional
    /// value, which is not lent ([`c11_lends`]).
    #[test]
    fn a_c11_text_and_byte_string_are_held_to_their_buffer_and_then_copied() {
        assert_eq!(
            c11(&text()),
            (
                "    if (!m_received_text_fits(sizeof(_row->f.data), value->f, \
                 (size_t)value->f_len)) {\n        return false;\n    }\n"
                    .to_string(),
                "    m_received_text(_row->f.data, value->f, (size_t)value->f_len);\n".to_string()
            )
        );
        assert_eq!(
            c11(&ValueType::Bytes { max: Bound::of(8) }),
            (
                "    if ((size_t)value->f_len > sizeof(_row->f.data)) {\n        return false;\n    \
                 }\n"
                .to_string(),
                "    memcpy(_row->f.data, value->f, (size_t)value->f_len);\n    \
                 _row->f.len = (size_t)value->f_len;\n"
                    .to_string()
            )
        );
    }

    #[test]
    fn an_optional_c11_text_is_held_to_its_buffer_only_where_it_is_present() {
        let (checks, writes) = c11(&ValueType::Optional {
            elem: Box::new(text()),
        });
        assert_eq!(
            checks,
            "    if (value->f.present) {\n        \
             if (!m_received_text_fits(sizeof(_row->f.value.data), \
             (const char *)value->f.value.data, value->f.value.len)) {\n            \
             return false;\n        }\n    }\n"
        );
        assert_eq!(
            writes,
            "    _row->f.present = value->f.present;\n    if (value->f.present) {\n        \
             m_received_text(_row->f.value.data, (const char *)value->f.value.data, \
             value->f.value.len);\n    }\n"
        );
    }

    #[test]
    fn a_c11_list_is_held_to_its_bound_and_walked_only_where_an_entry_has_one() {
        let record = |id: &str, ty: ValueType| ScopedRecord {
            fields: vec![(id.to_string(), ty)],
            ..ScopedRecord::default()
        };
        let mut model = SCXMLModel::default();
        model.imported_type_scope.records.insert(
            "Plain".to_string(),
            record("seq", ValueType::Scalar(SceType::Uint16)),
        );
        model
            .imported_type_scope
            .records
            .insert("Named".to_string(), record("name", text()));
        let list = |alias: &str| ValueType::List {
            elem: Box::new(ValueType::Record {
                alias: alias.to_string(),
            }),
            max: Bound::of(4),
        };
        let bound = "    if ((size_t)value->f_len > sizeof(_row->f.data) / \
                     sizeof(_row->f.data[0])) {\n        return false;\n    }\n";
        let each = "    for (size_t sce_at0 = 0u; sce_at0 < (size_t)value->f_len; ++sce_at0) {\n";

        let (checks, writes) = c11_in(&model, &list("Plain"));
        assert_eq!(checks, bound, "an entry of numbers has no bound to hold");
        assert_eq!(
            writes,
            format!(
                "    _row->f.len = (size_t)value->f_len;\n{each}        \
                 _row->f.data[sce_at0].seq = value->f[sce_at0].seq;\n    }}\n"
            )
        );

        let (checks, writes) = c11_in(&model, &list("Named"));
        assert_eq!(
            checks,
            format!(
                "{bound}{each}        \
                 if (!m_received_text_fits(sizeof(_row->f.data[sce_at0].name.data), \
                 value->f[sce_at0].name, (size_t)value->f[sce_at0].name_len)) {{\n            \
                 return false;\n        }}\n    }}\n"
            )
        );
        assert_eq!(
            writes,
            format!(
                "    _row->f.len = (size_t)value->f_len;\n{each}        \
                 m_received_text(_row->f.data[sce_at0].name.data, value->f[sce_at0].name, \
                 (size_t)value->f[sce_at0].name_len);\n    }}\n"
            )
        );
    }

    #[test]
    fn a_value_the_c11_coupling_does_not_make_is_refused() {
        let maker = C11Maker {
            sm: "m",
            model: &SCXMLModel::default(),
        };
        let refused = |ty: &ValueType| match maker.made(ty, "_row->f", "value->f", 0, "    ") {
            Ok(made) => panic!("the value is made: {}", made.writes),
            Err(why) => why,
        };
        let numbers = ValueType::List {
            elem: Box::new(ValueType::Scalar(SceType::Uint8)),
            max: Bound::of(4),
        };
        assert!(
            refused(&numbers).contains("which a link's record view does not hold"),
            "a list of numbers"
        );
        let optional_record = ValueType::Optional {
            elem: Box::new(ValueType::Record {
                alias: "Plain".to_string(),
            }),
        };
        assert!(
            refused(&optional_record).contains("which the C11 coupling does not make yet"),
            "an optional record"
        );
    }
}
