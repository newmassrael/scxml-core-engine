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
//! gives what holds it a grant of its own (D4). What an `<invoke>` asks a host crosses in transit
//! too, and so does what the host completes it with. The done data of a final state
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

use std::fmt;
use std::sync::Arc;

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

    /// The host completed an invocation of `session` with a reference to `blob`: it
    /// crossed, and is the session's to take in. Until the write that keeps the
    /// session past the invocation the host holds it for that.
    fn brought(&self, session: &str, blob: &BlobInTransit);

    /// How many bytes the blobs of `session` have together, each once, those it is
    /// still to take in among them (docs/adr/0150, D2) and `more` too.
    fn usage(&self, session: &str, more: Option<&BlobInTransit>) -> u64;

    /// End the grant `session` has of `blob`, with the write that keeps the session
    /// next; whether it had one. What its variables still say of the blob names
    /// nothing from now on.
    fn release(&self, session: &str, blob: &BlobInTransit) -> bool;
}

/// What a host that serves an invocation may ask of the blobs of the session that
/// started it ([`HostInvokeRequest::blobs`](crate::HostInvokeRequest::blobs)).
#[derive(Clone)]
pub struct SessionBlobs {
    door: Arc<dyn BlobDoor>,
    session: String,
}

impl SessionBlobs {
    /// Those of `session`, whose references pass `door`.
    pub fn new(door: Arc<dyn BlobDoor>, session: &str) -> Self {
        Self {
            door,
            session: session.to_string(),
        }
    }

    /// How many bytes the session's blobs would have with `blob` among them: what a
    /// host holds to the bound its deployment gives a session.
    pub fn usage_with(&self, blob: &BlobInTransit) -> u64 {
        self.door.usage(&self.session, Some(blob))
    }

    /// End the grant the session has of `blob` ([`BlobDoor::release`]).
    pub fn release(&self, blob: &BlobInTransit) -> bool {
        self.door.release(&self.session, blob)
    }
}

impl fmt::Debug for SessionBlobs {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SessionBlobs")
            .field("session", &self.session)
            .finish_non_exhaustive()
    }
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
