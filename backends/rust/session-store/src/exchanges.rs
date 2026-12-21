// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The requests an outbound HTTP exchange keeps (ADR 0150, D6; docs/SCE_HOST_FEATURES.md, section
//! 5): before its first attempt is sent, a host keeps the request it is about to send, with the
//! time of its clock, under the identity of the invocation, in the store that keeps the session's
//! checkpoints. A start under an identity that has a kept request is a repeat of that invocation
//! (a restore started it again, or the document started it again from a checkpoint older than the
//! first start), and the host sends the kept request, the same bytes, not the one the repeat hands
//! it; a start under an identity with none was never sent, since the keeping precedes the send.
//!
//! - **A request is kept once** ([`ExchangeStore::keep_request`]): a keep under an identity that
//!   holds one answers that one and writes nothing, so of two starts the first is kept, and a
//!   repeat learns that it is one in the transaction that decides it.
//! - **It is kept until its session is removed** ([`crate::Write::sessions`]), as a put-if's first
//!   result is: the host cannot tell when the end of an invocation (its result taken in, its
//!   cancellation) is durable, since a restore from a checkpoint saved before that end starts it
//!   again under its number, and a request it no longer found would be sent a second time. An
//!   identity is never reused: a session made again under its id holds another incarnation, and a
//!   start the document makes takes the next number.
//! - **The store never reads it**: the request is the host's bytes, which a sealing store seals
//!   (`sce_rust_crypto::sealed`). It holds no secret, since a credential is named and its header
//!   written at each attempt (ADR 0150, D5).

use crate::kv::Identity;
use crate::Failure;

/// A request an exchange kept before its first attempt was sent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeptRequest {
    /// The request as the host wrote it: what every attempt of the invocation sends.
    pub request: Vec<u8>,
    /// When the host kept it, in milliseconds since the Unix epoch by its clock: what the window
    /// a server keeps a key for is measured from.
    pub kept_ms: u64,
}

/// What a keep came to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Keeping {
    /// No request was kept under the identity, so none was sent under it: the one given is kept
    /// now, and this start is the first.
    Kept,
    /// A request was kept under the identity before, and is left as it was: this start is a repeat,
    /// which sends that request.
    Held(KeptRequest),
}

/// An identity as a listing of kept requests names it, owning what it holds
/// ([`ExchangeStore::requests_after`]). Its order is the order of the listing: by session, then
/// incarnation (none before any), then invoke, then start, each text by its UTF-8 bytes.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct KeptIdentity {
    /// The id of the session that started the invocation.
    pub session: String,
    /// The incarnation of the session's root, `None` for a session that holds none.
    pub incarnation: Option<[u8; 16]>,
    /// The `<invoke>`'s id.
    pub invoke: String,
    /// Which start of the `<invoke>` in the session it is, counted from 1.
    pub start: u64,
}

impl KeptIdentity {
    /// `identity`, owned.
    pub fn of(identity: &Identity<'_>) -> Self {
        Self {
            session: identity.session.to_string(),
            incarnation: identity.incarnation.copied(),
            invoke: identity.invoke.to_string(),
            start: identity.start,
        }
    }

    /// The identity this names.
    pub fn identity(&self) -> Identity<'_> {
        Identity {
            session: &self.session,
            incarnation: self.incarnation.as_ref(),
            invoke: &self.invoke,
            start: self.start,
        }
    }
}

/// Where a host keeps the requests of its outbound exchanges (module documentation).
pub trait ExchangeStore: Send + Sync {
    /// Keep `request` under `identity` ([`Keeping::Kept`]), unless a request is kept under it
    /// already, which is answered and left as it was ([`Keeping::Held`]); one transaction decides
    /// which.
    fn keep_request(
        &self,
        identity: &Identity<'_>,
        request: &KeptRequest,
    ) -> Result<Keeping, Failure>;

    /// The request kept under `identity`, or `None` for an identity under which none is.
    fn kept_request(&self, identity: &Identity<'_>) -> Result<Option<KeptRequest>, Failure>;

    /// At most `limit` of the requests the store keeps, with their identities, in the order of
    /// [`KeptIdentity`], each after `after` when it is given: how a pass over every kept request
    /// reads them a page at a time.
    fn requests_after(
        &self,
        after: Option<&KeptIdentity>,
        limit: usize,
    ) -> Result<Vec<(KeptIdentity, KeptRequest)>, Failure>;

    /// Replace the bytes of the request kept under `identity` with `request`, only while they are
    /// `held`, its time kept: `true` when it replaced them, `false` when the request is gone or
    /// holds other bytes. A re-seal pass writes a request sealed under another key again by it.
    fn reseal_request(
        &self,
        identity: &Identity<'_>,
        held: &[u8],
        request: &[u8],
    ) -> Result<bool, Failure>;
}
