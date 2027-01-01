// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The requests an outbound HTTP exchange keeps (ADR 0150, D6; docs/SCE_HOST_FEATURES.md, section
//! 5): before its first attempt is sent, a host keeps the request it is about to send, with the
//! time of its clock, under the identity of the operation, in the store that keeps the session's
//! checkpoints. A start under an identity that has a kept request is a repeat of that operation
//! (a restore started it again, or the document started it again from a checkpoint older than the
//! first start), and the host sends the kept request, the same bytes, not the one the repeat hands
//! it; a start under an identity with none was never sent, since the keeping precedes the send.
//!
//! - **An operation is an invocation or a fact's** ([`OperationIdentity`]): an exchange a document
//!   starts is named by its invocation, and one a follower's call of a seam makes for the entry of a
//!   journal it carries out is named by the entry (ADR 0243, D6), which every start of the call for
//!   that entry shares, a session made again's as well.
//! - **A request is kept once** ([`ExchangeStore::keep_request`]): a keep under an identity that
//!   holds one answers that one and writes nothing, so of two starts the first is kept, and a
//!   repeat learns that it is one in the transaction that decides it.
//! - **An invocation's is kept until its end is durable** ([`crate::Write::over`]): a restore from a
//!   checkpoint saved before that end starts it again under its number, and a request it no longer
//!   found would be sent a second time, so the write of the first checkpoint that holds the
//!   invocation running no more is the one that deletes it, or the one that removes the session
//!   ([`crate::Write::sessions`]). An identity is never reused: a session made again under its id
//!   holds another incarnation, a child started again another id, and a start the document makes
//!   takes the next number.
//! - **A fact's is kept until its session leaves the fact** ([`crate::Write::left`]): the write that
//!   keeps the session past the entry, or removes it, is the one after which no start of a call for
//!   the entry is made again, so the request is deleted in its transaction.
//! - **A request is kept only for the process that holds the session**, which gives the lease it
//!   holds it under: one kept after the write that deletes it would be taken for a first, and sent
//!   a second time (module [`crate::tenure`]).
//! - **The store never reads it**: the request is the host's bytes, which a sealing store seals
//!   (`sce_rust_crypto::sealed`). It holds no secret, since a credential is named and its header
//!   written at each attempt (ADR 0150, D5).
//! - **An invocation that made a blob keeps its result too** ([`ExchangeStore::keep_result`]): a
//!   repeat is answered with what the first start came to, since the bytes a server sends again, or
//!   a document evaluates again, need not be the ones before (ADR 0153, "What ADR 0150 must
//!   change"). It is kept and deleted as a request is, and a put of a blob keeps it alone.
//! - **What is kept holds the blobs it names**: the transaction that keeps a request or a result
//!   gives the invocation a grant of each blob it is said to name
//!   ([`HolderKind::Invocation`](crate::blob::HolderKind::Invocation), under
//!   [`crate::blob::invocation`]), and the one that deletes it ends them. So no process that lost the
//!   session gives a grant nobody ends, and the blob of a result is held until the write that keeps
//!   the session past the invocation, which gives the session its own.

use crate::kv::Identity;
use crate::values::Address;
use crate::{Failure, HeldLease};

/// The identity of a call a follower makes for the entry of a journal it took last (ADR 0243, D6):
/// what makes every start of the call for that entry one operation. It holds no session, no
/// incarnation and no start, since the fact outlives them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct FactIdentity<'a> {
    /// The identity of the store whose journal the entry is of ([`crate::QueueStore::identity`]):
    /// a position of another store is another entry.
    pub store: &'a str,
    /// The entry's position in the journal, which none other of the store has.
    pub position: u64,
    /// The follower's machine, by its name in the deployment: two machines may carry one entry out.
    pub machine: &'a str,
    /// The seam the call is of, by its document's name.
    pub seam: &'a str,
    /// The operation called: two operations made for one entry are two.
    pub operation: &'a str,
}

/// What an exchange is made for, by which its request is kept.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum OperationIdentity<'a> {
    /// A host-run invocation (ADR 0150, D6): an exchange its document starts, or one the call of a
    /// seam makes for no entry of a journal.
    Invocation(Identity<'a>),
    /// A call made for the entry of a journal (ADR 0243, D6).
    Fact(FactIdentity<'a>),
}

impl<'a> From<Identity<'a>> for OperationIdentity<'a> {
    fn from(identity: Identity<'a>) -> Self {
        Self::Invocation(identity)
    }
}

impl<'a> From<FactIdentity<'a>> for OperationIdentity<'a> {
    fn from(identity: FactIdentity<'a>) -> Self {
        Self::Fact(identity)
    }
}

/// A request an exchange kept before its first attempt was sent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeptRequest {
    /// The request as the host wrote it: what every attempt of the operation sends.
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
    /// The lease the keep was made under is not the one held on its key: another process holds the
    /// session, or none does. Nothing was kept, whether the identity holds a request was not said,
    /// and the start is to send nothing.
    Superseded,
}

/// What a keep of an invocation's result came to ([`ExchangeStore::keep_result`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KeepingResult {
    /// None was kept under the identity: the one given is now, and is the operation's.
    Kept,
    /// One was kept under the identity before, and is left as it was: it is the operation's, and
    /// the one given is nobody's.
    Held(Vec<u8>),
    /// As [`Keeping::Superseded`].
    Superseded,
}

/// An identity as a listing of kept requests names it, owning what it holds
/// ([`ExchangeStore::requests_after`]). Its order is the order of the listing: the invocations by
/// session, then incarnation (none before any), then invoke, then start, and after them the facts'
/// by store, then position, then machine, then seam, then operation, each text by its UTF-8 bytes.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum KeptIdentity {
    /// [`OperationIdentity::Invocation`].
    Invocation {
        /// The id of the session that started the invocation.
        session: String,
        /// The incarnation of the session's root, `None` for a session that holds none.
        incarnation: Option<[u8; 16]>,
        /// The `<invoke>`'s id.
        invoke: String,
        /// Which start of the `<invoke>` in the session it is, counted from 1.
        start: u64,
    },
    /// [`OperationIdentity::Fact`], its members in the order [`FactIdentity`] declares them.
    Fact {
        store: String,
        position: u64,
        machine: String,
        seam: String,
        operation: String,
    },
}

impl KeptIdentity {
    /// `identity`, owned.
    pub fn of(identity: &OperationIdentity<'_>) -> Self {
        match *identity {
            OperationIdentity::Invocation(identity) => Self::Invocation {
                session: identity.session.to_string(),
                incarnation: identity.incarnation.copied(),
                invoke: identity.invoke.to_string(),
                start: identity.start,
            },
            OperationIdentity::Fact(fact) => Self::Fact {
                store: fact.store.to_string(),
                position: fact.position,
                machine: fact.machine.to_string(),
                seam: fact.seam.to_string(),
                operation: fact.operation.to_string(),
            },
        }
    }

    /// The identity this names.
    pub fn identity(&self) -> OperationIdentity<'_> {
        match self {
            Self::Invocation {
                session,
                incarnation,
                invoke,
                start,
            } => OperationIdentity::Invocation(Identity {
                session,
                incarnation: incarnation.as_ref(),
                invoke,
                start: *start,
            }),
            Self::Fact {
                store,
                position,
                machine,
                seam,
                operation,
            } => OperationIdentity::Fact(FactIdentity {
                store,
                position: *position,
                machine,
                seam,
                operation,
            }),
        }
    }
}

/// Where a host keeps the requests of its outbound exchanges (module documentation).
pub trait ExchangeStore: Send + Sync {
    /// Keep `request` under `identity` ([`Keeping::Kept`]), unless a request is kept under it
    /// already, which is answered and left as it was ([`Keeping::Held`]); one transaction decides
    /// which.
    ///
    /// `under` is the lease the session the identity is of is held under, on the store that keeps
    /// it ([`crate::SessionStore::acquire`]), and the same transaction refuses the keep unless its
    /// fence is that of the lease held on its key ([`Keeping::Superseded`]), as it refuses a write of
    /// the session; the lease's expiry is not checked, for the reason a write's is not. A host whose
    /// sessions no lease is held on gives `None`, and deletes no request while one of its processes
    /// may start the operation again.
    fn keep_request(
        &self,
        identity: &OperationIdentity<'_>,
        under: Option<HeldLease<'_>>,
        request: &KeptRequest,
    ) -> Result<Keeping, Failure>;

    /// [`Self::keep_request`] of an invocation whose request names the blobs at `blobs`: the
    /// transaction that keeps it gives the invocation a grant of each, and refuses the keep, as
    /// [`CollectedBlob`](crate::blob::CollectedBlob), where the store keeps none at one. A request
    /// that is answered, and not kept, has given its own.
    fn keep_request_holding(
        &self,
        identity: &Identity<'_>,
        under: Option<HeldLease<'_>>,
        request: &KeptRequest,
        blobs: &[Address],
    ) -> Result<Keeping, Failure>;

    /// Keep `result`, what the invocation `identity` completes with, and give it a grant of each
    /// blob the result names, unless a result is kept under it already, which is answered and left
    /// as it was; one transaction decides which, under the lease and with the refusal of
    /// [`Self::keep_request_holding`]. It is deleted where a request of the identity would be,
    /// whether or not one is kept.
    fn keep_result(
        &self,
        identity: &Identity<'_>,
        under: Option<HeldLease<'_>>,
        result: &[u8],
        blobs: &[Address],
    ) -> Result<KeepingResult, Failure>;

    /// The result kept under `identity`, or `None` where none is.
    fn kept_result(&self, identity: &Identity<'_>) -> Result<Option<Vec<u8>>, Failure>;

    /// At most `limit` of the results the store keeps, as [`Self::requests_after`] lists the
    /// requests. All are invocations', so none is after a fact's identity.
    fn results_after(
        &self,
        after: Option<&KeptIdentity>,
        limit: usize,
    ) -> Result<Vec<(KeptIdentity, Vec<u8>)>, Failure>;

    /// Replace the result kept under `identity`, as [`Self::reseal_request`] does a request.
    fn reseal_result(
        &self,
        identity: &Identity<'_>,
        held: &[u8],
        result: &[u8],
    ) -> Result<bool, Failure>;

    /// The request kept under `identity`, or `None` for an identity under which none is.
    fn kept_request(
        &self,
        identity: &OperationIdentity<'_>,
    ) -> Result<Option<KeptRequest>, Failure>;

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
        identity: &OperationIdentity<'_>,
        held: &[u8],
        request: &[u8],
    ) -> Result<bool, Failure>;
}
