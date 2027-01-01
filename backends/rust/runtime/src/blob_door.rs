// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The door a reference to a blob passes where it leaves a session and where one
//! takes it in (docs/adr/0153, D3).
//!
//! A reference names its blob by a handle, which is the grant of the one session
//! that holds it and says nothing to another. So what crosses names the blob
//! itself: where a `<send>` is executed, each reference of its event is held to
//! the grants of the session that says it and written **in transit**, its
//! `handle` empty and its `size` and `sha256` the store's; and where a session
//! takes the event off a queue, each is given the handle that session holds the
//! blob by. What waits between the two, a queue, a delayed send, an envelope and
//! an entry of the journal among them, holds the form in transit, and the host
//! gives what holds it a grant of its own (D4). The done data of a final state
//! and the values an `<invoke>` starts a child with carry no record, so no
//! reference crosses there.
//!
//! The form in transit is data like any other, so one proves nothing: a sender
//! whose document has no schema of the event may write the digest of a blob it
//! never held. What lets a session take a blob in is the door's own knowledge
//! that it crossed ([`BlobDoor::take`]).
//!
//! A machine reads no reference in transit: an event is bound as `_event` after
//! it passed the door. One whose host opened none (a test, a tool) passes every
//! reference as it is.

#![cfg(feature = "std")]

/// What a host knows of the blobs the sessions of one tree hold.
pub trait BlobDoor: Send + Sync {
    /// The blob the grant `handle` of `session` names; `None` where the session
    /// holds no such grant.
    fn held(&self, session: &str, handle: &str) -> Option<BlobInTransit>;

    /// The handle `session` holds `blob` by from now on; `None` where nothing says
    /// that it crossed to this tree: no session of the tree held it where it left
    /// ([`held`](Self::held) answered it), and no carrier the tree took in, a
    /// queue's envelope or a send that waited, holds a grant of it.
    fn take(&self, session: &str, blob: &BlobInTransit) -> Option<String>;
}

/// A blob as a reference in transit names it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BlobInTransit {
    /// How many bytes it has.
    pub size: u64,
    /// The SHA-256 of them, in lowercase hexadecimal.
    pub sha256: String,
}

/// Why a reference does not pass the door: it names a blob its holder has no
/// grant of, or one written by hand.
pub(crate) const NO_GRANT: &str = "a reference names a blob the session holds no grant of";
