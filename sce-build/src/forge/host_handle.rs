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
        if model.host_handle_record(src).is_some() {
            continue;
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
