// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! The host handles a statechart declares (docs/adr/0111, D3), as its datamodel
//! and its statements see them.
//!
//! A kind of handle is a `<sce:host-handle>` on the root, read by the parser.
//! What follows from it is here:
//!
//! - **The records it is typed by** ([`derive_imports`]). A handle's index is
//!   the record `sce:std/collection/slot_index.scxml` and its ends carry
//!   `sce:std/host/handle_end.scxml`, so a document that declares a kind imports
//!   both, under the alias its own import gives where it writes one.
//! - **The data of its ends** ([`type_ends`]). Each kind's `released` and
//!   `delivery-ended` is an event whose data is `handle_end`, bound to the
//!   event's name as a host-run completion is bound to its result.
//! - **What a statement may do with a handle** ([`check`]). A
//!   `<sce:handle-end>` names a variable of a handle's type; a handle variable
//!   is written whole, never field by field; and a handle of one kind is never
//!   stored where another kind's is held, from a variable or from the data of
//!   another kind's end.

use std::collections::BTreeMap;

use crate::forge::error::{ForgeError, Located, SourceLocation, ValidationError};
use crate::forge::model::{ForgeImport, ForgeKind};
use crate::model::{Action, SCXMLModel, HOST_HANDLE_END_SRC, SLOT_INDEX_SRC};

/// The alias a derived import of `src` takes where the document's text
/// imports it under none: the name of the library document.
const DERIVED_ALIASES: [(&str, &str); 2] = [
    (SLOT_INDEX_SRC, "slot_index"),
    (HOST_HANDLE_END_SRC, "handle_end"),
];

/// Import each record a host handle is typed by that the document's text does
/// not import: under the library document's name, or that name with the first
/// `_<n>` (from 2) no other import of the document is aliased by. Nothing for a
/// document that declares no kind.
pub fn derive_imports(model: &mut SCXMLModel) {
    if model.host_handles.is_empty() {
        return;
    }
    for (src, name) in DERIVED_ALIASES {
        derive_import(model, src, name);
    }
}

/// Import the standard record `src` into `model` where its text does not: under
/// `name`, or `name` with the first `_<n>` (from 2) no other import of the
/// document is aliased by. A document that imports `src` already keeps its own
/// import. Shared with the records a link's table is typed by
/// (`crate::forge::link_dial::derive_imports`).
pub(crate) fn derive_import(model: &mut SCXMLModel, src: &str, name: &str) {
    if model.host_handle_record(src).is_some() {
        return;
    }
    let taken = |alias: &str| model.forge_imports.iter().any(|i| i.alias == alias);
    let mut alias = name.to_string();
    let mut n = 2;
    while taken(&alias) {
        alias = format!("{name}_{n}");
        n += 1;
    }
    model.forge_imports.push(ForgeImport {
        src: src.to_string(),
        kind: ForgeKind::EventSchema,
        alias,
        member: None,
        // Written by no element of the document, so no line places it.
        line: None,
        embed_dispatch: None,
        flag_binds: Vec::new(),
        arguments: Default::default(),
        presence: None,
        requires: None,
    });
}

/// Bind each kind's end events to the record `handle_end`, read with the
/// document's other imports: the data of `released` and `delivery-ended` is
/// that record, under each event's own name. An end event that an imported
/// schema already types is refused: its data would be two records.
pub fn type_ends(model: &mut SCXMLModel, diag_label: &str) -> Result<(), Located<ForgeError>> {
    let Some(schema) = model
        .host_handle_record(HOST_HANDLE_END_SRC)
        .and_then(|alias| model.imported_records.get(alias))
        .cloned()
    else {
        return Ok(());
    };
    let mut bound = Vec::new();
    for kind in &model.host_handles {
        for end in kind.end_events() {
            if let Some(other) = model.imported_event_schemas.get(end) {
                return Err(located(
                    kind.source_location.as_ref(),
                    diag_label,
                    ValidationError::HostHandleType {
                        construct: format!("<sce:host-handle kind=\"{}\">", kind.kind),
                        written: end.to_string(),
                        detail: format!(
                            "the event is already of the imported schema {}, and the data of \
                             a handle's end is the record sce:std/host/handle_end.scxml",
                            other.name
                        ),
                    },
                ));
            }
            let mut typed = schema.clone();
            typed.event_name = end.to_string();
            bound.push((end.to_string(), typed));
        }
    }
    model.imported_event_schemas.extend(bound);
    Ok(())
}

/// Hold each statement to what a host handle admits:
///
/// - a `<sce:handle-end>` names a variable of a handle's type;
/// - a handle variable is written whole: an `<assign>` to one of its fields
///   would name an entry of the host's table the host never took;
/// - an `<assign>` to a handle variable of one kind takes no handle variable of
///   another kind, and, in a transition, no `_event.data.handle` of an end
///   event of another kind.
pub fn check(model: &SCXMLModel, diag_label: &str) -> Result<(), Located<ForgeError>> {
    let handles: BTreeMap<&str, &str> = model
        .host_handle_variables()
        .map(|(var, kind)| (var.id.as_str(), kind))
        .collect();
    for block in model.content_blocks_in_document_order() {
        // The kinds the transition's events end, where the content is a
        // transition's: what its `_event.data.handle` is a handle of.
        let ended: Vec<(&str, &str)> = block
            .transition()
            .map(|transition| {
                transition
                    .event
                    .split_whitespace()
                    .filter_map(|event| {
                        model
                            .host_handle_ended_by(event)
                            .map(|kind| (event, model.host_handles[kind].kind.as_str()))
                    })
                    .collect()
            })
            .unwrap_or_default();
        let mut refusal = None;
        for action in block.actions() {
            action.walk(&mut |action| {
                if refusal.is_none() {
                    refusal = statement(action, &handles, &ended);
                }
            });
        }
        if let Some((action, error)) = refusal {
            return Err(located(action.source_location.as_ref(), diag_label, error));
        }
    }
    Ok(())
}

/// The refusal of `action`, where it breaks a rule [`check`] holds it to.
fn statement<'a>(
    action: &'a Action,
    handles: &BTreeMap<&str, &str>,
    ended: &[(&str, &str)],
) -> Option<(&'a Action, ValidationError)> {
    let refused = |construct: String, written: &str, detail: String| {
        Some((
            action,
            ValidationError::HostHandleType {
                construct,
                written: written.to_string(),
                detail,
            },
        ))
    };
    match action.action_type.as_str() {
        "sce_handle_end" => {
            let named = action.location.trim();
            if handles.contains_key(named) {
                return None;
            }
            let declared: Vec<&str> = handles.keys().copied().collect();
            refused(
                format!("<sce:handle-end handle=\"{named}\">"),
                named,
                format!(
                    "the handle names no variable of a host handle's type (handle:<kind>); {}",
                    if declared.is_empty() {
                        "the document declares none".to_string()
                    } else {
                        format!("the document declares {}", declared.join(", "))
                    }
                ),
            )
        }
        "assign" => {
            let location = action.location.trim();
            let construct = format!("<assign location=\"{location}\">");
            // A field of a handle variable: the place's head is the variable.
            if let Some((head, _)) = location.split_once('.') {
                if handles.contains_key(head.trim()) {
                    return refused(
                        construct,
                        location,
                        "a host handle is written whole, by an index the host took: its \
                         fields name an entry of the host's table, which the machine does \
                         not make"
                            .to_string(),
                    );
                }
                return None;
            }
            let held = handles.get(location)?;
            let expr = action.expr.trim();
            if let Some(from) = handles.get(expr).filter(|from| *from != held) {
                return refused(
                    construct,
                    expr,
                    format!(
                        "`{expr}` holds a handle of the kind {from}, and `{location}` one of \
                         the kind {held}"
                    ),
                );
            }
            if expr == END_HANDLE {
                if let Some((event, kind)) = ended.iter().find(|(_, kind)| kind != held) {
                    return refused(
                        construct,
                        expr,
                        format!(
                            "the event {event} ends a handle of the kind {kind}, and \
                             `{location}` holds one of the kind {held}"
                        ),
                    );
                }
            }
            None
        }
        _ => None,
    }
}

/// One end of a kind as the Rust door spells it: the event's variant, the
/// struct of its typed data, and which of the kind's ends it is
/// (`sce_rust_runtime::host_handle::EndEvent`).
#[derive(Debug, Clone, serde::Serialize)]
pub struct RustDoorEnd {
    pub variant: String,
    pub payload: String,
    pub end: &'static str,
}

/// One kind of handle as the Rust door of its machine spells it
/// (`rust/state_machine.rs.jinja2`).
#[derive(Debug, Clone, serde::Serialize)]
pub struct RustDoorKind {
    /// The kind as the document names it.
    pub kind: String,
    /// Its position among the document's declarations, which the runtime
    /// names it by.
    pub index: usize,
    /// The member of the storage and of the door that holds its entries and
    /// its table.
    pub field: String,
    /// The door's function that makes its table.
    pub maker: String,
    /// The type of its table.
    pub table: String,
    pub capacity: u32,
    pub delivery_ended: bool,
    pub scoped: bool,
    /// The type of the tables of the kinds taken in its handles, which its
    /// table holds: `()`, or `(first, (second, ()))`.
    pub scoped_type: String,
    /// Those tables as the door makes them.
    pub scoped_value: String,
    /// Its `released`, then its `delivery-ended` where it names one.
    pub ends: Vec<RustDoorEnd>,
}

/// The Rust door of a machine's host handles (docs/adr/0111, D3): its kinds,
/// the record a handle's index is held in, and the enum an end's `how` is
/// held in with its variants for an explicit end and a dropped one.
#[derive(Debug, Clone, serde::Serialize)]
pub struct RustDoor {
    pub kinds: Vec<RustDoorKind>,
    pub index_record: String,
    pub how_enum: String,
    pub how_explicit: String,
    pub how_dropped: String,
}

/// The Rust door of `model`, the machine `machine`, whose static lowering
/// declared `static_enums`; none for a document that declares no kind.
///
/// The types are the ones the typed channel holds an end's data in, read from
/// the walks over the record `handle_end` that declared them, so the door
/// builds and reads the very struct each end rides in. A Rust door names each
/// kind's table by the kind in snake case, so two kinds of one name there are
/// refused by name.
pub fn rust_door(
    model: &SCXMLModel,
    machine: &str,
    static_enums: &[crate::forge::static_lowering::StaticEnumType],
) -> Result<Option<RustDoor>, crate::forge::error::GenerateError> {
    use crate::forge::composed_lowering::{RustCarrier, RustComposed};
    if model.host_handles.is_empty() {
        return Ok(None);
    }
    let EndRecord {
        index_record,
        how_enum,
        how_explicit,
        how_dropped,
    } = end_record(
        model,
        static_enums,
        &RustComposed {
            machine,
            carrier: RustCarrier::Json,
        },
    )?;

    let snake = |kind: &str| crate::letter_case::to_snake_case(kind.to_string());
    let table = |kind: &str| {
        format!(
            "{machine}{}Table",
            crate::letter_case::to_pascal_case(kind.to_string())
        )
    };
    refuse_kinds_named_alike(model, "Rust", &|kind| {
        vec![format!("`{}`", snake(kind)), table(kind)]
    })?;
    let kinds = model
        .host_handles
        .iter()
        .enumerate()
        .map(|(index, kind)| {
            let name = snake(&kind.kind);
            let field = if crate::language_words::RUST_KEYWORDS.contains(&name.as_str()) {
                format!("r#{name}")
            } else {
                name.clone()
            };
            // The kinds taken in handles of this one, in document order.
            let (scoped_type, scoped_value) = model
                .host_handles
                .iter()
                .filter(|k| k.scope.as_deref() == Some(kind.kind.as_str()))
                .rev()
                .fold(
                    ("()".to_string(), "()".to_string()),
                    |(ty, value), child| {
                        (
                            format!("({}<'a, I, O>, {ty})", table(&child.kind)),
                            format!(
                                "(Self::{}_table(storage, inbox, observer), {value})",
                                snake(&child.kind)
                            ),
                        )
                    },
                );
            let end = |event: &str, which: &'static str| RustDoorEnd {
                variant: crate::member_spelling::to_event_variant(event.to_string()),
                payload: crate::forge::payload_names::rust_payload_struct(machine, event),
                end: which,
            };
            let ends = std::iter::once(end(&kind.released, "Released"))
                .chain(
                    kind.delivery_ended
                        .as_deref()
                        .map(|event| end(event, "DeliveryEnded")),
                )
                .collect();
            RustDoorKind {
                kind: kind.kind.clone(),
                index,
                maker: format!("{name}_table"),
                field,
                table: table(&kind.kind),
                capacity: kind.capacity,
                delivery_ended: kind.delivery_ended.is_some(),
                scoped: kind.scope.is_some(),
                scoped_type,
                scoped_value,
                ends,
            }
        })
        .collect();
    Ok(Some(RustDoor {
        kinds,
        index_record,
        how_enum,
        how_explicit,
        how_dropped,
    }))
}

/// One end of a kind as the C11 door spells it
/// (`c/state_machine.c.jinja2`): the event's constant, the struct of its typed
/// data with its member and tag in the payload union, the writer of the JSON
/// the door posts that data as, and which of the kind's ends it is
/// (`sce_host_handle_event_t`, `sce/host_handle.h`).
#[derive(Debug, Clone, serde::Serialize)]
pub struct C11DoorEnd {
    pub event: String,
    pub payload: String,
    pub member: String,
    pub tag: String,
    pub wire: String,
    pub end: &'static str,
}

/// One kind of handle as the C11 door of its machine spells it.
#[derive(Debug, Clone, serde::Serialize)]
pub struct C11DoorKind {
    /// The kind as the document names it.
    pub kind: String,
    /// Its position among the document's declarations, which the machine's
    /// `<sce:handle-end>` names its table by.
    pub index: usize,
    /// The identifier the door's members and functions of the kind are named
    /// by.
    pub ident: String,
    pub capacity: u32,
    pub delivery_ended: bool,
    pub scoped: bool,
    /// The identifiers of the kinds taken in its handles, in document order,
    /// whose tables its table ends with a handle.
    pub scoped_kinds: Vec<String>,
    /// Its `released`, then its `delivery-ended` where it names one.
    pub ends: Vec<C11DoorEnd>,
}

/// The C11 door of a machine's host handles (docs/adr/0111, D3): its kinds, and
/// the constants of the enum an end's `how` is held in for an explicit end and
/// a dropped one.
#[derive(Debug, Clone, serde::Serialize)]
pub struct C11Door {
    pub kinds: Vec<C11DoorKind>,
    pub how_explicit: String,
    pub how_dropped: String,
}

/// The C11 door of `model`, whose symbols carry the suite prefix
/// `csym_prefix` and whose static lowering declared `static_enums`; none for
/// a document that declares no kind.
///
/// The names are the ones the typed channel holds an end's data under
/// (`forge::generator::build_c11_event_payload`), so the door writes
/// and reads the very struct each end rides in. A C11 door names each kind's
/// members and functions by the kind as a C identifier, so two kinds of one
/// identifier there are refused by name.
pub fn c11_door(
    model: &SCXMLModel,
    csym_prefix: &str,
    static_enums: &[crate::forge::static_lowering::StaticEnumType],
) -> Result<Option<C11Door>, crate::forge::error::GenerateError> {
    use crate::forge::payload_names::{
        c11_event_const, c11_event_token, c11_payload_struct, c11_payload_tag, c11_payload_wire_fn,
    };
    if model.host_handles.is_empty() {
        return Ok(None);
    }
    let stem = model.name.as_str();
    let machine = format!("{csym_prefix}{stem}");
    let EndRecord {
        how_explicit,
        how_dropped,
        ..
    } = end_record(
        model,
        static_enums,
        &crate::forge::composed_lowering::C11Composed::new(
            &machine,
            static_enums
                .iter()
                .map(|e| (e.alias.clone(), e.ty.clone()))
                .collect(),
        ),
    )?;
    let ident = |kind: &str| crate::member_spelling::to_c11_lower_ident(kind.into());
    refuse_kinds_named_alike(model, "C11", &|kind| vec![format!("`{}`", ident(kind))])?;
    let kinds = model
        .host_handles
        .iter()
        .enumerate()
        .map(|(index, kind)| {
            let end = |event: &str, which: &'static str| C11DoorEnd {
                event: c11_event_const(&machine, event),
                payload: c11_payload_struct(stem, event),
                member: c11_event_token(event).to_lowercase(),
                tag: c11_payload_tag(stem, event),
                wire: c11_payload_wire_fn(&machine, event),
                end: which,
            };
            C11DoorKind {
                kind: kind.kind.clone(),
                index,
                ident: ident(&kind.kind),
                capacity: kind.capacity,
                delivery_ended: kind.delivery_ended.is_some(),
                scoped: kind.scope.is_some(),
                scoped_kinds: model
                    .host_handles
                    .iter()
                    .filter(|k| k.scope.as_deref() == Some(kind.kind.as_str()))
                    .map(|k| ident(&k.kind))
                    .collect(),
                ends: std::iter::once(end(&kind.released, "SCE_HOST_HANDLE_RELEASED"))
                    .chain(
                        kind.delivery_ended
                            .as_deref()
                            .map(|event| end(event, "SCE_HOST_HANDLE_DELIVERY_ENDED")),
                    )
                    .collect(),
            }
        })
        .collect();
    Ok(Some(C11Door {
        kinds,
        how_explicit,
        how_dropped,
    }))
}

/// The record an end carries as one target's machine holds it: the type of a
/// handle's index, the enum of how the end was made, and that enum's values for
/// an explicit end and a dropped one.
struct EndRecord {
    index_record: String,
    how_enum: String,
    how_explicit: String,
    how_dropped: String,
}

/// The refusal of a door of `model` that cannot be written, for `why`.
fn door_unlowered(model: &SCXMLModel, why: String) -> crate::forge::error::GenerateError {
    crate::forge::error::GenerateError::unsupported(format!(
        "the door of the host handles of machine '{}' cannot be written: {why} \
         (docs/adr/0111, D3)",
        model.name
    ))
}

/// The record `handle_end` of `model`, whose static lowering declared
/// `static_enums`, as `spelling` holds it: read from the walks over the record,
/// so a door names the very types its typed channel declared.
fn end_record(
    model: &SCXMLModel,
    static_enums: &[crate::forge::static_lowering::StaticEnumType],
    spelling: &dyn crate::forge::composed_lowering::ComposedSpelling,
) -> Result<EndRecord, crate::forge::error::GenerateError> {
    use crate::forge::composed_lowering as composed;
    let unlowered = |why: String| door_unlowered(model, why);
    let end_alias = model
        .host_handle_record(HOST_HANDLE_END_SRC)
        .ok_or_else(|| unlowered("the document imports no handle_end record".to_string()))?;
    let records = composed::StatechartRecords::of(model);
    let enums: BTreeMap<String, composed::MachineEnum> = static_enums
        .iter()
        .map(|e| (e.alias.clone(), e.machine_enum()))
        .collect();
    let members: BTreeMap<String, String> =
        composed::record_members(end_alias, &records, &enums, spelling)
            .map_err(unlowered)?
            .into_iter()
            .collect();
    let member = |id: &str| {
        members
            .get(id)
            .cloned()
            .ok_or_else(|| unlowered(format!("the handle_end record holds no `{id}`")))
    };
    let index_record = member("handle")?;
    let how_enum = member("how")?;
    let how = static_enums
        .iter()
        .find(|e| e.ty == how_enum)
        .ok_or_else(|| unlowered(format!("the machine declares no enum {how_enum}")))?;
    let variant = |declared: &str| {
        how.variants
            .iter()
            .find(|v| v.declared == declared)
            .map(|v| v.ident.clone())
            .ok_or_else(|| unlowered(format!("the enum {how_enum} has no `{declared}`")))
    };
    let how_explicit = variant("explicit")?;
    let how_dropped = variant("dropped")?;
    Ok(EndRecord {
        index_record,
        how_enum,
        how_explicit,
        how_dropped,
    })
}

/// Refuse two kinds of `model` that a `door` door names alike: `names` answers
/// the names that door gives a kind, and two kinds are refused when any one of
/// them is the same for both.
fn refuse_kinds_named_alike(
    model: &SCXMLModel,
    door: &str,
    names: &dyn Fn(&str) -> Vec<String>,
) -> Result<(), crate::forge::error::GenerateError> {
    for (at, kind) in model.host_handles.iter().enumerate() {
        let named = names(&kind.kind);
        if let Some(other) = model.host_handles[..at]
            .iter()
            .find(|other| names(&other.kind).iter().zip(&named).any(|(a, b)| a == b))
        {
            return Err(crate::forge::error::GenerateError::unsupported(format!(
                "<sce:host-handle kind=\"{}\"> and <sce:host-handle kind=\"{}\">: a {door} door \
                 names each kind's table by the kind, {} for both (docs/adr/0111, D3)",
                other.kind,
                kind.kind,
                named.join(" and ")
            )));
        }
    }
    Ok(())
}

/// The handle an end event's data names, as an expression of the event's data
/// reads it.
const END_HANDLE: &str = "_event.data.handle";

fn located(
    at: Option<&SourceLocation>,
    diag_label: &str,
    error: ValidationError,
) -> Located<ForgeError> {
    Located::new(
        error.into(),
        diag_label,
        at.and_then(|l| l.line),
        at.and_then(|l| l.col),
    )
}
