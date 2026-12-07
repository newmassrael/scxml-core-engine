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
//! A C11 machine is coupled under the drive ([`c11_coupling`], as amended
//! 2026-12-08): `<machine>_receive_<link>` makes the record in the machine's
//! own storage and lends it to the call that processes the event
//! (docs/adr/0124, D2), copying a text and a byte string into the record's
//! buffers, since a C machine reads a text as a buffer that ends in a NUL. The
//! machine holds the handle to the link's table where it takes the event.

use crate::forge::composed_lowering::{ComposedSpelling, RustCarrier, RustComposed};
use crate::forge::error::GenerateError;
use crate::forge::link_rows::{row_alias, HEADER_FIELD, LINK_FIELD};
use crate::forge::model::SceType;
use crate::forge::value_type::ValueType;
use crate::model::SCXMLModel;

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
    /// The name the framer's value is bound by, `_header` where no record
    /// holds it.
    pub header: &'static str,
    /// Whether a value can fail to fit the record its event carries: a text,
    /// a byte string or a list of it, held to the bound the codec's decode
    /// holds it to, which the decode therefore refuses first.
    pub fallible: bool,
    /// Whether a row of it is lent in its borrowed form under the drive.
    pub lends: bool,
    /// Whether a row of it is lent as the owned record the coupling makes.
    pub owns: bool,
    pub rows: Vec<RustCouplingRow>,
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

/// An expression of the machine's value made of the link's, and whether it
/// fails by `?` where a text, a byte string or a list does not fit the bound of
/// the machine's type.
struct Made {
    text: String,
    fallible: bool,
}

/// The Rust coupling of `model`, the machine `machine`, to the links it
/// imports; none for a machine that imports no link whose rows raise events.
/// `wire` says the machine's own readers read the `_event.data` wire too.
///
/// Every row's event rides the typed channel
/// ([`crate::forge::static_lowering`]), so its payload struct and its variant
/// of the machine's event data exist; a record the coupling cannot make is a
/// routing defect, refused by name.
pub fn rust_coupling(
    model: &SCXMLModel,
    machine: &str,
    wire: bool,
) -> Result<Option<RustCoupling>, GenerateError> {
    let spelling = RustComposed {
        machine,
        carrier: RustCarrier::Json,
    };
    let mut kinds = Vec::new();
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
        let sibling = |document: &str| {
            format!(
                "super::{}::{}",
                crate::filters::to_snake_case(document.to_string()),
                crate::filters::to_pascal_case(document.to_string())
            )
        };
        let mut rows = Vec::with_capacity(kind.rows.len());
        let mut header_held = false;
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
                let place = match id.as_str() {
                    LINK_FIELD => LINK_FIELD.to_string(),
                    HEADER_FIELD => {
                        header_held = true;
                        HEADER_FIELD.to_string()
                    }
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
                        let place = match id.as_str() {
                            LINK_FIELD | HEADER_FIELD => id.clone(),
                            _ => format!("value.{id}"),
                        };
                        let made = lent_made(ty, &place, model, &spelling).map_err(|why| {
                            unmade(format!("the field '{id}' of the record {alias}: {why}"))
                        })?;
                        lent_fields.push(RustCouplingField {
                            id: id.clone(),
                            made,
                        });
                    }
                    (
                        crate::forge::generator::rust_data_struct(machine, event),
                        lent_fields,
                    )
                }
            };
            rows.push(RustCouplingRow {
                received: crate::filters::to_pascal_case(event.clone()),
                variant: crate::filters::to_event_variant(event.clone()),
                payload: crate::forge::generator::rust_payload_struct(machine, event),
                value: if value_read { "value" } else { "_" },
                fields,
                lent,
                lent_fields,
            });
        }
        let lends = rows.iter().any(|row| !row.lent.is_empty());
        let owns = rows.iter().any(|row| row.lent.is_empty());
        kinds.push(RustCouplingKind {
            index,
            alias: kind.alias.clone(),
            method: crate::filters::to_snake_case(kind.alias.clone()),
            received: format!("{}Received", sibling(&kind.link)),
            framer: sibling(&kind.framer),
            header: if header_held { HEADER_FIELD } else { "_header" },
            fallible,
            lends,
            owns,
            rows,
        });
    }
    Ok((!kinds.is_empty()).then_some(RustCoupling { kinds, wire }))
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
        // every queued event's does.
        ValueType::Text { .. } => Made {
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
pub(crate) struct LentMember {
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
pub(crate) fn lent_row(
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
    Some(
        record
            .fields
            .iter()
            .map(|(id, ty)| lent_member(id, ty, model, &spelling))
            .collect(),
    )
}

/// Whether a value of `ty` holds a text or a byte string at any depth.
fn holds_a_buffer(ty: &ValueType, model: &SCXMLModel) -> bool {
    match ty {
        ValueType::Text { .. } | ValueType::Bytes { .. } => true,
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

/// The member `id` of `ty` of a borrowed form ([`lent_row`]).
fn lent_member(
    id: &str,
    ty: &ValueType,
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
        ValueType::Text { .. } => Some("&'e str"),
        ValueType::Bytes { .. } => Some("&'e [u8]"),
        _ => None,
    };
    let copied = |ty: &ValueType| match ty {
        ValueType::Scalar(scalar) if copied_scalar(scalar) => {
            Some(crate::forge::generator::rust_type(scalar).to_string())
        }
        ValueType::Record { alias } if plain_record(alias, model) => {
            Some(spelling.record_type(alias))
        }
        _ => None,
    };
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
        ValueType::Text { .. } | ValueType::Bytes { .. } => return Ok(format!("&{place}[..]")),
        ValueType::Optional { elem }
            if matches!(**elem, ValueType::Text { .. } | ValueType::Bytes { .. }) =>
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

/// One event of a link's rows, as a C11 machine's coupling makes it.
#[derive(Debug, Clone, serde::Serialize)]
pub struct C11CouplingRow {
    /// The enumerator of the link's `_inbound_t` the pump hands the event under.
    pub inbound: String,
    /// The struct the machine holds the event's data in.
    pub payload: String,
    /// The member of the machine's payload, event data and storage of received
    /// rows the event's record is held in.
    pub member: String,
    /// The tag of the event's data.
    pub tag: String,
    /// The machine's function that processes the event with its record lent
    /// ([`crate::forge::generator::c11_row_lend`]).
    pub lend: String,
    /// The statements that make the record at `_row` of the handle `instance`,
    /// the value the pump handed on in `received` and the framer's value at
    /// `header`, each that may fail a `return false;`.
    pub made: String,
}

/// One link a C11 machine imports whose rows raise events, as its coupling
/// receives them.
#[derive(Debug, Clone, serde::Serialize)]
pub struct C11CouplingKind {
    /// The alias the document imports it under.
    pub alias: String,
    /// The alias as a C identifier: the suffix of the function a host
    /// receives its events by, and the name of the machine's table of it.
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
    /// Whether a record holds the framer's value.
    pub reads_header: bool,
    pub rows: Vec<C11CouplingRow>,
}

/// The coupling of a C11 machine to the links it imports, as its templates
/// write it.
#[derive(Debug, Clone, serde::Serialize)]
pub struct C11Coupling {
    pub kinds: Vec<C11CouplingKind>,
    /// A record holds a text, which the machine copies into its own buffer
    /// through one function of its source.
    pub texts: bool,
}

/// The statements a C11 coupling makes a value of the machine's with, and
/// whether one of them copies a text.
struct C11Made {
    text: String,
    texts: bool,
}

/// What a C11 coupling writes its statements of: the machine's symbol, which
/// names the function that copies a text, and the model whose records it reads.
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
/// Each row's event is made, in the machine's own storage, of what the pump
/// hands on (the handle of the instance, the value the row carries and the
/// framer's value) into the record the event carries, and lent to the call
/// that processes it (docs/adr/0124, D2). A text and a byte string are copied
/// into the record's buffer of their bound: a C machine reads a text as a
/// buffer that ends in a NUL, and the codec's text in the slot ends in none. A
/// record the coupling cannot make is refused by name.
pub fn c11_coupling(
    model: &SCXMLModel,
    csym_prefix: &str,
) -> Result<Option<C11Coupling>, GenerateError> {
    let sm = format!("{csym_prefix}{}", model.name);
    let maker = C11Maker { sm: &sm, model };
    let sibling = |document: &str| {
        crate::forge::generator::forge_import_identity(
            document,
            &crate::generator::Language::C11,
            false,
            &crate::ForgeCompileOptions::default(),
        )
    };
    let mut kinds = Vec::new();
    let mut texts = false;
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
        let link = crate::filters::to_snake_case(kind.link.clone());
        let link_upper = link.to_uppercase();
        let mut rows = Vec::with_capacity(kind.rows.len());
        let mut reads_header = false;
        for event in &kind.rows {
            let alias = row_alias(event);
            let record = model
                .imported_type_scope
                .records
                .get(&alias)
                .ok_or_else(|| unmade(format!("the event {event} carries no record {alias}")))?;
            let constant = crate::filters::to_upper_snake_case(event.clone());
            let value_member = format!("ev_{}", constant.to_ascii_lowercase());
            let mut made = String::new();
            for (id, ty) in &record.fields {
                let out = format!("_row->{id}");
                match id.as_str() {
                    // The handle of the instance, whose record is the runtime's
                    // index field for field.
                    LINK_FIELD => {
                        let ValueType::Record { alias: slot } = ty else {
                            return Err(unmade(format!(
                                "the field '{LINK_FIELD}' of the record {alias} is no record"
                            )));
                        };
                        let slot =
                            model.imported_type_scope.records.get(slot).ok_or_else(|| {
                                unmade(format!("the record {slot} of a handle is not derived"))
                            })?;
                        for (field, _) in &slot.fields {
                            made.push_str(&format!("        {out}.{field} = instance.{field};\n"));
                        }
                    }
                    HEADER_FIELD => {
                        reads_header = true;
                        let field =
                            maker
                                .made(ty, &out, "(*header)", 0, "        ")
                                .map_err(|why| {
                                    unmade(format!("the field '{id}' of the record {alias}: {why}"))
                                })?;
                        texts |= field.texts;
                        made.push_str(&field.text);
                    }
                    _ => {
                        let input = format!(
                            "received->value.{value_member}->{}",
                            crate::filters::to_snake_case(id.clone())
                        );
                        let field = maker.made(ty, &out, &input, 0, "        ").map_err(|why| {
                            unmade(format!("the field '{id}' of the record {alias}: {why}"))
                        })?;
                        texts |= field.texts;
                        made.push_str(&field.text);
                    }
                }
            }
            rows.push(C11CouplingRow {
                inbound: format!("{link_upper}_INBOUND_{constant}"),
                payload: crate::forge::generator::c11_payload_struct(&model.name, event),
                member: crate::forge::generator::c11_event_token(event).to_lowercase(),
                tag: crate::forge::generator::c11_payload_tag(&model.name, event),
                lend: crate::forge::generator::c11_row_lend(&sm, event),
                made,
            });
        }
        kinds.push(C11CouplingKind {
            alias: kind.alias.clone(),
            name: crate::filters::to_c11_lower_ident(kind.alias.as_str().into()),
            capacity: kind.capacity,
            include: sibling(&kind.link).include_stmt,
            received: format!("{link}_received_t"),
            framer: sibling(&kind.framer).member_type,
            reads_header,
            rows,
        });
    }
    Ok((!kinds.is_empty()).then_some(C11Coupling { kinds, texts }))
}

impl C11Maker<'_> {
    /// The statements that make the machine's value of `ty` at `out` of the
    /// link's value at `input`, each written after `pad`: a number copied, a
    /// text and a byte string copied into the buffer of their bound, a record
    /// field by field, an optional one where it is present, and a list of
    /// records entry by entry. A text past its buffer or holding a NUL, a byte
    /// string past its buffer and a list past its bound fail by `return false;`.
    /// `depth` numbers the index of each loop, so none hides its holder's.
    fn made(
        &self,
        ty: &ValueType,
        out: &str,
        input: &str,
        depth: usize,
        pad: &str,
    ) -> Result<C11Made, String> {
        let sm = self.sm;
        // A text copied into the buffer that ends in a NUL, of the bytes at
        // `data` and the length `len`.
        let text = |into: &str, data: &str, len: &str| {
            format!(
                "{pad}if (!{sm}_received_text({into}.data, sizeof({into}.data), {data}, (size_t){len})) {{\n\
                 {pad}    return false;\n{pad}}}\n"
            )
        };
        let bytes = |into: &str, data: &str, len: &str| {
            format!(
                "{pad}if ((size_t){len} > sizeof({into}.data)) {{\n{pad}    return false;\n{pad}}}\n\
                 {pad}memcpy({into}.data, {data}, (size_t){len});\n\
                 {pad}{into}.len = (size_t){len};\n"
            )
        };
        Ok(match ty {
            ValueType::Scalar(SceType::Enum(_)) => {
                return Err(
                    "it is of an enumeration, which a link's record view does not hold".into(),
                )
            }
            ValueType::Scalar(_) => C11Made {
                text: format!("{pad}{out} = {input};\n"),
                texts: false,
            },
            // A codec holds a text and a byte string as the bytes of the field
            // and their count beside them (`<field>_len`).
            ValueType::Text { .. } => C11Made {
                text: text(out, input, &format!("{input}_len")),
                texts: true,
            },
            ValueType::Bytes { .. } => C11Made {
                text: bytes(out, input, &format!("{input}_len")),
                texts: false,
            },
            ValueType::Record { alias } => {
                let record = self
                    .model
                    .imported_type_scope
                    .records
                    .get(alias)
                    .ok_or_else(|| format!("it names the record {alias}, which is not derived"))?;
                let mut made = C11Made {
                    text: String::new(),
                    texts: false,
                };
                for (id, field) in &record.fields {
                    let part = self.made(
                        field,
                        &format!("{out}.{id}"),
                        &format!("{input}.{}", crate::filters::to_snake_case(id.clone())),
                        depth,
                        pad,
                    )?;
                    made.text.push_str(&part.text);
                    made.texts |= part.texts;
                }
                made
            }
            // A codec holds a value a flag gates in the optional value of
            // `sce/forge/optional.h`, a text and a byte string in the buffer of
            // their bound with its count (`data`, `len`).
            ValueType::Optional { elem } => {
                let inner = format!("{pad}    ");
                let (present, texts) = match &**elem {
                    ValueType::Scalar(scalar) if !matches!(scalar, SceType::Enum(_)) => {
                        (format!("{inner}{out}.value = {input}.value;\n"), false)
                    }
                    ValueType::Text { .. } => (
                        format!(
                            "{inner}if (!{sm}_received_text({out}.value.data, sizeof({out}.value.data), \
                             (const char *){input}.value.data, {input}.value.len)) {{\n\
                             {inner}    return false;\n{inner}}}\n"
                        ),
                        true,
                    ),
                    ValueType::Bytes { .. } => (
                        format!(
                            "{inner}if ({input}.value.len > sizeof({out}.value.data)) {{\n\
                             {inner}    return false;\n{inner}}}\n\
                             {inner}memcpy({out}.value.data, {input}.value.data, {input}.value.len);\n\
                             {inner}{out}.value.len = {input}.value.len;\n"
                        ),
                        false,
                    ),
                    other => {
                        return Err(format!(
                            "it is an optional value of the type {other}, which the C11 coupling \
                             does not make yet"
                        ))
                    }
                };
                C11Made {
                    text: format!(
                        "{pad}{out}.present = {input}.present;\n{pad}if ({input}.present) {{\n\
                         {present}{pad}}}\n"
                    ),
                    texts,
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
                C11Made {
                    text: format!(
                        "{pad}if ((size_t){input}_len > sizeof({out}.data) / sizeof({out}.data[0])) {{\n\
                         {pad}    return false;\n{pad}}}\n\
                         {pad}{out}.len = (size_t){input}_len;\n\
                         {pad}for (size_t {at} = 0u; {at} < (size_t){input}_len; ++{at}) {{\n\
                         {}{pad}}}\n",
                        entry.text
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
        lent_made, lent_member, made, LentMember, RustCarrier, RustComposed, SCXMLModel, SceType,
        ValueType,
    };
    use crate::forge::value_type::Bound;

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
        let refused = lent_member("f", &list, &SCXMLModel::default(), &spelling())
            .expect_err("the form holds no list");
        assert!(
            refused.starts_with("the field 'f' is of the type"),
            "{refused}"
        );
    }

    #[test]
    fn the_borrowed_form_borrows_a_text_for_the_turn_and_copies_a_number() {
        let member = |ty: &ValueType| {
            lent_member("f", ty, &SCXMLModel::default(), &spelling())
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
}
