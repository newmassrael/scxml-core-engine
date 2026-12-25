// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The value of `json_object[B, depth D, members K]` (docs/adr/0163, "Amendment (2026-12-25)"), as
//! a generated machine and its host name it: a JSON object of a shape the document does not know,
//! held as its canonical text.
//!
//! A machine built `--no-std` reads no event data as JSON text, so its host makes the value by
//! [`JsonObject::read_in`], in a [`Workspace`] it lends, and raises the event with it. With `std`,
//! `read` lends a room on the heap.

pub use sce_forge_runtime::json_object::{JsonObject, Refusal, Room, Workspace};

/// The value `text` says, or the first rule it breaks, read by the one reader of the type
/// ([`JsonObject::read_in`]) in a room on the heap as long as the text needs.
#[cfg(feature = "std")]
pub fn read<const B: usize, const D: usize, const K: usize, S: sce_portable_bytes::ListStorage>(
    text: &str,
) -> Result<JsonObject<B, D, K, S>, Refusal> {
    let mut room = sce_json_text::object::HeapRoom::new(text, B, D, K);
    JsonObject::read_in(text, room.room())
}

/// The canonical text of the value `text` says, or the first rule it breaks, by the same reader,
/// for a caller that holds the three bounds as numbers and no type of them: the record codec, which
/// reads a type's description.
#[cfg(feature = "record-cbor")]
pub(crate) fn canonical(
    text: &str,
    bytes: usize,
    depth: usize,
    members: usize,
) -> Result<String, Refusal> {
    let mut room = sce_json_text::object::HeapRoom::new(text, bytes, depth, members);
    let mut held = String::new();
    let read = room.room().read(text)?;
    match read.write(&mut held) {
        Ok(()) => Ok(held),
        Err(never) => match never {},
    }
}
