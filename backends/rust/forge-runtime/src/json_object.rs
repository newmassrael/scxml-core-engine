// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The value of `json_object[B, depth D, members K]` (docs/adr/0163, "Amendment (2026-12-25)"):
//! a JSON object of a shape the document does not know, held as its canonical text and nothing
//! else.
//!
//! [`JsonObject::read_in`] is the one way a value is made of a text, so one that exists is a value
//! of its type. It reads in a [`Room`] its caller lends: a [`Workspace`] sized by the three bounds,
//! where there is no heap, or a room on the heap, sized by the text. A machine built `--no-std`
//! reads no event data as JSON text, so its host makes the value here and raises the event with it:
//!
//! ```
//! use sce_forge_runtime::json_object::{JsonObject, Workspace};
//! use sce_forge_runtime::portable::Inline;
//!
//! let mut workspace = Workspace::<64, 4, 8>::new();
//! let extra: JsonObject<64, 4, 8, Inline> =
//!     JsonObject::read_in(r#"{ "due": 1.0, "at": [2, 1] }"#, workspace.room()).unwrap();
//! assert_eq!(extra.as_str(), r#"{"at":[2,1],"due":1}"#);
//! assert_eq!(extra.member("due"), Some("1"));
//! ```

use core::fmt;

use sce_portable_bytes::{CapacityExceeded, Fits, ListStorage, SceString};

use crate::grammar::Place;

pub use sce_json_text::object::{Refusal, Room, Workspace};

/// A JSON object of at most `B` bytes of canonical text, `D` levels and `K` members, kept in the
/// storage `S`.
///
/// It is its canonical text (`ARCHITECTURE.md`, "JSON Object Key Order", "JSON Text" and "JSON
/// Number Text"), so two values are equal exactly when they say one thing: `{"a":1.0,"b":2}` and
/// `{"b":2,"a":1}` are one value. It has no default and is written by no literal: a value comes from
/// a text, or from another value.
#[repr(transparent)]
pub struct JsonObject<const B: usize, const D: usize, const K: usize, S: ListStorage>(
    SceString<B, S>,
);

impl<const B: usize, const D: usize, const K: usize, S: ListStorage> JsonObject<B, D, K, S> {
    /// The most UTF-8 bytes of a value's canonical text.
    pub const BYTES: usize = B;
    /// The most levels of a value, the object itself being the first.
    pub const DEPTH: usize = D;
    /// The most members of a value, those of every object of it together.
    pub const MEMBERS: usize = K;

    /// The value `text` says, white space around it aside, or the first rule it breaks, in the
    /// order of the text ([`Room::read`]). The value is held to its own bounds and to the lengths of
    /// `room`, so a caller lends a room no shorter than a value of `text` needs: a
    /// [`Workspace`] of the same three bounds always is.
    pub fn read_in(text: &str, room: Room<'_>) -> Result<Self, Refusal> {
        let Room {
            bytes,
            frames,
            spans,
        } = room;
        let (byte_count, frame_count, span_count) = (bytes.len(), frames.len(), spans.len());
        let value = Room {
            bytes: &mut bytes[..byte_count.min(B)],
            frames: &mut frames[..frame_count.min(D)],
            spans: &mut spans[..span_count.min(K)],
        }
        .read(text)?;
        let mut held = SceString::new();
        match value.write(&mut Place(&mut held)) {
            Ok(()) => Ok(Self(held)),
            // The room held the text in at most `B` bytes, so this one does.
            Err(CapacityExceeded) => Err(Refusal::TooLong { bytes: B }),
        }
    }

    /// The value whose canonical text `text` is, or `None` where it is longer than `B`. For the
    /// parts of this crate that keep a value's text apart from its type and hand back what a value
    /// gave them: nothing here reads the text again, so no text of another source comes this way.
    #[cfg(feature = "view-maintenance")]
    pub(crate) fn of_its_text(text: &str) -> Option<Self> {
        SceString::from_text(text).ok().map(Self)
    }

    /// The canonical text.
    pub fn as_str(&self) -> &str {
        self.0.as_str()
    }

    /// The canonical text of the member `name` at the first level, or `None` where the object has
    /// none. A member that is JSON `null` is the text `null`, and one that is the string "null" the
    /// text `"null"` with its quotation marks, so the three are three answers.
    pub fn member(&self, name: &str) -> Option<&str> {
        sce_json_text::object::member(self.as_str(), name)
    }

    /// Whether the object holds every member of `part` at its first level, each whole and equal, as
    /// [`Self::member`] of the two answers one text; an empty `part` is held by every object.
    pub fn contains<const C: usize, const E: usize, const L: usize, R: ListStorage>(
        &self,
        part: &JsonObject<C, E, L, R>,
    ) -> bool {
        sce_json_text::object::contains(self.as_str(), part.as_str())
    }

    /// The value `from` at bounds each at least its own, whatever the storage of either. The fit
    /// is a build error where it does not hold ([`Fits`]), so the copy is whole and never refused.
    pub fn widened<const C: usize, const E: usize, const L: usize, R: ListStorage>(
        from: &JsonObject<C, E, L, R>,
    ) -> Self {
        let () = Fits::<E, D>::OK;
        let () = Fits::<L, K>::OK;
        Self(SceString::widened(&from.0))
    }

    /// The same value, at the same bounds, in the storage `R`.
    pub fn into_storage<R: ListStorage>(self) -> JsonObject<B, D, K, R> {
        JsonObject(self.0.into_storage())
    }
}

impl<const B: usize, const D: usize, const K: usize, S: ListStorage> Clone
    for JsonObject<B, D, K, S>
{
    fn clone(&self) -> Self {
        Self(self.0.clone())
    }

    fn clone_from(&mut self, source: &Self) {
        self.0.clone_from(&source.0);
    }
}

/// Two values are equal when their canonical texts are the same bytes, whatever the bounds and the
/// storage of each.
impl<
        const B: usize,
        const D: usize,
        const K: usize,
        S: ListStorage,
        const C: usize,
        const E: usize,
        const L: usize,
        R: ListStorage,
    > PartialEq<JsonObject<C, E, L, R>> for JsonObject<B, D, K, S>
{
    fn eq(&self, other: &JsonObject<C, E, L, R>) -> bool {
        self.as_str() == other.as_str()
    }
}

impl<const B: usize, const D: usize, const K: usize, S: ListStorage> Eq for JsonObject<B, D, K, S> {}

/// The canonical text, as a machine logs the value.
impl<const B: usize, const D: usize, const K: usize, S: ListStorage> fmt::Debug
    for JsonObject<B, D, K, S>
{
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// The canonical text.
impl<const B: usize, const D: usize, const K: usize, S: ListStorage> fmt::Display
    for JsonObject<B, D, K, S>
{
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// The canonical text of the value `held` holds, or `None` where it holds none: what two optional
/// values are compared by, whatever the bounds of each. Two absent values are equal, and an absent
/// one equals no present one.
pub fn text<const B: usize, const D: usize, const K: usize, S: ListStorage>(
    held: &Option<JsonObject<B, D, K, S>>,
) -> Option<&str> {
    held.as_ref().map(JsonObject::as_str)
}

#[cfg(test)]
mod tests {
    use super::{text, JsonObject, Refusal, Room, Workspace};
    use sce_json_text::object::{Frame, Span};
    use sce_portable_bytes::Inline;

    type Held = JsonObject<32, 3, 4, Inline>;

    fn held(text: &str) -> Result<Held, Refusal> {
        Held::read_in(text, Workspace::<32, 3, 4>::new().room())
    }

    /// A value is its canonical text, and equality is that of what is said, whatever the bounds.
    #[test]
    fn a_value_is_its_canonical_text_and_equal_by_what_it_says() {
        let value = held(r#"{"b":[1.0],"a":2e0}"#).expect("a value");
        assert_eq!(value.as_str(), r#"{"a":2,"b":[1]}"#);
        assert_eq!(
            value,
            held(r#"{ "a" : 2, "b" : [ 1 ] }"#).expect("the same")
        );
        assert_ne!(value, held(r#"{"a":2,"b":[2]}"#).expect("another"));
        let wider: JsonObject<64, 4, 8, Inline> = JsonObject::widened(&value);
        assert_eq!(wider, value);
        assert_eq!(wider.member("b"), Some("[1]"));
        assert_eq!(wider.member("c"), None);
        let part = held(r#"{"b":[1.0]}"#).expect("a part of it");
        assert!(wider.contains(&part) && value.contains(&part) && !part.contains(&value));
        assert!(!wider.contains(&held(r#"{"b":[]}"#).expect("no part of it")));
        assert_eq!(value.clone(), value);
    }

    /// Optional values of two bounds are compared by the text of each, an absent one equal to
    /// another absent one alone.
    #[test]
    fn an_optional_value_is_read_as_its_text() {
        let some = held(r#"{"a":1}"#).ok();
        let wider: Option<JsonObject<64, 4, 8, Inline>> = some.as_ref().map(JsonObject::widened);
        let none: Option<Held> = None;
        assert_eq!(text(&some), Some(r#"{"a":1}"#));
        assert_eq!(text(&some), text(&wider));
        assert_eq!(text(&none), None);
        assert_ne!(text(&some), text(&none));
    }

    /// The type's bounds hold in a longer room, which so cannot make a value past them.
    #[test]
    fn a_value_is_held_to_its_type_in_a_longer_room() {
        let mut long = Workspace::<256, 8, 16>::new();
        let mut read = |text| Held::read_in(text, long.room()).map(|_| ());
        assert_eq!(read(r#"{"a":[{"b":1}]}"#), Ok(()));
        assert_eq!(
            read(r#"{"a":[{"b":[]}]}"#),
            Err(Refusal::TooDeep { depth: 3 })
        );
        assert_eq!(
            read(r#"{"a":1,"b":2,"c":3,"d":4,"e":5}"#),
            Err(Refusal::TooMany { members: 4 })
        );
        assert_eq!(
            read(r#"{"a":"0123456789012345678901234"}"#),
            Err(Refusal::TooLong { bytes: 32 })
        );
        let mut bytes = [0; 8];
        let short = Room {
            bytes: &mut bytes,
            frames: &mut [Frame::EMPTY; 1],
            spans: &mut [Span::EMPTY; 1],
        };
        assert_eq!(
            Held::read_in(r#"{"a":123}"#, short).map(|_| ()),
            Err(Refusal::TooLong { bytes: 8 })
        );
    }
}
