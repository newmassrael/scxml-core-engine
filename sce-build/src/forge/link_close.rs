// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! The machine's close of an instance of a link (docs/adr/0111, D3, as
//! amended 2026-12-14): `<sce:link-close link="H"/>` asks the host to close
//! the instance the handle place `H` names once what it armed is taken, and
//! `armed="discard"` asks it closed at once, what it armed returned unsent;
//! `<sce:link-close every="A"/>` asks so of each instance of the link the
//! document imports as `A`. It is the model's `MachineClose`
//! (`docs/formal/LinkChannel.tla`): an instance is asked once, while the
//! machine may use it, and from then on a send over it is refused as one over
//! a closed instance; the host completes the ask by its close, whose `closed`
//! carries the machine's reason.
//!
//! - **Its shape** is held where the document's imports are resolved
//!   ([`resolve`]): exactly one of `link` and `every` is written, `armed`
//!   says `discard` where it is written, `link` is a handle place
//!   (`crate::forge::link_handle`) and `every` the alias of a link the
//!   document imports.
//! - **The host is told** by the dialer it registers for the link, the
//!   channel an unclaimed close tells it by; a close of a link no host serves
//!   a dialer for raises `error.execution` and asks nothing.
//!
//! Each refusal is `scxml/static-datamodel-rule`, where the statement, or the
//! attribute of it refused, is written.

use std::collections::BTreeSet;

use crate::forge::error::{ForgeError, Located};
use crate::forge::link_handle::{Carried, Handles};
use crate::model::{Action, BlockContentMut, Datamodel, LinkKind, SCXMLModel};
use crate::scxml_semantic::ScxmlSemanticError;

/// What the document's readers hold a close of a link as
/// ([`crate::model::Action::TAGS`]).
pub const ACTION_TYPE: &str = "sce_link_close";

/// The element a close of a link is written as.
pub const ELEMENT: &str = "<sce:link-close>";

/// The one value `armed` says: what the instance armed is returned unsent.
pub const DISCARD: &str = "discard";

/// How the machine asks an instance closed: the reason the instance's
/// `closed` carries (`sce:std/link/close_reason.scxml`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CloseHow {
    /// Once what the instance armed is taken: `asked`.
    Asked,
    /// At once, what it armed returned unsent: `discarded`.
    Discarded,
}

impl CloseHow {
    /// How `action`, a close of a link, asks.
    pub fn of(action: &Action) -> Self {
        if action.armed.trim() == DISCARD {
            Self::Discarded
        } else {
            Self::Asked
        }
    }

    /// The reason's name in `sce:std/link/close_reason.scxml`, which the run
    /// trace's step says as its `how`.
    pub fn name(self) -> &'static str {
        match self {
            Self::Asked => "asked",
            Self::Discarded => "discarded",
        }
    }
}

/// `action`, a close of a link, as a refusal or a failure names it: the
/// element with the attribute that names what it closes.
pub fn construct(action: &Action) -> String {
    let link = action.location.trim();
    if link.is_empty() {
        format!("<sce:link-close every=\"{}\">", action.target.trim())
    } else {
        format!("<sce:link-close link=\"{link}\">")
    }
}

/// Why a close is refused, and where: the attribute the refusal stands at,
/// where it is of one, and otherwise the statement.
struct Refused {
    rule: String,
    observed: String,
    at: Option<(u32, u32)>,
}

/// The link `action`, a close of one, closes an instance of, in content run
/// for `carried`; or why the close is refused.
fn judge(
    action: &Action,
    handles: &Handles,
    carried: &[Carried],
    kinds: &[LinkKind],
) -> Result<usize, Refused> {
    let at = |attribute: &str| {
        action
            .spellings
            .get(attribute)
            .map(|spelling| (spelling.row(), spelling.col()))
    };
    let (link, every) = (action.location.trim(), action.target.trim());
    let armed = action.armed.trim();
    if !armed.is_empty() && armed != DISCARD {
        return Err(Refused {
            rule: format!(
                "armed says {DISCARD} where it is written: the instance is closed at once and \
                 what it armed returned unsent; a close that writes no armed is closed once what \
                 it armed is taken (docs/adr/0111, D3)"
            ),
            observed: armed.to_string(),
            at: at("armed"),
        });
    }
    match (link.is_empty(), every.is_empty()) {
        (false, false) => Err(Refused {
            rule: "a close names one instance by link or every instance of a link by every, \
                   and not both (docs/adr/0111, D3)"
                .to_string(),
            observed: every.to_string(),
            at: at("every"),
        }),
        (true, true) => Err(Refused {
            rule: "a close names the instance it closes by link, a handle the machine holds, \
                   or the link every instance of which it closes by every, the alias the \
                   document imports it under (docs/adr/0111, D3)"
                .to_string(),
            observed: "link-close".to_string(),
            at: None,
        }),
        (false, true) => handles
            .named(link, carried, kinds, "link")
            .map_err(|rule| Refused {
                rule,
                observed: link.to_string(),
                at: at("link"),
            }),
        (true, false) => kinds
            .iter()
            .position(|kind| kind.alias == every)
            .ok_or_else(|| {
                let imported: Vec<&str> = kinds.iter().map(|kind| kind.alias.as_str()).collect();
                Refused {
                    rule: format!(
                        "every names the alias of a link the document imports \
                         (<sce:import kind=\"link\" as>), and {}",
                        if imported.is_empty() {
                            "it imports none".to_string()
                        } else {
                            format!("it imports {}", imported.join(", "))
                        }
                    ),
                    observed: every.to_string(),
                    at: at("every"),
                }
            }),
    }
}

/// Write on each close of `actions`, and of what they nest, the link it
/// closes an instance of, in content run for `carried`.
fn bind(actions: &mut [Action], handles: &Handles, carried: &[Carried], kinds: &[LinkKind]) {
    for action in actions {
        if action.action_type == ACTION_TYPE {
            action.link_close = judge(action, handles, carried, kinds).ok();
        }
        for nested in action.nested_blocks_mut() {
            bind(nested, handles, carried, kinds);
        }
    }
}

/// The links `model` closes an instance of, each by its position in
/// [`SCXMLModel::link_kinds`], as [`resolve`] wrote it on the statement:
/// the links whose host registers a dialer the machine tells each ask to.
pub fn kinds_closed(model: &SCXMLModel) -> BTreeSet<usize> {
    let mut kinds = BTreeSet::new();
    for block in model.content_blocks() {
        for action in block.actions() {
            action.walk(&mut |action| {
                if action.action_type == ACTION_TYPE {
                    kinds.extend(action.link_close);
                }
            });
        }
    }
    kinds
}

/// The function of a C11 machine's source each close of the link imported as
/// `alias` calls, `machine` the symbol every name of the machine starts
/// with.
pub(crate) fn c11_close_fn(machine: &str, alias: &str) -> String {
    format!(
        "{machine}_link_close_{}",
        crate::member_spelling::to_c11_lower_ident(alias.into())
    )
}

/// Judge each close of a link `model` writes against the links it imports,
/// and write on it the link it closes an instance of ([`Action::link_close`]),
/// which each lane's lowering reads. Run once the links are read and their
/// events typed. The first close refused, in the order the document is
/// written, is the one reported.
pub fn resolve(model: &mut SCXMLModel, diag_label: &str) -> Result<(), Located<ForgeError>> {
    let mut closes = false;
    for block in model.content_blocks() {
        for action in block.actions() {
            action.walk(&mut |action| closes |= action.action_type == ACTION_TYPE);
        }
    }
    if !closes {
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
                    construct: ELEMENT.to_string(),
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
