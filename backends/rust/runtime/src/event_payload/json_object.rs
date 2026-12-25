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
    log_lift, scan_too_deep, text_end, PayloadFields, PayloadRecord, PayloadRefusal, PayloadValue,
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
    /// The object the way stands at, where it is a union of this case: its member `tag` holds
    /// the text `variant`. It is no container of its own: a case's fields lie beside the tag.
    /// Two cases may each hold a field of one name, of two types, so the tag alone says which
    /// depth the part under that name is held to, wherever in the object it is written.
    Case {
        /// The name the union's tag is written under.
        tag: &'static str,
        /// The variant the case is for.
        variant: &'static str,
    },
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
/// in, containers of `text`.
pub(super) fn depth_here<'t>(
    places: &[JsonPlace],
    text: &'t str,
    open: &mut [ScanLevel<'t>],
) -> Option<(usize, usize)> {
    let place = places
        .iter()
        .find(|place| leads_here(place.way, open) && cases_hold(place.way, text, open))?;
    let depth = place.depth as usize;
    Some((open.len() + depth, depth))
}

/// Whether `way` is the way `open` stands on, whatever the cases of the unions on it.
fn leads_here(way: &[Way], open: &[ScanLevel<'_>]) -> bool {
    let mut levels = open.iter();
    way.iter().all(|step| match step {
        Way::Case { .. } => true,
        Way::Each => levels.next().is_some_and(|level| level.array),
        Way::Member(name) => levels
            .next()
            .is_some_and(|level| !level.array && says(level.member, name)),
    }) && levels.next().is_none()
}

/// Whether each union on `way`, which leads to where `open` stands, is of the case it names.
fn cases_hold<'t>(way: &[Way], text: &'t str, open: &mut [ScanLevel<'t>]) -> bool {
    let mut levels = open.iter_mut().peekable();
    way.iter().all(|step| match step {
        Way::Member(_) | Way::Each => levels.next().is_some(),
        Way::Case { tag, variant } => levels.peek_mut().is_some_and(|level| {
            let inside = level.inside;
            let said = *level.tag.get_or_insert_with(|| tag_of(text, inside, tag));
            says(said, variant)
        }),
    })
}

/// Whether `written`, the text of a JSON string as it stands with its quotes, says `said`. A
/// text longer than any spelling of `said` is not read: a container is asked for at each one
/// opened, and a name as long as the whole text would be read again at every one.
fn says(written: Option<&str>, said: &str) -> bool {
    // The longest spelling writes each byte as one escape of six.
    let longest = 2 + 6 * said.len();
    written.is_some_and(|written| {
        written.len() <= longest
            && matches!(crate::json::parse(written), Ok(Value::Text(text)) if text == said)
    })
}

/// The string the member `tag` holds of the object of `text` whose inside starts at `inside`, as
/// it is written; `None` where the object has no such member, or one that is no string, which the
/// reader of the union refuses.
fn tag_of<'t>(text: &'t str, inside: usize, tag: &str) -> Option<&'t str> {
    let bytes = text.as_bytes();
    let (mut last, mut member) = (None, None);
    let mut within = 0usize;
    let mut at = inside;
    while at < bytes.len() {
        match bytes[at] {
            b'"' => {
                let start = at;
                at = text_end(bytes, start)?;
                if within == 0 {
                    let written = &text[start..=at];
                    if says(member, tag) {
                        return Some(written);
                    }
                    last = Some(written);
                }
            }
            b':' if within == 0 => member = last.take(),
            b',' if within == 0 => (last, member) = (None, None),
            b'{' | b'[' => within += 1,
            b'}' | b']' => within = within.checked_sub(1)?,
            _ => {}
        }
        at += 1;
    }
    None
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
