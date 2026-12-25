// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A field that holds a JSON object of a shape no schema declares, `json_object[B, depth D,
//! members K]` (docs/adr/0163, "Amendment (2026-12-25)", A4), read out of a delivery and out of
//! the text a `<sce:lift>` reads.
//!
//! How deep the field's part nests is judged first, over the brackets alone, before the text is
//! read as JSON: the reader of the whole text meets a bound of its own while it parses, before any
//! field is read, so without the scan a part nested past the field's bound and past that one as
//! well would be refused for the second. The value is then read by the one reader of the type
//! ([`crate::json_object::read`]).

use sce_portable_bytes::ListStorage;

use super::{
    log_lift, scan_too_deep, PayloadFields, PayloadRecord, PayloadRefusal, PayloadValue,
    RefusalCode, ScanLevel, DELIVERY_PATH_BOUND,
};
use crate::json::{Value, MAX_DEPTH};
use crate::json_object::{JsonObject, Refusal};

/// One step of the way from a text's outermost container to a field.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Way {
    /// The member of an object by this name.
    Member(&'static str),
    /// Each element of an array.
    Each,
}

/// Where a value of a schema holds a `json_object`, and the levels its type declares, which the
/// scan of a text's brackets holds that part to. The generator writes the places of a schema.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct JsonPlace {
    /// The way to the field, from the outermost container in.
    pub way: &'static [Way],
    /// The most levels of the value, the object itself being the first.
    pub depth: u32,
}

/// The most containers that may stand open in the part a container about to open starts, and the
/// bound that part has, where the container stands at one of `places`; `open` is what it stands
/// in.
pub(super) fn depth_here(places: &[JsonPlace], open: &[ScanLevel<'_>]) -> Option<(usize, usize)> {
    places
        .iter()
        .find(|place| leads_here(place.way, open))
        .map(|place| {
            let depth = place.depth as usize;
            (open.len() + depth, depth)
        })
}

/// Whether `way` is the way `open` stands on.
fn leads_here(way: &[Way], open: &[ScanLevel<'_>]) -> bool {
    way.len() == open.len()
        && way.iter().zip(open).all(|(step, level)| match step {
            Way::Each => level.array,
            Way::Member(name) => {
                !level.array
                    && matches!(
                        level.member.map(crate::json::parse),
                        Some(Ok(Value::Text(said))) if said == *name
                    )
            }
        })
}

/// Hold a delivery's `data` to the depths of the JSON values it carries, before it is read: the
/// refusal of the first container that stands past the depth of the part of `places` it is in, or
/// past the depth any JSON text is read to ([`MAX_DEPTH`]) elsewhere. It says nothing else of the
/// text, which [`PayloadFields::decode`] reads next.
pub fn held_to_depths(data: &str, places: &[JsonPlace]) -> Result<(), PayloadRefusal> {
    match scan_too_deep(data, MAX_DEPTH, places, DELIVERY_PATH_BOUND) {
        None => Ok(()),
        Some((pointer, bound)) => Err(too_deep("the event's data", pointer, bound)),
    }
}

/// [`lift_record`](super::lift_record) for a schema that holds a JSON value at each of `places`,
/// whose part of the text is held to that value's own depth and the rest to `depth`, the levels
/// the schema's own values have.
pub fn lift_record_holding<T>(
    text: &str,
    schema: &str,
    depth: u32,
    places: &[JsonPlace],
    path_bound: u32,
    defaults: Option<&str>,
    read: impl FnOnce(&PayloadRecord<'_>) -> Result<T, PayloadRefusal>,
) -> Result<T, PayloadRefusal> {
    let lifted = lift_holding(text, depth, places, path_bound, defaults)
        .and_then(|fields| read(&fields.record()));
    log_lift("record", schema, &lifted);
    lifted
}

/// [`lift_value`](super::lift_value) for a value that holds a JSON value at each of `places`, held
/// to its depths as [`lift_record_holding`] holds a record.
pub fn lift_value_holding<T>(
    text: &str,
    schema: &str,
    depth: u32,
    places: &[JsonPlace],
    path_bound: u32,
    read: impl FnOnce(&PayloadValue<'_>) -> Result<T, PayloadRefusal>,
) -> Result<T, PayloadRefusal> {
    let lifted = lift_holding(text, depth, places, path_bound, None).and_then(|fields| {
        let object = Value::Object(fields.fields);
        read(&PayloadValue {
            value: &object,
            path: String::new(),
            pointer: String::new(),
        })
    });
    log_lift("value", schema, &lifted);
    lifted
}

/// The fields of `text`, held to its depths and then read as a lift reads it
/// ([`PayloadFields::lift`]).
fn lift_holding(
    text: &str,
    depth: u32,
    places: &[JsonPlace],
    path_bound: u32,
    defaults: Option<&str>,
) -> Result<PayloadFields, PayloadRefusal> {
    if let Some((pointer, bound)) = scan_too_deep(text, depth as usize, places, path_bound) {
        return Err(too_deep("the text", pointer, bound));
    }
    // Every container is within the bound of its part, and the build refuses a type whose parts
    // together nest past the depth a JSON text is read to, so the lift's own scan finds nothing.
    PayloadFields::lift(text, MAX_DEPTH as u32, path_bound, defaults)
}

fn too_deep(what: &str, pointer: String, bound: usize) -> PayloadRefusal {
    PayloadRefusal::new(
        RefusalCode::TooDeep,
        pointer,
        format!("{what} opens a container deeper than the {bound} levels its type holds there"),
    )
    .with_bound(bound)
}

/// The class of a refusal of the reader.
fn code(refusal: Refusal) -> RefusalCode {
    match refusal {
        Refusal::NotJson => RefusalCode::NotJson,
        Refusal::Null => RefusalCode::NullNotOptional,
        Refusal::WrongKind => RefusalCode::WrongKind,
        Refusal::TooDeep { .. } => RefusalCode::TooDeep,
        Refusal::TooMany { .. } => RefusalCode::TooMany,
        Refusal::TooLong { .. } => RefusalCode::TooLong,
        Refusal::OutOfRange => RefusalCode::OutOfRange,
        Refusal::NulInText => RefusalCode::NulInText,
    }
}

impl PayloadValue<'_> {
    /// A JSON object of a shape no schema declares, held to the bounds of its type as its
    /// canonical text. A refusal names this value: no name below it is one the schema declares.
    pub fn json_object<const B: usize, const D: usize, const K: usize, S: ListStorage>(
        &self,
    ) -> Result<JsonObject<B, D, K, S>, PayloadRefusal> {
        if !matches!(self.value, Value::Object(_)) {
            return Err(self.wrong_kind("is not a JSON object"));
        }
        // Each number of the value read is in the spelling it was written in, so the text the
        // reader has says what the sender's did.
        crate::json_object::read(&crate::json::write(self.value)).map_err(|refusal| {
            let refused = self.refuse(code(refusal), &refusal.to_string());
            match refusal.bound() {
                Some(bound) => refused.with_bound(bound),
                None => refused,
            }
        })
    }
}
