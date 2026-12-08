// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! A send over a link (docs/adr/0111, D3, as amended 2026-12-08):
//! `<send type="sce:link" targetexpr="H" event="E">` hands the instance the handle
//! `H` names one value of the row `E` its link's `<sce:outbound>` declares.
//! The row's codec encodes the value as one frame, and the link's driver is
//! handed the frame before the statement ends.
//!
//! It is written as a `<send>` and is no send of an Event I/O Processor: it
//! queues no event, waits for no delay, mints no id a `<cancel>` names and
//! addresses no session. So the document's readers hold it as a statement of
//! its own, [`ACTION_TYPE`], and nothing that asks what the document's sends
//! deliver, route or schedule reads it as one of them.
//!
//! - **Its shape** is held where it is written (the parser, by
//!   [`UNWRITTEN_ATTRIBUTES`]): the row is named by `event`, the instance by
//!   `targetexpr`, and each field of the value by a `<param>`.
//! - **Its link, its row and its fields** are held where the document's imports
//!   are resolved ([`resolve`]): the handle is a variable of a link's handle
//!   type, or the `_event.data.link` of a transition every event of which
//!   carries a handle of one link; the link batches nothing; it declares the
//!   row; and the `<param>`s give every field of the row's value once.
//! - **The value of each field** is held with the document's other typed
//!   expressions (`crate::forge::static_datamodel`).
//!
//! Each refusal is `scxml/static-datamodel-rule`, where the statement, or the
//! part of it refused, is written.

use std::collections::{BTreeMap, BTreeSet};

use crate::forge::error::{ForgeError, Located};
use crate::forge::link_dial::OPENED_HANDLE;
use crate::model::{Action, BlockContentMut, Datamodel, LinkKind, LinkSendValue, SCXMLModel};
use crate::scxml_semantic::ScxmlSemanticError;

/// The type a `<send>` over a link is written with: SCE's, and no Event I/O
/// Processor's.
pub const SEND_TYPE: &str = "sce:link";

/// What the document's readers hold a send over a link as
/// ([`crate::model::Action::TAGS`]).
pub const ACTION_TYPE: &str = "sce_link_send";

/// The attributes of a `<send>` a send over a link does not write, each with
/// why: the clause a reader places after the attribute it names.
pub const UNWRITTEN_ATTRIBUTES: &[(&str, &str)] = &[
    (
        "target",
        "a literal names no instance of a link, whose handles the machine's table mints as it \
         runs: name the instance by targetexpr, a handle the machine holds",
    ),
    (
        "eventexpr",
        "the row a send over a link encodes is read where the document is built, so the send \
         names it by event",
    ),
    (
        "typeexpr",
        "a send over a link is one by the type it is written with, which no expression \
         computes",
    ),
    (
        "delay",
        "a send over a link hands its frame to the link's driver where the statement runs, and \
         schedules nothing",
    ),
    (
        "delayexpr",
        "a send over a link hands its frame to the link's driver where the statement runs, and \
         schedules nothing",
    ),
    (
        "idlocation",
        "a send over a link queues nothing a <cancel> names, so it mints no id to store: the id \
         its failure carries is the one it writes as id",
    ),
    (
        "namelist",
        "a send over a link gives each field of the row's value by a <param> that names it",
    ),
];

/// `<send type="sce:link" event="E">` as a refusal names it.
pub fn construct(event: &str) -> String {
    format!("<send type=\"{SEND_TYPE}\" event=\"{event}\">")
}

/// What [`resolve`] reads of a document before it judges a send: the
/// variables that hold a handle of a link, and the events that carry one, each
/// with the link's position in [`SCXMLModel::link_kinds`].
struct Handles {
    held: BTreeMap<String, usize>,
    carried: BTreeMap<String, usize>,
}

/// One event of a transition, with the link whose handle it carries, where it
/// carries one. Content no transition holds is run for none.
type Carried = (String, Option<usize>);

impl Handles {
    fn of(model: &SCXMLModel) -> Self {
        let held = model
            .link_variables()
            .filter_map(|(var, alias)| model.link_kind(alias).map(|kind| (var.id.clone(), kind)))
            .collect();
        let mut carried = BTreeMap::new();
        for block in model.content_blocks() {
            let Some(transition) = block.transition() else {
                continue;
            };
            for event in transition.event.split_whitespace() {
                if let Some(kind) = model.link_carried_by(event) {
                    carried.insert(event.to_string(), kind);
                }
            }
        }
        Self { held, carried }
    }

    /// The events `events`, the event attribute of a transition, names.
    fn carried_by(&self, events: Option<&str>) -> Vec<Carried> {
        events
            .map(|events| {
                events
                    .split_whitespace()
                    .map(|event| (event.to_string(), self.carried.get(event).copied()))
                    .collect()
            })
            .unwrap_or_default()
    }

    /// The link the handle `written` names is a handle of, in content run for
    /// `carried`: a variable of a link's handle type, or the
    /// `_event.data.link` of a transition every event of which carries a
    /// handle of one link. Why it names none, otherwise.
    fn named(
        &self,
        written: &str,
        carried: &[Carried],
        kinds: &[LinkKind],
    ) -> Result<usize, String> {
        if let Some(&kind) = self.held.get(written) {
            return Ok(kind);
        }
        if written != OPENED_HANDLE {
            let held: Vec<&str> = self.held.keys().map(String::as_str).collect();
            return Err(format!(
                "targetexpr names the instance by a handle the machine holds: a variable of a \
                 link's handle type (link:<alias>), or the {OPENED_HANDLE} of an event that \
                 carries one, and `{written}` is neither; {}",
                if held.is_empty() {
                    "the document holds no such variable".to_string()
                } else {
                    format!("the document holds {}", held.join(", "))
                }
            ));
        }
        let Some((first, others)) = carried.split_first() else {
            return Err(format!(
                "{OPENED_HANDLE} is the handle the event of a transition carries, and this \
                 content is run for no event: name the instance by a handle variable"
            ));
        };
        let alias = |kind: usize| kinds[kind].alias.as_str();
        let (event, Some(kind)) = (&first.0, first.1) else {
            return Err(format!(
                "the event {} carries no handle of a link, so {OPENED_HANDLE} names no instance \
                 in a transition it takes",
                first.0
            ));
        };
        for (other, carries) in others {
            match carries {
                Some(carries) if carries == &kind => {}
                Some(carries) => {
                    return Err(format!(
                        "the event {event} carries a handle of the link {}, and the event \
                         {other} one of the link {}: {OPENED_HANDLE} is a handle of one link in \
                         a transition every event of which carries one of it",
                        alias(kind),
                        alias(*carries)
                    ))
                }
                None => {
                    return Err(format!(
                        "the event {other} carries no handle of a link, so {OPENED_HANDLE} \
                         names no instance in a transition it takes"
                    ))
                }
            }
        }
        Ok(kind)
    }
}

/// Why a send is refused, and where: the attribute or the `<param>` the
/// refusal stands at, where it is of one, and otherwise the statement.
struct Refused {
    rule: String,
    observed: String,
    at: Option<(u32, u32)>,
}

/// The value the row `action` names encodes, of the link `kind`, where the
/// link sends it as one frame and a statechart says it. Why not, otherwise.
fn row_value<'k>(action: &Action, kind: &'k LinkKind) -> Result<&'k LinkSendValue, String> {
    let alias = &kind.alias;
    if kind.transmit.staged {
        return Err(format!(
            "the link {alias} batches (<sce:stages>): an instance of it builds each frame on a \
             stage, of the messages appended to it, and a send is one message as one frame, \
             which a link that declares no stage sends (docs/adr/0111, D3)"
        ));
    }
    let event = action.event.as_str();
    let Some(row) = kind.transmit.row(event) else {
        let declared: Vec<&str> = kind
            .transmit
            .rows
            .iter()
            .map(|row| row.event.as_str())
            .collect();
        return Err(format!(
            "the link {alias} declares no <sce:outbound event=\"{event}\"> row; {}",
            if declared.is_empty() {
                "it declares none".to_string()
            } else {
                format!("it declares {}", declared.join(", "))
            }
        ));
    };
    row.value.as_ref().map_err(|why| {
        format!(
            "a statechart says no value of the row {event} of the link {alias}: {why} \
             (docs/adr/0111, D3)"
        )
    })
}

/// The link `action`, a send over one, hands its value to, in content run for
/// `carried`; or why the send is refused.
fn judge(
    action: &Action,
    handles: &Handles,
    carried: &[Carried],
    kinds: &[LinkKind],
) -> Result<usize, Refused> {
    let handle = action.targetexpr.trim();
    let at_the_handle = action
        .spellings
        .get("targetexpr")
        .map(|spelling| (spelling.row(), spelling.col()));
    let kind = handles
        .named(handle, carried, kinds)
        .map_err(|rule| Refused {
            rule,
            observed: handle.to_string(),
            at: at_the_handle,
        })?;
    let value = row_value(action, &kinds[kind]).map_err(|rule| Refused {
        rule,
        observed: action.event.clone(),
        at: action
            .spellings
            .get("event")
            .map(|spelling| (spelling.row(), spelling.col())),
    })?;
    let fields: Vec<&str> = value.fields.iter().map(|(id, _)| id.as_str()).collect();
    let mut given: Vec<&str> = Vec::with_capacity(action.params.len());
    for param in &action.params {
        let name = param.name.as_str();
        let at = param
            .name_spelling
            .as_ref()
            .map(|spelling| (spelling.row(), spelling.col()));
        let of_the_param = |rule: String| Refused {
            rule,
            observed: name.to_string(),
            at,
        };
        if !fields.contains(&name) {
            return Err(of_the_param(format!(
                "<param name=\"{name}\"> names no field of the value the row {} encodes, the \
                 codec {}, whose fields are {}",
                action.event,
                value.codec,
                fields.join(", ")
            )));
        }
        if given.contains(&name) {
            return Err(of_the_param(format!(
                "the field {name} of the value the row {} encodes is given twice, and a value \
                 holds one of it",
                action.event
            )));
        }
        let wire = crate::forge::static_datamodel::WireParam::of_param(param);
        if wire.written.trim().is_empty() {
            return Err(of_the_param(format!(
                "<param name=\"{name}\"> gives the field no value: its expr, or the variable its \
                 location names, is the value the codec encodes"
            )));
        }
        given.push(name);
    }
    if let Some(missing) = fields.iter().find(|field| !given.contains(field)) {
        return Err(Refused {
            rule: format!(
                "no <param> gives the field {missing} of the value the row {} encodes, the \
                 codec {}: the codec encodes the value whole, so a send says every field of it",
                action.event, value.codec
            ),
            observed: action.event.clone(),
            at: None,
        });
    }
    Ok(kind)
}

/// Write on each send of `actions`, and of what they nest, the link it hands
/// its value to, in content run for `carried`.
fn bind(actions: &mut [Action], handles: &Handles, carried: &[Carried], kinds: &[LinkKind]) {
    for action in actions {
        if action.action_type == ACTION_TYPE {
            action.link_send = handles.named(action.targetexpr.trim(), carried, kinds).ok();
        }
        for nested in action.nested_blocks_mut() {
            bind(nested, handles, carried, kinds);
        }
    }
}

/// The rows `model` sends, each by its event, under the link it is a row of:
/// the link's position in [`SCXMLModel::link_kinds`], as [`resolve`] wrote it
/// on the statement.
pub fn rows_sent_over(model: &SCXMLModel) -> BTreeMap<usize, BTreeSet<String>> {
    let mut rows: BTreeMap<usize, BTreeSet<String>> = BTreeMap::new();
    for block in model.content_blocks() {
        for action in block.actions() {
            action.walk(&mut |action| {
                let sent = action
                    .link_send
                    .filter(|_| action.action_type == ACTION_TYPE);
                if let Some(kind) = sent {
                    rows.entry(kind).or_default().insert(action.event.clone());
                }
            });
        }
    }
    rows
}

/// The links `model` sends over, each by its position in
/// [`SCXMLModel::link_kinds`]: the links whose host registers a sender.
pub fn kinds_sent_over(model: &SCXMLModel) -> BTreeSet<usize> {
    rows_sent_over(model).into_keys().collect()
}

/// The function of a C11 machine's source each send of the row `event` over
/// the link imported as `alias` calls, `machine` the symbol every name of the
/// machine starts with: the alias as the machine's table names the link, and
/// the event as the link's own send of the row is named.
pub(crate) fn c11_send_fn(machine: &str, alias: &str, event: &str) -> String {
    format!(
        "{machine}_link_send_{}_{}",
        crate::filters::to_c11_lower_ident(alias.into()),
        crate::filters::to_snake_case(event.to_string())
    )
}

/// What a C11 machine names the document `document` by, which a link it
/// imports names and it does not import itself: the sibling convention every
/// import uses (`#include "<document>.h"`, `<document>_t`).
fn c11_sibling(document: &str) -> crate::forge::generator::ImportIdentity {
    crate::forge::generator::forge_import_identity(
        document,
        &crate::generator::Language::C11,
        false,
        &crate::ForgeCompileOptions::default(),
    )
}

/// The C11 type of the value the codec whose document names itself `codec`
/// encodes, which a send makes one of.
pub(crate) fn c11_value_type(codec: &str) -> String {
    c11_sibling(codec).member_type
}

/// One row a C11 machine sends over a link, as its templates write the
/// function each send of the row calls.
#[derive(Debug, Clone, serde::Serialize)]
pub struct C11LinkSentRow {
    /// The event the row's `<sce:outbound>` declares.
    pub event: String,
    /// The function of the machine's source a send of the row calls
    /// ([`c11_send_fn`]).
    pub send: String,
    /// The enumerator the link's header names the row by.
    pub outbound: String,
    /// The member of the link's sent value that points at the row's value.
    pub member: String,
    /// The type of the value the row's codec encodes.
    pub value: String,
    /// The statement as its failure names it ([`construct`]).
    pub construct: String,
}

/// One link a C11 machine sends over, as its templates write the sender its
/// host registers and what a failed send raises (docs/adr/0111, D3, as
/// amended 2026-12-08).
#[derive(Debug, Clone, serde::Serialize)]
pub struct C11LinkSender {
    /// The alias the document imports the link under.
    pub alias: String,
    /// The alias as a C identifier: the suffix of the function a host
    /// registers its sender by, and the name of the machine's table of the
    /// link.
    pub name: String,
    /// How many instances its table holds at once.
    pub capacity: u32,
    /// The line that includes the link's header, by the sibling convention
    /// every import uses.
    pub include: String,
    /// The link's type of one value of a row with the event it is sent for,
    /// which the sender is handed.
    pub sent: String,
    /// The link's type of what a send did, which the sender answers.
    pub result: String,
    /// The link names a transmit pool, so a send of it can find no free slot.
    pub pooled: bool,
    /// The rows the document sends, in the order the link declares them.
    pub rows: Vec<C11LinkSentRow>,
}

/// The links a C11 machine sends over, in the order the document imports
/// them, each with the rows the document sends; none for a document that
/// sends over no link. The machine includes each link's header and names its
/// types by the sibling convention every import uses. Two sends whose
/// functions the machine would name alike are refused by name.
pub fn c11_senders(
    model: &SCXMLModel,
    csym_prefix: &str,
) -> Result<Vec<C11LinkSender>, crate::forge::error::GenerateError> {
    let machine = format!("{csym_prefix}{}", model.name);
    let mut senders = Vec::new();
    let mut named: BTreeMap<String, String> = BTreeMap::new();
    for (index, events) in rows_sent_over(model) {
        let Some(kind) = model.link_kinds.get(index) else {
            continue;
        };
        let link = crate::filters::to_snake_case(kind.link.clone());
        let link_upper = link.to_uppercase();
        let mut rows = Vec::with_capacity(events.len());
        for row in kind
            .transmit
            .rows
            .iter()
            .filter(|row| events.contains(&row.event))
        {
            let statement = construct(&row.event);
            let value = row.value.as_ref().map_err(|why| {
                crate::forge::error::GenerateError::unsupported(format!(
                    "{statement}: a statechart says no value of the row {} of the link {}: \
                     {why} (docs/adr/0111, D3)",
                    row.event, kind.alias
                ))
            })?;
            let send = c11_send_fn(&machine, &kind.alias, &row.event);
            let sends = format!("{statement} over the link {}", kind.alias);
            if let Some(other) = named.insert(send.clone(), sends.clone()) {
                return Err(crate::forge::error::GenerateError::unsupported(format!(
                    "{other} and {sends}: a C11 machine names the function of both {send}; \
                     import one of the links under another alias (docs/adr/0111, D3)"
                )));
            }
            let constant = crate::forge::generator::c11_link_event_constant(&row.event);
            rows.push(C11LinkSentRow {
                event: row.event.clone(),
                send,
                outbound: format!("{link_upper}_OUTBOUND_{constant}"),
                member: crate::forge::generator::c11_link_value_member(&constant),
                value: c11_value_type(&value.codec),
                construct: statement,
            });
        }
        senders.push(C11LinkSender {
            alias: kind.alias.clone(),
            name: crate::filters::to_c11_lower_ident(kind.alias.as_str().into()),
            capacity: kind.capacity,
            include: c11_sibling(&kind.link).include_stmt,
            sent: format!("{link}_sent_t"),
            result: format!("{link}_send_result_t"),
            pooled: kind.transmit.pooled,
            rows,
        });
    }
    Ok(senders)
}

/// Judge each send over a link `model` writes against the links it imports,
/// and write on it the link it hands its value to ([`Action::link_send`]),
/// which the judge of its fields' values and each lane's lowering read. Run
/// once the links are read and their events typed. The first send refused, in
/// the order the document is written, is the one reported.
pub fn resolve(model: &mut SCXMLModel, diag_label: &str) -> Result<(), Located<ForgeError>> {
    let mut sends = false;
    for block in model.content_blocks() {
        for action in block.actions() {
            action.walk(&mut |action| sends |= action.action_type == ACTION_TYPE);
        }
    }
    if !sends {
        return Ok(());
    }
    let handles = Handles::of(model);
    for block in model.content_blocks_in_document_order() {
        let carried = handles.carried_by(block.transition().map(|t| t.event.as_str()));
        let mut refusal = None;
        for action in block.actions() {
            action.walk(&mut |action| {
                if refusal.is_none() && action.action_type == ACTION_TYPE {
                    refusal = judge(action, &handles, &carried, &model.link_kinds)
                        .err()
                        .map(|refused| (action, refused));
                }
            });
        }
        if let Some((action, refused)) = refusal {
            let written = action.source_location.as_ref();
            let (line, col) = match refused.at {
                Some((row, col)) => (Some(row), Some(col)),
                None => (
                    written.and_then(|location| location.line),
                    written.and_then(|location| location.col),
                ),
            };
            return Err(Located::new(
                ScxmlSemanticError::StaticDatamodelRule {
                    construct: construct(&action.event),
                    datamodel: Datamodel::SceStatic.as_str().to_string(),
                    rule: refused.rule,
                    state: block.state.to_string(),
                    observed: Some(refused.observed),
                }
                .into(),
                diag_label,
                line,
                col,
            ));
        }
    }
    let kinds = &model.link_kinds;
    for mut block in crate::model::content_blocks_mut(&mut model.states, &mut model.history_states)
    {
        let events = match &block.content {
            BlockContentMut::Transition(transition) => Some(transition.event.clone()),
            BlockContentMut::Actions(_) => None,
        };
        let carried = handles.carried_by(events.as_deref());
        bind(block.actions(), &handles, &carried, kinds);
    }
    Ok(())
}
