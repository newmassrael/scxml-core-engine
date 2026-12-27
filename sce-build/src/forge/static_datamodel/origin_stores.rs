// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The places of a statechart that hold a text made of `_event.origin` and are
//! shorter than that text may come to (docs/adr/0116, the amendment of
//! 2026-12-28).
//!
//! An origin has no bound of the document's: it is an address of whoever sent the
//! event, so a store of one is checked as it runs, and one past its place's bound
//! fails there. A deployment knows more. Where instances of an open machine that
//! act for persons send to the machine, it knows how long their addresses may be,
//! and a device chooses its own id, so a place too short for one fails for some
//! device and no other. The document is therefore judged once more under that
//! length, and what the judge finds is the deployment's to refuse
//! (`mesh/topology-origin-past-bound`).
//!
//! Every text is bounded by the one analysis the other places of a statechart are
//! ([`crate::forge::text_bound`]), so `_event.origin + '/x'` needs two bytes more
//! and `c ? _event.origin : ''` what the origin does. A text the analysis bounds
//! without the origin's length reads none of it, and one it bounds with it no
//! better is a run-time fact as before.

use std::cell::RefCell;

use super::{judged, Judge, WireParam};
use crate::forge::text_bound::present_bound_of;
use crate::forge::type_ctx::{StaticEnum, StaticEnumSpelling};
use crate::forge::types::TypeCtx;
use crate::forge::value_path::{walk, Place, Step};
use crate::forge::value_type::{Bound, ValueType};
use crate::model::{Action, SCXMLModel};

/// The path of the address of whoever sent the event being processed.
const EVENT_ORIGIN: &str = "_event.origin";

/// A place that may not hold a text of the event's origin a statement puts into it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OriginStore {
    /// The state whose content the statement is in.
    pub state: String,
    /// The statement as a refusal names it, `<assign location="placer">`.
    pub statement: String,
    /// What it puts there, as written.
    pub written: String,
    /// The most bytes the place holds.
    pub holds: u32,
    /// The most bytes the text may come to.
    pub needs: u64,
}

/// What a judgement under a length of the origin keeps.
pub(super) struct Watch {
    /// The most bytes an origin may be.
    longest: u32,
    found: RefCell<Vec<OriginStore>>,
}

/// The places of `model` too short for a text a statement makes of an origin of up
/// to `longest` bytes, in document order; none for a document of another data
/// model, whose texts have no bound. `model` is a parsed document, so its own
/// judgement has passed and passes again.
pub fn origin_stores(model: &SCXMLModel, longest: u32) -> Vec<OriginStore> {
    let watch = Watch {
        longest,
        found: RefCell::default(),
    };
    let enums = StaticEnum::from_imports(&model.imported_enums, |alias, _| {
        StaticEnumSpelling::unlowered(alias)
    });
    let judgement = judged(model, &enums, &model.name, Some(&watch));
    debug_assert!(judgement.is_ok(), "a parsed document: {judgement:?}");
    watch.found.into_inner()
}

impl Judge<'_> {
    /// Keep each place `action` puts a text of the origin into that is shorter than
    /// the text may be, where the document is judged for them ([`Watch`]).
    pub(super) fn watch_origin_stores(&self, ctx: &TypeCtx<'_>, action: &Action, state: &str) {
        if self.watch.is_none() {
            return;
        }
        let location = action.location.trim();
        let target = || {
            self.scope
                .map_place(location)
                .and_then(Result::ok)
                .map(|held| held.place)
                .or_else(|| self.whole_place(ctx, location))
        };
        let store = |statement: String, place: Option<Place>, written: &str| {
            let holds = place.and_then(|place| text_bound_in(&place.ty));
            self.watch_origin_store(ctx, state, statement, holds, written);
        };
        match action.action_type.as_str() {
            "assign" => store(
                format!("<assign location=\"{location}\">"),
                target(),
                &action.expr,
            ),
            "sce_append" => store(
                format!("<sce:append target=\"{location}\">"),
                target().and_then(|list| list.element()),
                &action.expr,
            ),
            "sce_put" => {
                let held = target();
                let statement =
                    |part: &str| format!("the {part} of <sce:put target=\"{location}\">");
                store(
                    statement("key"),
                    held.as_ref().and_then(Place::map_key),
                    &action.key,
                );
                store(
                    statement("value"),
                    held.as_ref().and_then(Place::map_value),
                    &action.expr,
                );
            }
            "send" => {
                // A `<content expr>` names a record whose fields its own schema bounds,
                // and no field of one is the origin itself.
                for pair in action.payload_pairs(None) {
                    let wire = WireParam::of_param(&pair);
                    if wire.is_static_literal {
                        continue;
                    }
                    store(
                        wire.construct(&format!("<send event=\"{}\">", action.event)),
                        self.sent_field(action, wire.name),
                        wire.written,
                    );
                }
            }
            // No other statement puts a text it is given into a place: what a render,
            // a lift or a call is given is held to a declared bound, which the origin
            // has none of, and the rest write what no expression states or nothing.
            _ => {}
        }
    }

    /// Keep the place of `holds` bytes, where a statement of `state` puts `written`
    /// into it and `written` is a text of the origin that may be longer.
    pub(super) fn watch_origin_store(
        &self,
        ctx: &TypeCtx<'_>,
        state: &str,
        statement: String,
        holds: Option<u32>,
        written: &str,
    ) {
        let (Some(watch), Some(holds)) = (self.watch, holds) else {
            return;
        };
        let bound = |ctx: &TypeCtx<'_>| present_bound_of(written, ctx).ok()?.bounded();
        // A text bounded without it reads no origin.
        if bound(ctx).is_some() {
            return;
        }
        let mut knowing = ctx.clone();
        knowing
            .stated_lengths
            .insert(EVENT_ORIGIN, Bound::of(watch.longest));
        let Some(needs) = bound(&knowing).filter(|needs| *needs > u64::from(holds)) else {
            return;
        };
        watch.found.borrow_mut().push(OriginStore {
            state: state.to_string(),
            statement,
            written: written.trim().to_string(),
            holds,
            needs,
        });
    }

    /// The field `name` of the schema this document declares the event of the send
    /// `action` by.
    fn sent_field(&self, action: &Action, name: &str) -> Option<Place> {
        let (alias, _) = self
            .lift_schemas
            .iter()
            .find(|(_, schema)| !action.event.is_empty() && schema.event_name == action.event)?;
        let root = Place::of(ValueType::Record {
            alias: alias.clone(),
        });
        walk(Some(&self.scope.type_scope), &root, &[Step::Field(name)])
    }
}

/// The most bytes the text a place of type `ty` holds has, absent or not; `None`
/// for a place of another value.
fn text_bound_in(ty: &ValueType) -> Option<u32> {
    match ty {
        ValueType::Text { max } | ValueType::Regexp { max } | ValueType::Bytes { max } => {
            Some(max.max)
        }
        ValueType::Optional { elem } => text_bound_in(elem),
        ValueType::Scalar(_)
        | ValueType::Record { .. }
        | ValueType::Union { .. }
        | ValueType::List { .. }
        | ValueType::Map { .. }
        | ValueType::Set { .. }
        | ValueType::Decimal(_)
        | ValueType::Param { .. }
        | ValueType::JsonObject(_)
        | ValueType::Inductive { .. } => None,
    }
}
