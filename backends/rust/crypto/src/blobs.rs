// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! Blobs as a host writes and reads them (ADR 0153, D1 to D7): bytes of at most a gibibyte, streamed
//! through one chunk of [`CHUNK_BYTES`], checked before they are handed on, and asked for by a
//! handle that is its holder's alone. What keeps them is a [`BlobStore`], which computes nothing.
//!
//! - **An upload** ([`Blobs::upload`]) gives its store a chunk each time one is full, holds the whole
//!   digest as the bytes come, and is a blob once [`Upload::finish`] answered and not before. Dropped
//!   at any moment it leaves what nobody can name, which [`Blobs::sweep`] takes once its lease ended.
//! - **A handle** ([`HandleKey::handle`]) is the keyed digest of who holds the blob and of its
//!   address, so it is the same each time it is given, tells neither the content nor another
//!   holder's handle, and can be made by nobody without the key. It is looked up under the holder
//!   that asks, and one that holder has no grant under is unknown, whatever the store keeps.
//! - **A read** ([`Blobs::open`]) first holds the digests of every chunk to the Merkle root in the
//!   blob's row (the tree of RFC 9162 section 2.1.1, its leaves the digests in their order), which
//!   is each chunk's path to the root checked at once; then it hands on a chunk only when its bytes
//!   have their digest, and the last one only when the whole has the blob's address. What fails is
//!   answered as [`BlobError::Corrupt`] and marked so in the store, until an upload of the same
//!   bytes repairs the blob.

use std::fmt;

use sce_forge_runtime::cbor::{write_array_head, write_bytes, write_text, write_uint};
use sce_forge_runtime::codec::VecSink;
use sce_rust_session_store::blob::{
    named_by, BlobHandles, Chunk, ChunkPlace, Finishing, Grant, GrantChange, Holder, HolderKind,
    CHUNK_BYTES, MAX_BYTES,
};
use sce_rust_session_store::{Actor, Address, BlobForm, BlobStore, BlobUsage, Failure, HeldBlob};
use sha2::{Digest as _, Sha256};
use zeroize::Zeroizing;

use crate::cose::{put, KEY_BYTES};
use crate::hex;
use crate::keyring::{algorithm_of, KeyError, KeyUse, Keyring, Purpose, Reserved};
use crate::mac::hmac_sha256;
use crate::random::RandomSource;

/// What a handle begins with; 16 bytes in lowercase hexadecimal follow.
pub const HANDLE_PREFIX: &str = "blob:";
/// The bytes of the keyed digest a handle spells.
const HANDLE_BYTES: usize = 16;
/// The id of the key a store's handles are made under (ADR 0153, D3): a MAC key kept in the store's
/// key store, which no statechart names.
pub const HANDLE_KEY_ID: &str = "handle:blobs";

const HANDLE_KEY: Reserved<'static> = Reserved {
    id: HANDLE_KEY_ID,
    key_use: KeyUse::Mac,
    algorithm: algorithm_of(KeyUse::Mac),
    label: "the key the handles of blobs are made under",
};

/// The key a store's handles are made under: the store's own, never rotated, since a handle made
/// under another key is another handle. Never printed.
#[derive(Clone)]
pub struct HandleKey(Zeroizing<[u8; KEY_BYTES]>);

impl HandleKey {
    pub fn new(key: [u8; KEY_BYTES]) -> Self {
        Self(Zeroizing::new(key))
    }

    /// The key kept in the key store of `keyring`, drawn from `random` and made at `now_ms` when it
    /// holds none. It is read as one that only verifies, so retiring it changes no handle.
    pub fn from_keyring(
        keyring: &Keyring,
        now_ms: u64,
        random: &mut dyn RandomSource,
    ) -> Result<Self, KeyError> {
        keyring.keep_drawn(&HANDLE_KEY, now_ms, random)?;
        Ok(Self(keyring.key(HANDLE_KEY_ID, Purpose::Verify)?))
    }
}

impl BlobHandles for HandleKey {
    /// [`HANDLE_PREFIX`] and the first 16 bytes of the HMAC-SHA-256 of the deterministic CBOR array
    /// `[holder kind, holder id, address]`.
    fn handle(&self, holder: Holder<'_>, address: &Address) -> String {
        let mut named = Vec::new();
        let mut w = VecSink::new(&mut named);
        put(write_array_head(&mut w, 3));
        put(write_uint(&mut w, holder.kind.number()));
        put(write_text(&mut w, holder.id));
        put(write_bytes(&mut w, address));
        let tag = hmac_sha256(&self.0[..], &named);
        format!("{HANDLE_PREFIX}{}", hex(&tag[..HANDLE_BYTES]))
    }
}

/// How long what is kept for another stands without a word of it. The deployment's numbers: neither
/// has a default.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Leases {
    /// An upload, from its start and again from each chunk; and the grant of one a host made for
    /// another ([`HolderKind::Upload`]), from when it is a blob until what is to hold it is written.
    pub upload_ms: u64,
    /// The grant of a client, from when it is given and again from when it is given again.
    pub grant_ms: u64,
}

impl Leases {
    /// When a grant given to a holder of `kind` at `now_ms` ends by itself. Every grant but a
    /// client's and an upload's ends with what holds it, in the write that ends that.
    fn grant_until(&self, kind: HolderKind, now_ms: u64) -> Option<u64> {
        match kind {
            HolderKind::Client => Some(now_ms.saturating_add(self.grant_ms)),
            HolderKind::Upload => Some(now_ms.saturating_add(self.upload_ms)),
            HolderKind::Session
            | HolderKind::Invocation
            | HolderKind::JournalEntry
            | HolderKind::Adapter
            | HolderKind::OutboxEnvelope
            | HolderKind::SessionEnvelope
            | HolderKind::DelayedSend
            | HolderKind::KeptReply
            | HolderKind::Completion
            | HolderKind::ChangelogRow => None,
        }
    }
}

/// A blob as a party holds it: what it asks by, and what the store says of the bytes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reference {
    pub handle: String,
    pub size: u64,
    pub sha256: Address,
}

/// What was said of an upload's bytes before they came, which they are held to at its end.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Declared {
    pub size: Option<u64>,
    pub sha256: Option<Address>,
}

/// Why a blob was not written, or not read.
#[derive(Debug)]
pub enum BlobError {
    /// The holder has no grant under the handle. It is the same answer whether another holder has
    /// the blob, or the store its bytes, or neither.
    Unknown,
    /// A chunk of the blob is changed or gone. Nothing of it is handed on, here or by a later read,
    /// until an upload of its bytes.
    Corrupt,
    /// The bytes are more than the upload may hold; it takes no more, and is no blob.
    PastBound { bound: u64 },
    /// The bytes are not the ones that were declared.
    NotDeclared,
    /// The upload was refused a write before, or its lease ended.
    Ended,
    /// The store failed.
    Store(Failure),
}

impl fmt::Display for BlobError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unknown => f.write_str("the holder has no blob under this handle"),
            Self::Corrupt => f.write_str("a chunk of the blob is changed or gone"),
            Self::PastBound { bound } => write!(f, "the blob is above its bound of {bound} bytes"),
            Self::NotDeclared => {
                f.write_str("the bytes have not the size or the digest declared for them")
            }
            Self::Ended => f.write_str("the upload has ended"),
            Self::Store(failure) => write!(f, "the store of blobs failed: {failure}"),
        }
    }
}

impl std::error::Error for BlobError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Store(failure) => Some(failure),
            Self::Unknown
            | Self::Corrupt
            | Self::PastBound { .. }
            | Self::NotDeclared
            | Self::Ended => None,
        }
    }
}

impl From<Failure> for BlobError {
    fn from(failure: Failure) -> Self {
        Self::Store(failure)
    }
}

fn sha256(bytes: &[u8]) -> Address {
    Sha256::digest(bytes).into()
}

/// The root of the Merkle tree over `digests` (RFC 9162 section 2.1.1, with SHA-256): a leaf and an
/// inner node are hashed apart, so that no node passes for a leaf.
fn merkle_root(digests: &[Address]) -> Address {
    match digests {
        [] => sha256(&[]),
        [leaf] => Sha256::new()
            .chain_update([0x00])
            .chain_update(leaf)
            .finalize()
            .into(),
        more => {
            let (left, right) = more.split_at(more.len().next_power_of_two() / 2);
            Sha256::new()
                .chain_update([0x01])
                .chain_update(merkle_root(left))
                .chain_update(merkle_root(right))
                .finalize()
                .into()
        }
    }
}

/// The blobs of the store `S`, each asked for by its holder's handle.
pub struct Blobs<S> {
    store: S,
    key: HandleKey,
    leases: Leases,
}

impl<S: BlobStore> Blobs<S> {
    pub fn new(store: S, key: HandleKey, leases: Leases) -> Self {
        Self { store, key, leases }
    }

    pub fn store(&self) -> &S {
        &self.store
    }

    /// The handle `holder` has, or would have, for the blob of `address`: for one the store names
    /// ([`HolderKind::is_the_stores`]), the store's own.
    pub fn handle(&self, holder: Holder<'_>, address: &Address) -> String {
        if holder.kind.is_the_stores() {
            named_by(address)
        } else {
            self.key.handle(holder, address)
        }
    }

    /// Begin an upload for `holder` of at most `bound` bytes, and never more than [`MAX_BYTES`].
    pub fn upload(
        &self,
        holder: Holder<'_>,
        bound: u64,
        now_ms: u64,
    ) -> Result<Upload<'_, S>, BlobError> {
        let bound = bound.min(MAX_BYTES);
        let until_ms = now_ms.saturating_add(self.leases.upload_ms);
        let number = self.store.stage_blob(holder, bound, until_ms)?;
        Ok(Upload {
            blobs: self,
            kind: holder.kind,
            holder: holder.id.to_string(),
            number,
            bound,
            size: 0,
            whole: Sha256::new(),
            digests: Vec::new(),
            held: Vec::new(),
            ended: false,
        })
    }

    /// Open the blob `holder` has under `handle` to be read from its first byte to its last.
    pub fn open(
        &self,
        holder: Holder<'_>,
        handle: &str,
        now_ms: u64,
    ) -> Result<BlobReader<'_, S>, BlobError> {
        let found = self.find(holder, handle, now_ms)?;
        Ok(BlobReader {
            blobs: self,
            kind: holder.kind,
            holder: holder.id.to_string(),
            opened_ms: now_ms,
            reference: Reference {
                handle: handle.to_string(),
                size: found.size,
                sha256: found.address,
            },
            at: 0,
            end: found.size,
            whole: Some(Sha256::new()),
            found,
        })
    }

    /// What `holder` has under `handle`, its bytes not read: a blob that is corrupt is answered, since
    /// its name is sound and an upload may yet repair it.
    pub fn reference(
        &self,
        holder: Holder<'_>,
        handle: &str,
        now_ms: u64,
    ) -> Result<Reference, BlobError> {
        let held = self.held(holder, handle, now_ms)?;
        let (size, sha256) = match held.form {
            BlobForm::Clear { .. } => (held.size, held.address),
            // The row itself is changed, so there is no name to answer.
            BlobForm::Sealed(_) => {
                let found = self.find(holder, handle, now_ms)?;
                (found.size, found.address)
            }
        };
        Ok(Reference {
            handle: handle.to_string(),
            size,
            sha256,
        })
    }

    /// The blob the grant of `holder` under `handle` names. A handle says of which blob it was made,
    /// so a grant that was changed on the medium to name another is none.
    fn held(&self, holder: Holder<'_>, handle: &str, now_ms: u64) -> Result<HeldBlob, BlobError> {
        let held = self
            .store
            .held_blob(holder, handle, now_ms)?
            .ok_or(BlobError::Unknown)?;
        match held.form {
            BlobForm::Clear { .. } if self.handle(holder, &held.address) != handle => {
                Err(BlobError::Unknown)
            }
            BlobForm::Clear { .. } | BlobForm::Sealed(_) => Ok(held),
        }
    }

    /// Give `to` the blob `from` has under `handle`, and answer the reference that is the receiver's:
    /// its own handle, with the size and the digest the store has. `from` keeps its grant. A client
    /// given what it has already has its lease begun again.
    pub fn pass(
        &self,
        from: Holder<'_>,
        handle: &str,
        to: Holder<'_>,
        by: Option<Actor<'_>>,
        now_ms: u64,
    ) -> Result<Reference, BlobError> {
        let held = self.reference(from, handle, now_ms)?;
        // Of a blob that is unknown now, the sender's grant ended since it was read, and was the last.
        let handle = self.give(&held.sha256, to, by, now_ms)?;
        Ok(Reference { handle, ..held })
    }

    /// Give `to` the blob of `address`, and answer its handle; [`BlobError::Unknown`] where the store
    /// keeps none. An address proves nothing: this is for a caller that knows by other means that the
    /// blob is `to`'s to have.
    pub fn give(
        &self,
        address: &Address,
        to: Holder<'_>,
        by: Option<Actor<'_>>,
        now_ms: u64,
    ) -> Result<String, BlobError> {
        let handle = self.handle(to, address);
        let grant = Grant {
            holder: to,
            handle: &handle,
            until_ms: self.leases.grant_until(to.kind, now_ms),
            by,
            sealed: &[],
        };
        if self
            .store
            .change_grants(&[GrantChange::Give { address, grant }])?
        {
            Ok(handle)
        } else {
            Err(BlobError::Unknown)
        }
    }

    /// End the grant `holder` has under `handle`, if it has one.
    pub fn release(&self, holder: Holder<'_>, handle: &str) -> Result<(), BlobError> {
        self.store
            .change_grants(&[GrantChange::End { holder, handle }])?;
        Ok(())
    }

    /// End every grant `holder` has.
    pub fn release_all(&self, holder: Holder<'_>) -> Result<(), BlobError> {
        self.store
            .change_grants(&[GrantChange::EndAll { holder }])?;
        Ok(())
    }

    /// What `holder` has in the store, each blob counted whole whoever else has it.
    pub fn usage(&self, holder: Holder<'_>, now_ms: u64) -> Result<BlobUsage, BlobError> {
        Ok(self.store.blob_usage(holder, now_ms)?)
    }

    /// Delete at most `limit` rows nobody holds, and answer whether there are more
    /// ([`BlobStore::sweep_blobs`]).
    pub fn sweep(&self, now_ms: u64, limit: usize) -> Result<bool, BlobError> {
        Ok(self.store.sweep_blobs(now_ms, limit)?)
    }

    /// The blob `holder` has under `handle`, its chunks' digests held to its row. One whose digests do
    /// not hold is marked; where that finds another upload repaired it meanwhile, it is found again.
    fn find(&self, holder: Holder<'_>, handle: &str, now_ms: u64) -> Result<Found, BlobError> {
        let mut refused = None;
        loop {
            let held = self.held(holder, handle, now_ms)?;
            if held.corrupt || refused == Some(held.chunks) {
                return Err(BlobError::Corrupt);
            }
            if let Some(found) = self.checked(&held)? {
                return Ok(found);
            }
            if self.store.mark_corrupt(held.chunks)? {
                return Err(BlobError::Corrupt);
            }
            refused = Some(held.chunks);
        }
    }

    /// The blob `held` names with the digests of its chunks, or `None` when they are not the ones its
    /// row was written with: one is changed, moved, missing or too many, or none is the last.
    fn checked(&self, held: &HeldBlob) -> Result<Option<Found>, BlobError> {
        let BlobForm::Clear { chunk_bytes, root } = &held.form else {
            return Ok(None);
        };
        let chunk_bytes = u64::from(*chunk_bytes);
        if chunk_bytes == 0 || (held.size == 0 && held.address != sha256(&[])) {
            return Ok(None);
        }
        // An empty blob is one empty chunk.
        let count = held.size.div_ceil(chunk_bytes).max(1);
        let mut digests = Vec::new();
        for (place, kept) in (0..).zip(self.store.chunk_digests(held.chunks)?) {
            let Ok(digest) = Address::try_from(kept.digest.as_slice()) else {
                return Ok(None);
            };
            if u64::from(kept.index) != place || kept.last != (place + 1 == count) {
                return Ok(None);
            }
            digests.push(digest);
        }
        let whole = digests.len() as u64 == count && merkle_root(&digests) == *root;
        Ok(whole.then_some(Found {
            address: held.address,
            size: held.size,
            chunks: held.chunks,
            chunk_bytes,
            digests,
        }))
    }
}

/// An upload in progress: its bytes come by [`Self::write`], and are a blob's once [`Self::finish`]
/// answered. It holds at most one chunk of them.
pub struct Upload<'a, S> {
    blobs: &'a Blobs<S>,
    kind: HolderKind,
    holder: String,
    number: u64,
    bound: u64,
    /// How many bytes have come.
    size: u64,
    whole: Sha256,
    /// The digests of the chunks the store has.
    digests: Vec<Address>,
    /// What has come since the last of them.
    held: Vec<u8>,
    ended: bool,
}

impl<S: BlobStore> Upload<'_, S> {
    /// Take `bytes`, of any length, which came at `now_ms`. Any error ends the upload.
    pub fn write(&mut self, mut bytes: &[u8], now_ms: u64) -> Result<(), BlobError> {
        if self.ended {
            return Err(BlobError::Ended);
        }
        self.ended = true;
        let size = self.size + bytes.len() as u64;
        if size > self.bound {
            return Err(BlobError::PastBound { bound: self.bound });
        }
        self.whole.update(bytes);
        while !bytes.is_empty() {
            // A full chunk is kept once a byte after it came, so that the last one is known as such.
            if self.held.len() == CHUNK_BYTES {
                self.keep(false, now_ms)?;
            }
            let (now, after) = bytes.split_at(bytes.len().min(CHUNK_BYTES - self.held.len()));
            let needed = self.held.len() + now.len();
            if needed > self.held.capacity() {
                let room = needed.max(2 * self.held.len()).min(CHUNK_BYTES);
                self.held.reserve_exact(room - self.held.len());
            }
            self.held.extend_from_slice(now);
            bytes = after;
        }
        self.size = size;
        self.ended = false;
        Ok(())
    }

    /// Make what has come a blob, given for `by`, if it is what was `declared`, and answer the
    /// holder's reference: the same whether or not the store had the bytes before, and whether or
    /// not it had them whole.
    pub fn finish(
        mut self,
        declared: Declared,
        by: Option<Actor<'_>>,
        now_ms: u64,
    ) -> Result<Reference, BlobError> {
        if self.ended {
            return Err(BlobError::Ended);
        }
        let address: Address = self.whole.finalize_reset().into();
        if declared.size.is_some_and(|size| size != self.size)
            || declared.sha256.is_some_and(|sha256| sha256 != address)
        {
            return Err(BlobError::NotDeclared);
        }
        self.keep(true, now_ms)?;
        let holder = Holder {
            kind: self.kind,
            id: &self.holder,
        };
        let handle = self.blobs.handle(holder, &address);
        let finished = self.blobs.store.finish_blob(&Finishing {
            upload: self.number,
            address: &address,
            size: self.size,
            form: &BlobForm::Clear {
                chunk_bytes: CHUNK_BYTES as u32,
                root: merkle_root(&self.digests),
            },
            grant: Grant {
                holder,
                handle: &handle,
                until_ms: self.blobs.leases.grant_until(self.kind, now_ms),
                by,
                sealed: &[],
            },
            now_ms,
        })?;
        if !finished {
            return Err(BlobError::Ended);
        }
        Ok(Reference {
            handle,
            size: self.size,
            sha256: address,
        })
    }

    /// Give the store what is held as the next chunk, and hold nothing.
    fn keep(&mut self, last: bool, now_ms: u64) -> Result<(), BlobError> {
        let digest = sha256(&self.held);
        let mut chunk = Chunk {
            last,
            digest: digest.to_vec(),
            bytes: std::mem::take(&mut self.held),
        };
        let place = ChunkPlace {
            chunks: self.number,
            // There are at most `MAX_BYTES / CHUNK_BYTES` of them.
            index: self.digests.len() as u32,
        };
        let until_ms = now_ms.saturating_add(self.blobs.leases.upload_ms);
        if !self
            .blobs
            .store
            .keep_chunk(place, &chunk, now_ms, until_ms)?
        {
            return Err(BlobError::Ended);
        }
        self.digests.push(digest);
        chunk.bytes.clear();
        self.held = chunk.bytes;
        Ok(())
    }
}

/// The chunks a blob is kept in, their digests held to its row.
struct Found {
    address: Address,
    size: u64,
    chunks: u64,
    chunk_bytes: u64,
    digests: Vec<Address>,
}

/// A blob being read, a chunk at a time.
pub struct BlobReader<'a, S> {
    blobs: &'a Blobs<S>,
    kind: HolderKind,
    holder: String,
    /// When the grant it is read under stood.
    opened_ms: u64,
    reference: Reference,
    found: Found,
    /// The place of the next byte to hand on, and the one after the last.
    at: u64,
    end: u64,
    /// The digest of what was handed on, where that began at the first byte and ends at the last.
    whole: Option<Sha256>,
}

impl<S: BlobStore> BlobReader<'_, S> {
    /// The reference it was opened by.
    pub fn reference(&self) -> &Reference {
        &self.reference
    }

    /// Read `length` bytes from `offset` on in place of the whole, or as many as there are: `None`
    /// where that is no byte of the blob. Each chunk of it is held to its digest and the root; the
    /// whole digest is the caller's to check once it has every range.
    pub fn range(mut self, offset: u64, length: u64) -> Option<Self> {
        self.at = offset;
        self.end = offset.saturating_add(length).min(self.reference.size);
        self.whole = None;
        (self.at < self.end).then_some(self)
    }

    /// The next bytes, all of one chunk, or `None` after the last.
    ///
    /// A blob that was repaired while it is read is read on from where it stands. An error hands
    /// nothing on, and the same call may be made again where it was the store that failed.
    pub fn next_chunk(&mut self) -> Result<Option<Vec<u8>>, BlobError> {
        while self.at < self.end {
            if let Some((bytes, whole)) = self.piece()? {
                self.at += bytes.len() as u64;
                self.whole = whole;
                return Ok(Some(bytes));
            }
            if self.blobs.store.mark_corrupt(self.found.chunks)? {
                return Err(BlobError::Corrupt);
            }
            let holder = Holder {
                kind: self.kind,
                id: &self.holder,
            };
            let found = self
                .blobs
                .find(holder, &self.reference.handle, self.opened_ms)?;
            if found.chunks == self.found.chunks
                || (found.address, found.size) != (self.reference.sha256, self.reference.size)
            {
                return Err(BlobError::Corrupt);
            }
            self.found = found;
        }
        Ok(None)
    }

    /// The bytes wanted of the chunk `at` is in, with the digest of the whole as far as they go: `None`
    /// when the chunk is not the one that was written, or the last makes another whole.
    fn piece(&self) -> Result<Option<Piece>, BlobError> {
        let Found {
            chunks,
            chunk_bytes,
            digests,
            size,
            ..
        } = &self.found;
        let index = self.at / chunk_bytes;
        let place = ChunkPlace {
            chunks: *chunks,
            index: index as u32,
        };
        let Some(chunk) = self.blobs.store.chunk(place)? else {
            return Ok(None);
        };
        let mut bytes = chunk.bytes;
        let first = index * chunk_bytes;
        if bytes.len() as u64 != (size - first).min(*chunk_bytes)
            || digests.get(index as usize) != Some(&sha256(&bytes))
        {
            return Ok(None);
        }
        bytes.truncate((self.end - first).min(bytes.len() as u64) as usize);
        bytes.drain(..(self.at - first) as usize);
        let whole = self.whole.as_ref().map(|handed| {
            let mut whole = handed.clone();
            whole.update(&bytes);
            whole
        });
        if self.at + bytes.len() as u64 == *size {
            if let Some(whole) = &whole {
                let digest: Address = whole.clone().finalize().into();
                if digest != self.reference.sha256 {
                    return Ok(None);
                }
            }
        }
        Ok(Some((bytes, whole)))
    }
}

/// Checked bytes, and the digest of the whole with them.
type Piece = (Vec<u8>, Option<Sha256>);

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bytes_of_hex;

    fn of_hex(text: &str) -> Address {
        bytes_of_hex(text)
            .and_then(|bytes| bytes.try_into().ok())
            .expect("32 bytes in hexadecimal")
    }

    /// A handle is a keyed digest of one typed item, written out here: the kind, the id and the
    /// address. Red if two holders of one id and two kinds have one handle, or a kind, an id or an
    /// address is left out of it.
    #[test]
    fn a_handle_is_the_tag_of_its_holder_and_its_address() {
        let key = HandleKey::new([7; 32]);
        let address = sha256(b"blob");
        let session = Holder {
            kind: HolderKind::Session,
            id: "7",
        };
        let mut item = vec![0x83, 0x00, 0x61, b'7', 0x58, 0x20];
        item.extend_from_slice(&address);
        let tag = hmac_sha256(&[7; 32], &item);
        let handle = key.handle(session, &address);
        assert_eq!(handle, format!("blob:{}", hex(&tag[..16])));
        let entry = Holder {
            kind: HolderKind::JournalEntry,
            ..session
        };
        let others = [
            key.handle(entry, &address),
            key.handle(Holder { id: "8", ..session }, &address),
            key.handle(session, &sha256(b"another")),
            HandleKey::new([8; 32]).handle(session, &address),
        ];
        assert!(!others.contains(&handle));
    }

    /// The root is RFC 9162's: of one leaf its own hash, and of more the left tree the largest full
    /// one. Red if a leaf is hashed as a node, or a tree of three is split after the first.
    #[test]
    fn the_root_is_the_merkle_tree_hash_of_the_digests() {
        let hash = |parts: &[&[u8]]| sha256(&parts.concat());
        let [a, b, c] = [sha256(b"a"), sha256(b"b"), sha256(b"c")];
        let [leaf_a, leaf_b, leaf_c] = [a, b, c].map(|leaf| hash(&[&[0x00], &leaf]));
        let pair = hash(&[&[0x01], &leaf_a, &leaf_b]);
        assert_eq!(
            merkle_root(&[]),
            of_hex("e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855")
        );
        assert_eq!(merkle_root(&[a]), leaf_a);
        assert_eq!(merkle_root(&[a, b]), pair);
        assert_eq!(merkle_root(&[a, b, c]), hash(&[&[0x01], &pair, &leaf_c]));
    }

    /// The grant of a client ends by itself, and that of an upload nobody took over. Red if a
    /// session's file is gone with a lease, or a host that stopped after an upload leaves it held for
    /// ever.
    #[test]
    fn a_client_and_an_upload_hold_a_blob_by_a_lease() {
        let leases = Leases {
            upload_ms: 1,
            grant_ms: 10,
        };
        for kind in HolderKind::ALL {
            let until = match kind {
                HolderKind::Client => Some(15),
                HolderKind::Upload => Some(6),
                _ => None,
            };
            assert_eq!(leases.grant_until(kind, 5), until, "{kind:?}");
        }
    }
}
