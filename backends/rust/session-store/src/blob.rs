// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! Blobs: immutable bytes named by their digest, held by grants (ADR 0153).
//!
//! A blob is at most [`MAX_BYTES`] bytes, kept as **chunks** of [`CHUNK_BYTES`], the last as long or
//! shorter; an empty blob is one empty chunk. Its **address** is the SHA-256 of its bytes. Nobody
//! asks a store for one by its address: a party holds a **grant**, asks by the grant's handle, and
//! is answered only what its own grants name.
//!
//! [`BlobStore`] is what a medium gives: rows and chunks, each call one write. It computes no digest
//! and reads none of what it keeps, so that a store that seals what it is given wraps another, and
//! so that what checks a blob is in one place, whatever the medium: `sce_rust_crypto::blobs` writes
//! an upload through one chunk, computes its address and its Merkle root, names its handles, and
//! hands on no chunk it has not checked.
//!
//! What a store keeps (docs/formal/BlobStore.tla is its model):
//!
//! * **An upload is staged** ([`BlobStore::stage_blob`]) under a number the store gives once and never
//!   again, and no read by a grant finds it. It is leased: each chunk kept moves the end of the
//!   lease, and past it the upload keeps nothing more and is the sweep's.
//! * **One write makes it a blob** ([`BlobStore::finish_blob`]), with the grant of whoever finished
//!   it. Where a blob of the address is kept already, that one is granted and the upload's chunks
//!   are left to the sweep; where the one kept is marked corrupt, the two exchange their chunks, so
//!   that the blob is whole again under the grants it has. The caller is not told which it was: an
//!   answer that told would say what others had stored.
//! * **A grant counts** in the row of its blob, in the write that gives or ends it
//!   ([`BlobStore::change_grants`]). The write that ends the last one marks the blob as collected, and
//!   nothing takes that back: a later upload of the same bytes is a blob of its own, which no sweep
//!   has touched.
//! * **What the store keeps holds what it names.** An entry of the journal, an envelope of an outbox or
//!   of a queue and a row of a changelog are written with the addresses of the blobs they name
//!   ([`Fact::blobs`], [`Append::blobs`], [`Enqueue::blobs`], [`Row::blobs`]), and the store gives
//!   the entry a grant of each in the write that keeps it, and ends it in the one that deletes it
//!   ([`HolderKind::is_the_stores`]); so is what an invocation keeps, its request and its result
//!   ([`crate::exchanges`]). A session's own grants change in the write that keeps its
//!   state ([`Write::blobs`]). A write that names a blob the store keeps none of is refused whole
//!   ([`Conflict::Collected`]).
//! * **The sweep** ([`BlobStore::sweep_blobs`]) deletes the chunks of what nobody holds, then its row.
//!
//! [`Fact::blobs`]: crate::Fact::blobs
//! [`Append::blobs`]: crate::Append::blobs
//! [`Enqueue::blobs`]: crate::Enqueue::blobs
//! [`Row::blobs`]: crate::values::Row::blobs
//! [`Write::blobs`]: crate::Write::blobs
//! [`Conflict::Collected`]: crate::Conflict::Collected
//!
//! A store may keep the chunks on another medium than the rows. It then keeps an order of writes: a
//! chunk is durable before the finish that makes it the blob's, a finish before any other grant of
//! the blob, and a blob's chunks are deleted only once the write that marked it is durable. What a
//! stop between two of them leaves is chunks no row names, which the sweep deletes, and never a
//! grant of bytes that are gone.
//!
//! [`MemoryStore`](crate::MemoryStore) keeps blobs in memory, and `SqliteStore` (from layout 30) in
//! the file of the sessions; [`crate::blob_conformance`] is what every implementation is held to.

use std::error::Error;
use std::fmt;

use crate::exchanges::{KeptIdentity, OperationIdentity};
use crate::journal::{Actor, ActorName};
use crate::kv::Identity;
use crate::values::Address;
use crate::Failure;

/// The bytes of every chunk of a blob but its last: the most a stream of one holds at a time.
pub const CHUNK_BYTES: usize = 1 << 20;

/// The most bytes of a blob (ADR 0153, D7).
pub const MAX_BYTES: u64 = 1 << 30;

/// What holds a grant of a blob (ADR 0153, D3): a party, or what carries a reference between two.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum HolderKind {
    /// A session, by its `_sessionid`.
    Session,
    /// A client of a binding: an instance of an open machine, or a declared client.
    Client,
    /// An invocation, until the write that keeps its session past it: what its kept request and its
    /// kept result name ([`invocation`]).
    Invocation,
    /// An entry of the journal, by its position ([`journal_entry`]).
    JournalEntry,
    /// What a host makes or reads for somebody else whose grant is not written yet: an upload, or a
    /// read for a session.
    Upload,
    /// The adapter of an observed stream.
    Adapter,
    /// An envelope in a client's outbox.
    OutboxEnvelope,
    /// An envelope on its way to another session.
    SessionEnvelope,
    /// A delayed send a checkpoint keeps waiting.
    DelayedSend,
    /// A reply kept for repeats.
    KeptReply,
    /// The record of what an invocation or an exchange completed with.
    Completion,
    /// A row of a published value's changelog.
    ChangelogRow,
}

impl HolderKind {
    /// Every kind, in the order of their numbers.
    pub const ALL: [Self; 12] = [
        Self::Session,
        Self::Client,
        Self::Invocation,
        Self::JournalEntry,
        Self::Upload,
        Self::Adapter,
        Self::OutboxEnvelope,
        Self::SessionEnvelope,
        Self::DelayedSend,
        Self::KeptReply,
        Self::Completion,
        Self::ChangelogRow,
    ];

    /// The number the kind is written as, in a row and in what a handle is computed from: it is
    /// never given another, since every handle there is would change.
    pub const fn number(self) -> u64 {
        match self {
            Self::Session => 0,
            Self::Client => 1,
            Self::Invocation => 2,
            Self::JournalEntry => 3,
            Self::Upload => 4,
            Self::Adapter => 5,
            Self::OutboxEnvelope => 6,
            Self::SessionEnvelope => 7,
            Self::DelayedSend => 8,
            Self::KeptReply => 9,
            Self::Completion => 10,
            Self::ChangelogRow => 11,
        }
    }

    /// Whether the store itself names the holders of the kind: what it keeps under numbers of its
    /// own, each given its grants by the write that keeps it and ended with it. Such a grant is
    /// asked for under the address of its blob ([`named_by`]), stands until it is ended, says
    /// nobody it was given for, and is given and ended by no caller of [`BlobStore`]
    /// ([`StoresHolder`]).
    pub const fn is_the_stores(self) -> bool {
        match self {
            Self::Invocation
            | Self::JournalEntry
            | Self::OutboxEnvelope
            | Self::SessionEnvelope
            | Self::ChangelogRow => true,
            Self::Session
            | Self::Client
            | Self::Upload
            | Self::Adapter
            | Self::DelayedSend
            | Self::KeptReply
            | Self::Completion => false,
        }
    }

    /// The kind `number` is written for, if it is one's.
    pub fn from_number(number: u64) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.number() == number)
    }
}

/// Who holds a grant: its kind, and the id the store knows it by among its kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Holder<'a> {
    pub kind: HolderKind,
    pub id: &'a str,
}

/// The id an entry of the journal holds its grants under, as a holder of
/// [`HolderKind::JournalEntry`].
pub fn journal_entry(position: u64) -> String {
    position.to_string()
}

/// The id the envelope at `position` of the queue from the machine `sender` to the machine
/// `receiver` holds its grants under, as a holder of [`HolderKind::SessionEnvelope`]: in the order
/// of the positions of one queue, and never between two of another.
pub fn session_envelope(sender: &str, receiver: &str, position: u64) -> String {
    format!(
        "{}:{sender}:{}:{receiver}:{position:020}",
        sender.len(),
        receiver.len()
    )
}

/// What every id of an invocation of `session` begins with, its last character apart: the length
/// says where the session's name ends, so none of another session's begins so.
fn invocations_of(session: &str) -> String {
    format!("{}:{session}", session.len())
}

/// The id the invocation `identity` holds its grants under, as a holder of
/// [`HolderKind::Invocation`]: the same for every start a restore makes of it.
pub fn invocation(identity: &Identity<'_>) -> String {
    let incarnation: String = identity
        .kept_incarnation()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    format!(
        "{}:{incarnation}:{}:{}:{}",
        invocations_of(identity.session),
        identity.invoke.len(),
        identity.invoke,
        identity.start
    )
}

/// The identity [`invocation`] wrote as `id`, or `None` for a text it writes for none: what a store
/// that keeps the parts of an identity as their entries writes the id of.
pub fn invocation_named(id: &str) -> Option<KeptIdentity> {
    /// The text `written` begins with its length before, and what follows the colon after it.
    fn counted(written: &str) -> Option<(&str, &str)> {
        let (length, rest) = written.split_once(':')?;
        let (text, rest) = rest.split_at_checked(length.parse().ok()?)?;
        Some((text, rest.strip_prefix(':')?))
    }
    let (session, rest) = counted(id)?;
    let (incarnation, rest) = rest.split_once(':')?;
    let (invoke, start) = counted(rest)?;
    let named = KeptIdentity::Invocation {
        session: session.to_string(),
        incarnation: if incarnation.is_empty() {
            None
        } else {
            let mut bytes = [0; 16];
            if incarnation.len() != 32 || !incarnation.is_ascii() {
                return None;
            }
            for (byte, at) in bytes.iter_mut().zip((0..).step_by(2)) {
                *byte = u8::from_str_radix(&incarnation[at..at + 2], 16).ok()?;
            }
            Some(bytes)
        },
        invoke: invoke.to_string(),
        start: start.parse().ok()?,
    };
    // One spelling to an identity: a number with a sign or a zero before it names none.
    match named.identity() {
        OperationIdentity::Invocation(identity) if invocation(&identity) == id => Some(named),
        OperationIdentity::Invocation(_) | OperationIdentity::Fact(_) => None,
    }
}

/// What makes the handle a holder asks for a blob by (ADR 0153, D3): the same each time for one
/// holder and one address, another for every other, and made by nobody else. The store computes none.
pub trait BlobHandles: Send + Sync {
    /// The handle `holder` has, or would have, for the blob of `address`.
    fn handle(&self, holder: Holder<'_>, address: &Address) -> String;
}

/// The handle of a grant the store itself gives ([`HolderKind::is_the_stores`]): the address of its
/// blob in lowercase hexadecimal, which what the holder keeps names it by already.
pub fn named_by(address: &Address) -> String {
    address.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// The address [`named_by`] wrote as `handle`, or `None` for a text it writes for none.
pub fn address_named(handle: &str) -> Option<Address> {
    let digits = handle.as_bytes();
    let mut address = Address::default();
    if digits.len() != address.len() * 2 {
        return None;
    }
    let value = |digit: u8| match digit {
        b'0'..=b'9' => Some(digit - b'0'),
        b'a'..=b'f' => Some(digit - b'a' + 10),
        _ => None,
    };
    for (byte, pair) in address.iter_mut().zip(digits.chunks_exact(2)) {
        *byte = value(pair[0])? * 16 + value(pair[1])?;
    }
    Some(address)
}

/// A grant, as it is given.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Grant<'a> {
    pub holder: Holder<'a>,
    /// What the holder asks by. The same for one holder and one blob, and another for every other.
    pub handle: &'a str,
    /// When the grant ends by itself: at this moment it stands no more. `None` for one that ends
    /// where it is ended and nowhere else.
    pub until_ms: Option<u64>,
    /// Who it was given for, where that is known (ADR 0153, D8).
    pub by: Option<Actor<'a>>,
    /// What a store that seals what it keeps gives in place of [`Self::by`]; empty otherwise.
    pub sealed: &'a [u8],
}

/// One change of the grants ([`BlobStore::change_grants`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GrantChange<'a> {
    /// Give a grant of the blob kept at `address`. One the holder has under the handle is renewed:
    /// it stands until the later of the two ends, for whom it is given now.
    Give {
        address: &'a Address,
        grant: Grant<'a>,
    },
    /// Have the holder have the blob kept at `address` under the handle until `until_ms`: the grant it
    /// has of it stands until the later of the two ends and is otherwise left as it is, who it was
    /// given for among it, which a call that gives one again ([`GrantChange::Give`]) would replace.
    /// Where it has none, it is given one for nobody, `sealed` beside it ([`Grant::sealed`]).
    Lease {
        address: &'a Address,
        holder: Holder<'a>,
        handle: &'a str,
        until_ms: u64,
        sealed: &'a [u8],
    },
    /// End the grant the holder has under the handle, if it has one.
    End { holder: Holder<'a>, handle: &'a str },
    /// End every grant the holder has.
    EndAll { holder: Holder<'a> },
}

/// What a blob's row says of its chunks beside their number: in the clear, or as a store that
/// seals what it keeps gives it.
///
/// A store that seals answers a row that is not what it wrote, which its record does not open for, by
/// the record as it is kept: nothing of it can be read, and who reads the blob has it marked corrupt
/// ([`BlobStore::mark_corrupt`]), so that an upload repairs it. It answers a chunk of which that is
/// so as one that is not there, for the same end. A record sealed under a key it does not hold is a
/// failure of the call and says nothing of the blob.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BlobForm {
    Clear {
        /// The bytes of every chunk but the last.
        chunk_bytes: u32,
        /// The Merkle root over the digests of the chunks, in order.
        root: Address,
    },
    Sealed(Vec<u8>),
}

/// A chunk, as it is kept: its bytes, with what they are checked by, which the store does not read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Chunk {
    /// Whether it is the last of its blob.
    pub last: bool,
    pub digest: Vec<u8>,
    pub bytes: Vec<u8>,
}

/// A chunk without its bytes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChunkDigest {
    pub index: u32,
    pub last: bool,
    pub digest: Vec<u8>,
}

/// Where a chunk is kept: the number of its upload, and its place from zero.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct ChunkPlace {
    pub chunks: u64,
    pub index: u32,
}

/// The write that makes an upload a blob ([`BlobStore::finish_blob`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Finishing<'a> {
    /// The number [`BlobStore::stage_blob`] gave.
    pub upload: u64,
    /// The SHA-256 of the bytes.
    pub address: &'a Address,
    /// How many bytes there are.
    pub size: u64,
    pub form: &'a BlobForm,
    /// The grant of whoever finishes it.
    pub grant: Grant<'a>,
    pub now_ms: u64,
}

/// The blob a grant names.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HeldBlob {
    pub address: Address,
    pub size: u64,
    /// The number its chunks are kept under: another once an upload repaired it.
    pub chunks: u64,
    pub form: BlobForm,
    /// Whether a reader found a chunk of it changed or gone, and no upload has repaired it since.
    pub corrupt: bool,
}

/// What a holder has in the store (ADR 0153, D7).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct BlobUsage {
    /// The blobs its grants name.
    pub blobs: u64,
    /// The sum of their sizes, each counted whole whoever else holds it.
    pub bytes: u64,
    /// The uploads it has in progress.
    pub uploads: u64,
    /// The sum of what those may hold at the most.
    pub staged: u64,
}

/// A blob's row, for a pass over all of them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BlobRow {
    /// The number of the blob, which it keeps when it is repaired.
    pub blob: u64,
    pub address: Address,
    pub size: u64,
    pub chunks: u64,
    pub form: BlobForm,
}

/// What names a grant in the store.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct GrantPlace {
    pub kind: HolderKind,
    pub holder: String,
    pub handle: String,
}

/// A grant's row, for a pass over all of them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GrantRow {
    pub place: GrantPlace,
    /// The address of the blob it names.
    pub address: Address,
    pub until_ms: Option<u64>,
    pub by: Option<ActorName>,
    pub sealed: Vec<u8>,
}

/// A store of blobs: what a medium gives. See the module documentation for what it keeps and why.
///
/// Every method is one write, or writes nothing when it returns an error. A handle may be shared
/// between threads; whether handles on one store may live in several processes is the
/// implementation's to say.
pub trait BlobStore: Send + Sync {
    /// Stage an upload for `holder` of at most `bound` bytes, leased until `until_ms`, and answer its
    /// number, which the store gives nothing else, before or after. The bound is kept for
    /// [`Self::blob_usage`]; who writes the upload holds it to it.
    fn stage_blob(&self, holder: Holder<'_>, bound: u64, until_ms: u64) -> Result<u64, Failure>;

    /// Keep `chunk` at `place` of an upload whose lease stands at `now_ms`, and lease it until
    /// `until_ms`: `false`, keeping nothing, when the store holds no such upload or its lease ended.
    ///
    /// It may be answered before it is durable. The finish that makes it a blob's makes it so, or
    /// waits until it is.
    fn keep_chunk(
        &self,
        place: ChunkPlace,
        chunk: &Chunk,
        now_ms: u64,
        until_ms: u64,
    ) -> Result<bool, Failure>;

    /// Make an upload whose lease stands a blob, and give its grant: `false`, writing nothing, when
    /// the store holds no such upload or its lease ended.
    ///
    /// Where a blob of the address is kept the grant is of that one, and the upload ends, its
    /// chunks the sweep's; one that is marked corrupt is given the upload's chunks and its
    /// [`Finishing::form`] in the same write, and is corrupt no more, its own the sweep's. No answer
    /// tells which of the three it was, and no caller is to find out.
    fn finish_blob(&self, finishing: &Finishing<'_>) -> Result<bool, Failure>;

    /// Make `changes` in the order given, in one write. A blob is marked as collected when no grant
    /// of it is left once all are made, so a change may end a grant before another gives one.
    ///
    /// `false`, writing none of them, when one gives a grant of an address the store keeps no blob
    /// at: the blob was collected since its address was read. A change for a holder the store names is
    /// refused ([`StoresHolder`]).
    fn change_grants(&self, changes: &[GrantChange<'_>]) -> Result<bool, Failure>;

    /// The blob the grant of `holder` under `handle` names, or `None` when it has none that stands at
    /// `now_ms`: the same answer whether or not another holder has it, or the store the bytes.
    fn held_blob(
        &self,
        holder: Holder<'_>,
        handle: &str,
        now_ms: u64,
    ) -> Result<Option<HeldBlob>, Failure>;

    /// What `holder` has in the store at `now_ms`.
    fn blob_usage(&self, holder: Holder<'_>, now_ms: u64) -> Result<BlobUsage, Failure>;

    /// Every chunk kept under `chunks`, without its bytes, in the order of their places.
    fn chunk_digests(&self, chunks: u64) -> Result<Vec<ChunkDigest>, Failure>;

    /// The chunk at `place`, or `None` when there is none.
    fn chunk(&self, place: ChunkPlace) -> Result<Option<Chunk>, Failure>;

    /// Mark the kept blob whose chunks are the ones under `chunks` as corrupt: `false` when there is
    /// none, as when an upload repaired it meanwhile, or its last grant ended.
    fn mark_corrupt(&self, chunks: u64) -> Result<bool, Failure>;

    /// Delete at most `limit` rows that nobody holds at `now_ms`, and answer whether there are more:
    /// the grants whose end has come, the chunks and then the row of each upload whose lease ended
    /// or that was finished over another blob, those of each blob that is collected, and chunks no
    /// row names. A host that calls this now and then keeps up with them, whatever it is answered.
    fn sweep_blobs(&self, now_ms: u64, limit: usize) -> Result<bool, Failure>;

    /// At most `limit` blobs, each after the blob `after` when it is given, in the order of their
    /// numbers. A re-seal pass reads them a page at a time, as it does the chunks and the grants.
    fn blobs_after(&self, after: Option<u64>, limit: usize) -> Result<Vec<BlobRow>, Failure>;

    /// Replace what the row of `blob` says of its chunks, every other column kept: `false`, and
    /// nothing written, unless it holds `held`.
    fn reseal_blob(&self, blob: u64, held: &BlobForm, sealed: &BlobForm) -> Result<bool, Failure>;

    /// At most `limit` places of chunks, of blobs and of uploads, each after `after` when it is given.
    fn chunks_after(
        &self,
        after: Option<ChunkPlace>,
        limit: usize,
    ) -> Result<Vec<ChunkPlace>, Failure>;

    /// Replace the chunk at `place`: `false`, and nothing written, unless it is `held`.
    fn reseal_chunk(
        &self,
        place: ChunkPlace,
        held: &Chunk,
        sealed: &Chunk,
    ) -> Result<bool, Failure>;

    /// At most `limit` grants, each after `after` when it is given, in an order the store fixes.
    fn blob_grants_after(
        &self,
        after: Option<&GrantPlace>,
        limit: usize,
    ) -> Result<Vec<GrantRow>, Failure>;

    /// Every grant `holder` has, whether or not it stands, in an order the store fixes.
    fn blob_grants_of(&self, holder: Holder<'_>) -> Result<Vec<GrantRow>, Failure>;

    /// The grant at `place`, whether or not it stands, or `None` when there is none.
    fn blob_grant(&self, place: &GrantPlace) -> Result<Option<GrantRow>, Failure>;

    /// Replace what a sealing store gave beside the grant at `place` ([`Grant::sealed`]), every other
    /// column kept: `false`, and nothing written, unless it holds `held`.
    fn reseal_blob_grant(
        &self,
        place: &GrantPlace,
        held: &[u8],
        sealed: &[u8],
    ) -> Result<bool, Failure>;
}

/// A shared store is the store: what streams a blob holds it for longer than the call that began it.
impl<S: BlobStore + ?Sized> BlobStore for std::sync::Arc<S> {
    fn stage_blob(&self, holder: Holder<'_>, bound: u64, until_ms: u64) -> Result<u64, Failure> {
        (**self).stage_blob(holder, bound, until_ms)
    }

    fn keep_chunk(
        &self,
        place: ChunkPlace,
        chunk: &Chunk,
        now_ms: u64,
        until_ms: u64,
    ) -> Result<bool, Failure> {
        (**self).keep_chunk(place, chunk, now_ms, until_ms)
    }

    fn finish_blob(&self, finishing: &Finishing<'_>) -> Result<bool, Failure> {
        (**self).finish_blob(finishing)
    }

    fn change_grants(&self, changes: &[GrantChange<'_>]) -> Result<bool, Failure> {
        (**self).change_grants(changes)
    }

    fn held_blob(
        &self,
        holder: Holder<'_>,
        handle: &str,
        now_ms: u64,
    ) -> Result<Option<HeldBlob>, Failure> {
        (**self).held_blob(holder, handle, now_ms)
    }

    fn blob_usage(&self, holder: Holder<'_>, now_ms: u64) -> Result<BlobUsage, Failure> {
        (**self).blob_usage(holder, now_ms)
    }

    fn chunk_digests(&self, chunks: u64) -> Result<Vec<ChunkDigest>, Failure> {
        (**self).chunk_digests(chunks)
    }

    fn chunk(&self, place: ChunkPlace) -> Result<Option<Chunk>, Failure> {
        (**self).chunk(place)
    }

    fn mark_corrupt(&self, chunks: u64) -> Result<bool, Failure> {
        (**self).mark_corrupt(chunks)
    }

    fn sweep_blobs(&self, now_ms: u64, limit: usize) -> Result<bool, Failure> {
        (**self).sweep_blobs(now_ms, limit)
    }

    fn blobs_after(&self, after: Option<u64>, limit: usize) -> Result<Vec<BlobRow>, Failure> {
        (**self).blobs_after(after, limit)
    }

    fn reseal_blob(&self, blob: u64, held: &BlobForm, sealed: &BlobForm) -> Result<bool, Failure> {
        (**self).reseal_blob(blob, held, sealed)
    }

    fn chunks_after(
        &self,
        after: Option<ChunkPlace>,
        limit: usize,
    ) -> Result<Vec<ChunkPlace>, Failure> {
        (**self).chunks_after(after, limit)
    }

    fn reseal_chunk(
        &self,
        place: ChunkPlace,
        held: &Chunk,
        sealed: &Chunk,
    ) -> Result<bool, Failure> {
        (**self).reseal_chunk(place, held, sealed)
    }

    fn blob_grants_after(
        &self,
        after: Option<&GrantPlace>,
        limit: usize,
    ) -> Result<Vec<GrantRow>, Failure> {
        (**self).blob_grants_after(after, limit)
    }

    fn blob_grants_of(&self, holder: Holder<'_>) -> Result<Vec<GrantRow>, Failure> {
        (**self).blob_grants_of(holder)
    }

    fn blob_grant(&self, place: &GrantPlace) -> Result<Option<GrantRow>, Failure> {
        (**self).blob_grant(place)
    }

    fn reseal_blob_grant(
        &self,
        place: &GrantPlace,
        held: &[u8],
        sealed: &[u8],
    ) -> Result<bool, Failure> {
        (**self).reseal_blob_grant(place, held, sealed)
    }
}

/// What a write is refused for that names a blob the store keeps none of: its last grant ended since
/// its address was read. [`SessionStore::write`](crate::SessionStore::write) answers it as
/// [`Conflict::Collected`](crate::Conflict::Collected); a call that is no write of a session, as
/// this failure.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CollectedBlob;

impl fmt::Display for CollectedBlob {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(
            "a blob the write names is kept no more: its last grant ended since its address was read",
        )
    }
}

impl Error for CollectedBlob {}

/// What a change of grants or an upload is refused for whose holder the store names
/// ([`HolderKind::is_the_stores`]): only the write that keeps the entry gives it one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StoresHolder {
    pub kind: HolderKind,
}

impl fmt::Display for StoresHolder {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "a grant of {:?} is given by the write that keeps the entry and ends with it, and no \
             caller gives or ends one (ADR 0153, D3)",
            self.kind
        )
    }
}

impl Error for StoresHolder {}

/// The refusal of a store that keeps no blob: what it answers, as
/// [`WriteError::Failed`](crate::WriteError::Failed), a write that names one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NoBlobs;

impl fmt::Display for NoBlobs {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("the store keeps no blob, so it serves no machine that names one (ADR 0153)")
    }
}

impl Error for NoBlobs {}

/// What both stores of the crate decide alike.
pub(crate) mod rules {
    use std::fmt;

    use super::{GrantChange, HolderKind, StoresHolder};
    use crate::{moment, Failure};

    /// Refused when `kind` is one the store names the holders of.
    pub(crate) fn admit_holder(kind: HolderKind) -> Result<(), Failure> {
        if kind.is_the_stores() {
            return Err(Failure::refused(StoresHolder { kind }));
        }
        Ok(())
    }

    /// Refused when one of `changes` is for a holder the store names.
    pub(crate) fn admit_changes(changes: &[GrantChange<'_>]) -> Result<(), Failure> {
        changes.iter().try_for_each(|change| {
            admit_holder(match change {
                GrantChange::Give { grant, .. } => grant.holder.kind,
                GrantChange::Lease { holder, .. }
                | GrantChange::End { holder, .. }
                | GrantChange::EndAll { holder } => holder.kind,
            })
        })
    }

    /// What the grants of the envelope `number` of `client`'s outbox are held under. The ids of one
    /// client are in the order of the numbers, and no id of one client is between two of another:
    /// the length says where the client's name ends.
    pub(crate) fn outbox_envelope(client: &str, number: u64) -> String {
        format!("{}:{client}:{number:020}", client.len())
    }

    /// What the grants of the row `key` of the changelog the store numbers `log` are held under.
    pub(crate) fn changelog_row(log: impl fmt::Display, key: &[u8]) -> String {
        let key: String = key.iter().map(|byte| format!("{byte:02x}")).collect();
        format!("{log}:{key}")
    }

    /// The first and the last id any row of the changelog `log` may have: `;` is the character after
    /// the one that ends the number.
    #[cfg(feature = "sqlite")]
    pub(crate) fn changelog_rows(log: impl fmt::Display) -> (String, String) {
        (format!("{log}:"), format!("{log};"))
    }

    /// The first and the last id any invocation of `session` may have: `;` is the character after the
    /// one that ends the session's name.
    pub(crate) fn invocations_of(session: &str) -> (String, String) {
        let named = super::invocations_of(session);
        (format!("{named}:"), format!("{named};"))
    }

    /// Whether what ends at `until_ms` stands at `now_ms`.
    pub(crate) fn stands(until_ms: Option<u64>, now_ms: u64) -> bool {
        until_ms.is_none_or(|until_ms| moment(now_ms) < until_ms)
    }

    /// The end of a grant that stood until `held` and is given again until `given`: the later one,
    /// and none where either has none.
    pub(crate) fn renewed(held: Option<u64>, given: Option<u64>) -> Option<u64> {
        held.zip(given).map(|(held, given)| held.max(given))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The number of a kind is part of every handle, so each is written out here beside the match
    /// that gives it. Red if a kind is given another number, or two kinds one.
    #[test]
    fn a_kind_of_holder_keeps_its_number() {
        let numbers: Vec<u64> = HolderKind::ALL.iter().map(|kind| kind.number()).collect();
        assert_eq!(numbers, (0..12).collect::<Vec<u64>>());
        for kind in HolderKind::ALL {
            assert_eq!(HolderKind::from_number(kind.number()), Some(kind));
        }
        assert_eq!(HolderKind::from_number(12), None);
        assert_eq!(HolderKind::DelayedSend.number(), 8);
        assert_eq!(HolderKind::ChangelogRow.number(), 11);
    }

    /// Red if two identities write one id, if an id does not read back as the identity it was written
    /// for, or if the ids of a session's invocations are not those between its first and its last.
    #[test]
    fn an_invocation_is_named_by_its_identity() {
        let of = |session, incarnation, invoke, start| Identity {
            session,
            incarnation,
            invoke,
            start,
        };
        let drawn = [0xA7; 16];
        let identities = [
            of("s", None, "put", 1),
            of("s", None, "put", 2),
            of("s", Some(&drawn), "put", 1),
            of("s:3:put", None, "1", 1),
            of("s:", None, "put", 1),
            of("", None, "", 0),
            of("\u{D55C}", None, "3:put:1", 1),
        ];
        let mut ids: Vec<String> = identities.iter().map(invocation).collect();
        for (identity, id) in identities.iter().zip(&ids) {
            let named = invocation_named(id).expect("an id it wrote");
            assert_eq!(
                named,
                KeptIdentity::of(&OperationIdentity::Invocation(*identity))
            );
            let (first, last) = rules::invocations_of(identity.session);
            let within = identities
                .iter()
                .filter(|other| (&first..=&last).contains(&&invocation(other)));
            assert!(within
                .clone()
                .all(|other| other.session == identity.session));
            assert_eq!(
                within.count(),
                identities
                    .iter()
                    .filter(|other| other.session == identity.session)
                    .count()
            );
        }
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), identities.len());
        for none in [
            "",
            "1:s",
            "1:s::3:put:01",
            "1:s::3:put:+1",
            "1:s:a7:3:put:1",
            "9:s::3:put:1",
        ] {
            assert_eq!(invocation_named(none), None, "{none}");
        }
    }

    /// A grant given again stands until the later of its two ends. Red if the earlier one wins, as
    /// when two servers renew one client's grant out of turn, or a grant without an end is given
    /// one.
    #[test]
    fn a_renewal_shortens_no_grant() {
        assert_eq!(rules::renewed(Some(5), Some(9)), Some(9));
        assert_eq!(rules::renewed(Some(9), Some(5)), Some(9));
        assert_eq!(rules::renewed(None, Some(5)), None);
        assert_eq!(rules::renewed(Some(5), None), None);
        assert!(rules::stands(Some(5), 4) && !rules::stands(Some(5), 5));
        assert!(rules::stands(None, u64::MAX));
    }
}
