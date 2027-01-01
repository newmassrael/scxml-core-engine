// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The blobs of ADR 0153 sealed (D8).
//!
//! - **The address** is the entry every grant of a blob is kept under (`Sealed::blob_entry`), a
//!   keyed digest, so nobody tells from the medium which known file is there. The address itself is
//!   in the blob's record, with the length of its chunks and the Merkle root over their digests,
//!   sealed for the store [`STORE_BLOBS`] and bound to the entry, the size and the number its chunks
//!   are kept under ([`blob_binding`]).
//! - **A chunk** is two records: its bytes, for the store [`STORE_BLOB_CHUNKS`], and its digest, for
//!   [`STORE_BLOB_DIGESTS`], so that a reader has every digest of a blob without one of its chunks.
//!   Both are bound to the number of the upload that wrote the chunk, its index and whether it is the
//!   last ([`chunk_binding`]): one moved to another blob or index, repeated, or made the last does
//!   not open. The address is not known while the chunks are written; the blob's record binds it to
//!   the number.
//! - **A grant**'s holder and handle are kept as their entries ([`Sealed::digest_of`]), and the two
//!   themselves with the address and who it was given for in a record for [`STORE_BLOB_GRANTS`], bound to the kind,
//!   the two entries and the blob's. A grant the wrapped store gives itself, to what it keeps under
//!   numbers of its own (`HolderKind::is_the_stores`), has no record: its holder is the wrapped
//!   store's, its handle the blob's entry, and what the holder names is in the holder's own record.
//!   An invocation's is the id of the identity the wrapped store keeps, whose texts are entries: a
//!   holder is asked for by its own, and a listing of the grants answers the wrapped store's.
//! - In the clear: the sizes and the counts, the kinds of holders, whether a chunk is the last, the
//!   leases and the marks.
//!
//! What does not open is answered as `BlobForm` says, as what is corrupt and not as a failure.

use sce_forge_runtime::cbor::{
    read_array_len, read_bytes, read_bytes_exact, read_text, read_uint_upto, take_null,
    write_array_head, write_bytes, write_null, write_text, write_uint,
};
use sce_forge_runtime::codec::{CodecError, SceCursor};
use sce_rust_session_store::blob::{
    address_named, invocation, invocation_named, named_by, Chunk, ChunkDigest, ChunkPlace,
    Finishing, Grant, GrantChange, GrantPlace, GrantRow, Holder, HolderKind,
};
use sce_rust_session_store::{
    moment, Actor, ActorName, Address, BlobForm, BlobRow, BlobStore, BlobUsage, Failure, HeldBlob,
    KeptIdentity, OperationIdentity,
};
use zeroize::Zeroizing;

use super::journal::{actor_of, write_actor};
use super::{
    decoded, encoded, expect_items, open_parts, parts, Reseal, Resealed, SealError, Sealed,
};
use crate::cose::put;

/// The name the rows of the blobs of a `BlobStore` are sealed for.
pub const STORE_BLOBS: &str = "blobs";
/// The name the bytes of their chunks are sealed for.
pub const STORE_BLOB_CHUNKS: &str = "blob_chunks";
/// The name the digests of their chunks are sealed for.
pub const STORE_BLOB_DIGESTS: &str = "blob_digests";
/// The name the grants of them are sealed for.
pub const STORE_BLOB_GRANTS: &str = "blob_grants";

/// How many rows a re-seal pass lists at a time. The chunks among them are read one at a time.
const PAGE: usize = 256;

/// What the record of the blob kept under `entry` is sealed for, each number as eight bytes, most
/// significant first.
fn blob_binding(entry: &Address, size: u64, chunks: u64) -> Vec<u8> {
    let mut bound = Vec::with_capacity(entry.len() + 16);
    bound.extend_from_slice(entry);
    bound.extend_from_slice(&size.to_be_bytes());
    bound.extend_from_slice(&chunks.to_be_bytes());
    bound
}

/// What the two records of the chunk at `place` are sealed for.
fn chunk_binding(place: ChunkPlace, last: bool) -> [u8; 13] {
    let mut bound = [0; 13];
    bound[..8].copy_from_slice(&place.chunks.to_be_bytes());
    bound[8..12].copy_from_slice(&place.index.to_be_bytes());
    bound[12] = u8::from(last);
    bound
}

/// What the record of the grant at `place`, whose names are entries, of the blob kept under `entry`
/// is sealed for: a CBOR array, so no two places bind alike.
fn grant_binding(place: &GrantPlace, entry: &Address) -> Vec<u8> {
    encoded(place.holder.len() + place.handle.len() + 48, |w| {
        put(write_array_head(w, 4));
        put(write_uint(w, place.kind.number()));
        put(write_text(w, &place.holder));
        put(write_text(w, &place.handle));
        put(write_bytes(w, entry));
    })
    .to_vec()
}

/// The payload of a blob's record: `[address, chunk bytes, root]`, or `[address, record]` for a row
/// another sealing store gives.
fn blob_payload(address: &Address, form: &BlobForm) -> Zeroizing<Vec<u8>> {
    match form {
        BlobForm::Clear { chunk_bytes, root } => encoded(80, |w| {
            put(write_array_head(w, 3));
            put(write_bytes(w, address));
            put(write_uint(w, u64::from(*chunk_bytes)));
            put(write_bytes(w, root));
        }),
        BlobForm::Sealed(record) => encoded(record.len() + 48, |w| {
            put(write_array_head(w, 2));
            put(write_bytes(w, address));
            put(write_bytes(w, record));
        }),
    }
}

fn address_of(c: &mut SceCursor<'_>) -> Result<Address, CodecError> {
    let bytes = read_bytes_exact(c, std::mem::size_of::<Address>())?;
    Address::try_from(bytes).map_err(|_| CodecError::CborWrongLength)
}

/// What [`blob_payload`] wrote.
fn blob_of(plaintext: &[u8]) -> Result<(Address, BlobForm), SealError> {
    decoded(plaintext, |c| match read_array_len(c)? {
        3 => Ok((
            address_of(c)?,
            BlobForm::Clear {
                chunk_bytes: read_uint_upto(c, u64::from(u32::MAX))? as u32,
                root: address_of(c)?,
            },
        )),
        2 => Ok((
            address_of(c)?,
            BlobForm::Sealed(read_bytes(c, None)?.to_vec()),
        )),
        _ => Err(CodecError::CborWrongLength),
    })
}

/// The payload of the record of a grant of the blob of `address`: `[address, holder, handle, who it
/// was given for or null, sealed]`, the last what the write gave beside it, empty unless its writer is
/// itself a sealing store.
fn grant_payload(
    address: &Address,
    holder: &str,
    handle: &str,
    by: Option<Actor<'_>>,
    sealed: &[u8],
) -> Zeroizing<Vec<u8>> {
    let actor = by.map_or(0, |by| {
        by.instance.len() + by.issuer.len() + by.subject.len() + by.method.len() + 30
    });
    encoded(
        holder.len() + handle.len() + actor + sealed.len() + 64,
        |w| {
            put(write_array_head(w, 5));
            put(write_bytes(w, address));
            put(write_text(w, holder));
            put(write_text(w, handle));
            match by {
                Some(by) => write_actor(
                    w,
                    Actor {
                        proved_ms: moment(by.proved_ms),
                        ..by
                    },
                ),
                None => put(write_null(w)),
            }
            put(write_bytes(w, sealed));
        },
    )
}

/// What a grant's record holds.
struct Given {
    address: Address,
    holder: String,
    handle: String,
    by: Option<ActorName>,
    sealed: Vec<u8>,
}

/// What [`grant_payload`] wrote.
fn given(plaintext: &[u8]) -> Result<Given, SealError> {
    decoded(plaintext, |c| {
        expect_items(c, 5)?;
        let address = address_of(c)?;
        let holder = read_text(c, None)?.to_string();
        let handle = read_text(c, None)?.to_string();
        let by = if take_null(c)? {
            None
        } else {
            Some(actor_of(c)?)
        };
        Ok(Given {
            address,
            holder,
            handle,
            by,
            sealed: read_bytes(c, None)?.to_vec(),
        })
    })
}

/// A change of the grants as the wrapped store is given it, what it borrows kept here.
pub(super) enum Changed {
    Give {
        entry: Address,
        place: GrantPlace,
        until_ms: Option<u64>,
        record: Vec<u8>,
    },
    Lease {
        entry: Address,
        place: GrantPlace,
        until_ms: u64,
        record: Vec<u8>,
    },
    End(GrantPlace),
    EndAll {
        kind: HolderKind,
        holder: String,
    },
}

fn holder(place: &GrantPlace) -> Holder<'_> {
    Holder {
        kind: place.kind,
        id: &place.holder,
    }
}

impl Changed {
    pub(super) fn given(&self) -> GrantChange<'_> {
        match self {
            Self::Give {
                entry,
                place,
                until_ms,
                record,
            } => GrantChange::Give {
                address: entry,
                grant: Grant {
                    holder: holder(place),
                    handle: &place.handle,
                    until_ms: *until_ms,
                    by: None,
                    sealed: record,
                },
            },
            Self::Lease {
                entry,
                place,
                until_ms,
                record,
            } => GrantChange::Lease {
                address: entry,
                holder: holder(place),
                handle: &place.handle,
                until_ms: *until_ms,
                sealed: record,
            },
            Self::End(place) => GrantChange::End {
                holder: holder(place),
                handle: &place.handle,
            },
            Self::EndAll { kind, holder } => GrantChange::EndAll {
                holder: Holder {
                    kind: *kind,
                    id: holder,
                },
            },
        }
    }
}

impl<S> Sealed<S> {
    /// The place the grant `holder` has under `handle` is kept at: for a holder the wrapped store
    /// names, its own, under the entry of the address the handle writes.
    fn grant_entry(&self, holder: Holder<'_>, handle: &str) -> GrantPlace {
        let named = address_named(handle).filter(|_| holder.kind.is_the_stores());
        GrantPlace {
            kind: holder.kind,
            holder: self.holder_entry(holder),
            handle: match named {
                Some(address) => named_by(&self.blob_entry(&address)),
                None => self.digest_of(handle),
            },
        }
    }

    /// What `holder` is kept as.
    fn holder_entry(&self, holder: Holder<'_>) -> String {
        if !holder.kind.is_the_stores() {
            return self.digest_of(holder.id);
        }
        let named = match holder.kind {
            HolderKind::Invocation => invocation_named(holder.id),
            _ => None,
        };
        match named.as_ref().map(KeptIdentity::identity) {
            Some(OperationIdentity::Invocation(identity)) => {
                invocation(&self.indexed_identity(&identity).identity())
            }
            Some(OperationIdentity::Fact(_)) | None => holder.id.to_string(),
        }
    }

    /// `changes` as the wrapped store is given them.
    pub(super) fn seal_changes(
        &self,
        changes: &[GrantChange<'_>],
    ) -> Result<Vec<Changed>, Failure> {
        changes
            .iter()
            .map(|change| {
                Ok(match change {
                    GrantChange::Give { address, grant } => {
                        let entry = self.blob_entry(address);
                        let (place, record) = self.seal_grant(address, &entry, grant)?;
                        Changed::Give {
                            entry,
                            place,
                            until_ms: grant.until_ms,
                            record,
                        }
                    }
                    GrantChange::Lease {
                        address,
                        holder,
                        handle,
                        until_ms,
                        sealed,
                    } => {
                        let entry = self.blob_entry(address);
                        let grant = Grant {
                            holder: *holder,
                            handle,
                            until_ms: Some(*until_ms),
                            by: None,
                            sealed,
                        };
                        let (place, record) = self.seal_grant(address, &entry, &grant)?;
                        Changed::Lease {
                            entry,
                            place,
                            until_ms: *until_ms,
                            record,
                        }
                    }
                    GrantChange::End { holder, handle } => {
                        Changed::End(self.grant_entry(*holder, handle))
                    }
                    GrantChange::EndAll { holder } => Changed::EndAll {
                        kind: holder.kind,
                        holder: self.holder_entry(*holder),
                    },
                })
            })
            .collect()
    }

    /// The place `grant`, of the blob of `address` kept under `entry`, is kept at, and its record.
    fn seal_grant(
        &self,
        address: &Address,
        entry: &Address,
        grant: &Grant<'_>,
    ) -> Result<(GrantPlace, Vec<u8>), Failure> {
        let place = self.grant_entry(grant.holder, grant.handle);
        let payload = grant_payload(
            address,
            grant.holder.id,
            grant.handle,
            grant.by,
            grant.sealed,
        );
        let record = self.seal(STORE_BLOB_GRANTS, &grant_binding(&place, entry), &payload)?;
        Ok((place, record))
    }

    /// The form the row of the blob of `address` is given in.
    fn seal_blob(
        &self,
        address: &Address,
        size: u64,
        chunks: u64,
        form: &BlobForm,
    ) -> Result<BlobForm, Failure> {
        let bound = blob_binding(&self.blob_entry(address), size, chunks);
        self.seal(STORE_BLOBS, &bound, &blob_payload(address, form))
            .map(BlobForm::Sealed)
    }

    /// The chunk `chunk` as the wrapped store is given it at `place`.
    fn seal_chunk(&self, place: ChunkPlace, chunk: &Chunk) -> Result<Chunk, Failure> {
        let bound = chunk_binding(place, chunk.last);
        Ok(Chunk {
            last: chunk.last,
            digest: self.seal(STORE_BLOB_DIGESTS, &bound, &chunk.digest)?,
            bytes: self.seal(STORE_BLOB_CHUNKS, &bound, &chunk.bytes)?,
        })
    }

    /// What `record` holds for the row of `store` it is read from, or `None` when it is not what the
    /// store wrote there. A record sealed under a key that is not held is a failure: it may be whole.
    fn open_whole(
        &self,
        store: &str,
        indexed: &[u8],
        record: &[u8],
    ) -> Result<Option<Zeroizing<Vec<u8>>>, Failure> {
        let Ok(split) = parts(record) else {
            return Ok(None);
        };
        let keys = self.keys();
        let key = keys
            .key(split.key_id)
            .ok_or_else(|| SealError::UnknownKey(split.key_id.to_string()))?;
        Ok(open_parts(key, &split, store, indexed).ok())
    }

    /// The address and the form of the row of a blob, read as `form` under `entry`, or `None` when
    /// that is not what was written there.
    fn open_blob(
        &self,
        entry: &Address,
        size: u64,
        chunks: u64,
        form: &BlobForm,
    ) -> Result<Option<(Address, BlobForm)>, Failure> {
        let BlobForm::Sealed(record) = form else {
            return Ok(None);
        };
        let bound = blob_binding(entry, size, chunks);
        let plaintext = self.open_whole(STORE_BLOBS, &bound, record)?;
        Ok(plaintext.and_then(|plaintext| blob_of(&plaintext).ok()))
    }

    /// The bytes `sealed`, a chunk's record for `store`, holds.
    fn open_of_chunk(
        &self,
        store: &str,
        place: ChunkPlace,
        last: bool,
        sealed: &[u8],
    ) -> Result<Option<Vec<u8>>, Failure> {
        let opened = self.open_whole(store, &chunk_binding(place, last), sealed)?;
        Ok(opened.map(|mut bytes| std::mem::take(&mut *bytes)))
    }

    /// The chunk `kept` holds at `place`, or `None` when it is not what was written there.
    fn open_chunk(&self, place: ChunkPlace, kept: &Chunk) -> Result<Option<Chunk>, Failure> {
        let of = |store, sealed: &[u8]| self.open_of_chunk(store, place, kept.last, sealed);
        let digest = of(STORE_BLOB_DIGESTS, &kept.digest)?;
        let bytes = of(STORE_BLOB_CHUNKS, &kept.bytes)?;
        Ok(digest.zip(bytes).map(|(digest, bytes)| Chunk {
            last: kept.last,
            digest,
            bytes,
        }))
    }

    /// What the record of `kept`, a grant's row in the wrapped store, says: what a holder of no kind
    /// the store names was given.
    fn opened_given(&self, kept: GrantRow) -> Result<GrantRow, Failure> {
        let given = self.open_grant(&kept)?;
        Ok(GrantRow {
            place: GrantPlace {
                kind: kept.place.kind,
                holder: given.holder,
                handle: given.handle,
            },
            address: given.address,
            until_ms: kept.until_ms,
            by: given.by,
            sealed: given.sealed,
        })
    }

    /// What the record of `kept`, a grant's row in the wrapped store, holds.
    fn open_grant(&self, kept: &GrantRow) -> Result<Given, Failure> {
        let bound = grant_binding(&kept.place, &kept.address);
        Ok(given(&self.open(
            STORE_BLOB_GRANTS,
            &bound,
            &kept.sealed,
        )?)?)
    }
}

impl<S: BlobStore> Sealed<S> {
    /// `kept`, a grant's row in the wrapped store, opened. One the wrapped store gave itself has no
    /// record, and its address is read from its blob's.
    fn opened_grant(&self, kept: GrantRow) -> Result<GrantRow, Failure> {
        if !kept.place.kind.is_the_stores() {
            return self.opened_given(kept);
        }
        let blob = self
            .inner
            .held_blob(holder(&kept.place), &kept.place.handle, 0)?
            .ok_or(SealError::Refused)?;
        let (address, _) = self
            .open_blob(&blob.address, blob.size, blob.chunks, &blob.form)?
            .ok_or(SealError::Refused)?;
        Ok(GrantRow {
            place: GrantPlace {
                handle: named_by(&address),
                ..kept.place
            },
            address,
            ..kept
        })
    }

    /// `kept`, a blob's row in the wrapped store, opened.
    fn opened_blob_row(&self, kept: BlobRow) -> Result<BlobRow, Failure> {
        let (address, form) = self
            .open_blob(&kept.address, kept.size, kept.chunks, &kept.form)?
            .ok_or(SealError::Refused)?;
        Ok(BlobRow {
            address,
            form,
            ..kept
        })
    }

    /// The row of `blob` as the wrapped store keeps it, if it holds one.
    fn blob_at(&self, blob: u64) -> Result<Option<BlobRow>, Failure> {
        let Some(before) = blob.checked_sub(1) else {
            return Ok(None);
        };
        let rows = self.inner.blobs_after(Some(before), 1)?;
        Ok(rows.into_iter().find(|row| row.blob == blob))
    }

    /// Write every row of blobs sealed under a key other than the active one again under the active
    /// one: the blobs', the chunks', one of them in memory at a time, and the grants'. Each is the
    /// wrapped store's replacement from what the pass read, so one another process changed or deleted
    /// in between is left for a later pass; one that does not open is counted and left.
    ///
    /// An upload begun under the key before may still write chunks under it in a process that was not
    /// given the keys again, and so may a finish: a pass that answers nothing left is the last one
    /// once every process seals under the active key.
    pub fn reseal_blobs(&self) -> Result<Resealed, Failure> {
        let mut resealed = Resealed::default();
        self.reseal_blob_rows(&mut resealed)?;
        self.reseal_blob_chunks(&mut resealed)?;
        self.reseal_blob_grants(&mut resealed)?;
        Ok(resealed)
    }

    fn reseal_blob_rows(&self, resealed: &mut Resealed) -> Result<(), Failure> {
        let mut after = None;
        loop {
            let page = self.inner.blobs_after(after, PAGE)?;
            let Some(last) = page.last().map(|row| row.blob) else {
                return Ok(());
            };
            for row in page {
                let BlobForm::Sealed(record) = &row.form else {
                    resealed.refused += 1;
                    continue;
                };
                let bound = blob_binding(&row.address, row.size, row.chunks);
                match self.reseal_record(STORE_BLOBS, &bound, record)? {
                    Reseal::Current => {}
                    Reseal::Refused => resealed.refused += 1,
                    Reseal::Record(record) => resealed.count(self.inner.reseal_blob(
                        row.blob,
                        &row.form,
                        &BlobForm::Sealed(record),
                    )?),
                }
            }
            after = Some(last);
        }
    }

    fn reseal_blob_chunks(&self, resealed: &mut Resealed) -> Result<(), Failure> {
        let mut after = None;
        loop {
            let page = self.inner.chunks_after(after, PAGE)?;
            let Some(last) = page.last().copied() else {
                return Ok(());
            };
            for place in page {
                // One that is gone since it was listed was swept.
                let Some(kept) = self.inner.chunk(place)? else {
                    continue;
                };
                let bound = chunk_binding(place, kept.last);
                let mut sealed = kept.clone();
                let mut current = true;
                let mut refused = false;
                for (store, record) in [
                    (STORE_BLOB_DIGESTS, &mut sealed.digest),
                    (STORE_BLOB_CHUNKS, &mut sealed.bytes),
                ] {
                    match self.reseal_record(store, &bound, record)? {
                        Reseal::Current => {}
                        Reseal::Refused => refused = true,
                        Reseal::Record(again) => {
                            *record = again;
                            current = false;
                        }
                    }
                }
                if refused {
                    resealed.refused += 1;
                } else if !current {
                    resealed.count(self.inner.reseal_chunk(place, &kept, &sealed)?);
                }
            }
            after = Some(last);
        }
    }

    fn reseal_blob_grants(&self, resealed: &mut Resealed) -> Result<(), Failure> {
        let mut after: Option<GrantPlace> = None;
        loop {
            let page = self.inner.blob_grants_after(after.as_ref(), PAGE)?;
            let Some(last) = page.last().map(|row| row.place.clone()) else {
                return Ok(());
            };
            for row in page {
                if row.place.kind.is_the_stores() {
                    continue;
                }
                let bound = grant_binding(&row.place, &row.address);
                match self.reseal_record(STORE_BLOB_GRANTS, &bound, &row.sealed)? {
                    Reseal::Current => {}
                    Reseal::Refused => resealed.refused += 1,
                    Reseal::Record(record) => resealed.count(self.inner.reseal_blob_grant(
                        &row.place,
                        &row.sealed,
                        &record,
                    )?),
                }
            }
            after = Some(last);
        }
    }
}

impl<S: BlobStore> BlobStore for Sealed<S> {
    fn stage_blob(&self, holder: Holder<'_>, bound: u64, until_ms: u64) -> Result<u64, Failure> {
        let id = self.digest_of(holder.id);
        let holder = Holder { id: &id, ..holder };
        self.inner.stage_blob(holder, bound, until_ms)
    }

    fn keep_chunk(
        &self,
        place: ChunkPlace,
        chunk: &Chunk,
        now_ms: u64,
        until_ms: u64,
    ) -> Result<bool, Failure> {
        let sealed = self.seal_chunk(place, chunk)?;
        self.inner.keep_chunk(place, &sealed, now_ms, until_ms)
    }

    fn finish_blob(&self, finishing: &Finishing<'_>) -> Result<bool, Failure> {
        let entry = self.blob_entry(finishing.address);
        // Its chunks are the upload's, or the finish leaves the form of the blob there is.
        let form = self.seal_blob(
            finishing.address,
            finishing.size,
            finishing.upload,
            finishing.form,
        )?;
        let (place, record) = self.seal_grant(finishing.address, &entry, &finishing.grant)?;
        self.inner.finish_blob(&Finishing {
            address: &entry,
            form: &form,
            grant: Grant {
                holder: holder(&place),
                handle: &place.handle,
                until_ms: finishing.grant.until_ms,
                by: None,
                sealed: &record,
            },
            ..*finishing
        })
    }

    fn change_grants(&self, changes: &[GrantChange<'_>]) -> Result<bool, Failure> {
        let changed = self.seal_changes(changes)?;
        let given: Vec<GrantChange<'_>> = changed.iter().map(Changed::given).collect();
        self.inner.change_grants(&given)
    }

    fn held_blob(
        &self,
        holder: Holder<'_>,
        handle: &str,
        now_ms: u64,
    ) -> Result<Option<HeldBlob>, Failure> {
        let place = self.grant_entry(holder, handle);
        let kept = self
            .inner
            .held_blob(self::holder(&place), &place.handle, now_ms)?;
        kept.map(|kept| {
            let opened = self.open_blob(&kept.address, kept.size, kept.chunks, &kept.form)?;
            Ok(match (opened, kept.form) {
                (Some((address, form)), _) => HeldBlob {
                    address,
                    form,
                    ..kept
                },
                (None, BlobForm::Sealed(record)) => HeldBlob {
                    form: BlobForm::Sealed(record),
                    ..kept
                },
                // No sealing store writes a row in the clear.
                (None, BlobForm::Clear { .. }) => HeldBlob {
                    form: BlobForm::Sealed(Vec::new()),
                    ..kept
                },
            })
        })
        .transpose()
    }

    fn blob_usage(&self, holder: Holder<'_>, now_ms: u64) -> Result<BlobUsage, Failure> {
        let id = self.holder_entry(holder);
        self.inner.blob_usage(Holder { id: &id, ..holder }, now_ms)
    }

    fn chunk_digests(&self, chunks: u64) -> Result<Vec<ChunkDigest>, Failure> {
        let mut digests = Vec::new();
        for kept in self.inner.chunk_digests(chunks)? {
            let place = ChunkPlace {
                chunks,
                index: kept.index,
            };
            let opened = self.open_of_chunk(STORE_BLOB_DIGESTS, place, kept.last, &kept.digest)?;
            digests.extend(opened.map(|digest| ChunkDigest { digest, ..kept }));
        }
        Ok(digests)
    }

    fn chunk(&self, place: ChunkPlace) -> Result<Option<Chunk>, Failure> {
        match self.inner.chunk(place)? {
            Some(kept) => self.open_chunk(place, &kept),
            None => Ok(None),
        }
    }

    fn mark_corrupt(&self, chunks: u64) -> Result<bool, Failure> {
        self.inner.mark_corrupt(chunks)
    }

    fn sweep_blobs(&self, now_ms: u64, limit: usize) -> Result<bool, Failure> {
        self.inner.sweep_blobs(now_ms, limit)
    }

    fn blobs_after(&self, after: Option<u64>, limit: usize) -> Result<Vec<BlobRow>, Failure> {
        let rows = self.inner.blobs_after(after, limit)?;
        rows.into_iter()
            .map(|row| self.opened_blob_row(row))
            .collect()
    }

    /// The row of `blob`, opened and held to `held`, sealed again with `sealed`.
    fn reseal_blob(&self, blob: u64, held: &BlobForm, sealed: &BlobForm) -> Result<bool, Failure> {
        let Some(kept) = self.blob_at(blob)? else {
            return Ok(false);
        };
        let was = kept.form.clone();
        let opened = self.opened_blob_row(kept)?;
        if opened.form != *held {
            return Ok(false);
        }
        let form = self.seal_blob(&opened.address, opened.size, opened.chunks, sealed)?;
        self.inner.reseal_blob(blob, &was, &form)
    }

    fn chunks_after(
        &self,
        after: Option<ChunkPlace>,
        limit: usize,
    ) -> Result<Vec<ChunkPlace>, Failure> {
        self.inner.chunks_after(after, limit)
    }

    /// The chunk at `place`, opened and held to `held`, sealed again as `sealed`.
    fn reseal_chunk(
        &self,
        place: ChunkPlace,
        held: &Chunk,
        sealed: &Chunk,
    ) -> Result<bool, Failure> {
        let Some(kept) = self.inner.chunk(place)? else {
            return Ok(false);
        };
        if self.open_chunk(place, &kept)?.as_ref() != Some(held) {
            return Ok(false);
        }
        self.inner
            .reseal_chunk(place, &kept, &self.seal_chunk(place, sealed)?)
    }

    /// In the order of the entries the grants are kept by.
    fn blob_grants_after(
        &self,
        after: Option<&GrantPlace>,
        limit: usize,
    ) -> Result<Vec<GrantRow>, Failure> {
        let after = after.map(|place| GrantPlace {
            // A listing answers a holder the store names as the store does.
            holder: if place.kind.is_the_stores() {
                place.holder.clone()
            } else {
                self.holder_entry(holder(place))
            },
            ..self.grant_entry(holder(place), &place.handle)
        });
        let rows = self.inner.blob_grants_after(after.as_ref(), limit)?;
        rows.into_iter().map(|row| self.opened_grant(row)).collect()
    }

    /// In the order of the entries the handles are kept under.
    fn blob_grants_of(&self, holder: Holder<'_>) -> Result<Vec<GrantRow>, Failure> {
        let id = self.holder_entry(holder);
        let rows = self.inner.blob_grants_of(Holder { id: &id, ..holder })?;
        rows.into_iter().map(|row| self.opened_grant(row)).collect()
    }

    fn blob_grant(&self, place: &GrantPlace) -> Result<Option<GrantRow>, Failure> {
        let entry = self.grant_entry(holder(place), &place.handle);
        let row = self.inner.blob_grant(&entry)?;
        row.map(|row| self.opened_grant(row)).transpose()
    }

    /// The grant at `place`, opened and held to `held`, sealed again with `sealed`.
    fn reseal_blob_grant(
        &self,
        place: &GrantPlace,
        held: &[u8],
        sealed: &[u8],
    ) -> Result<bool, Failure> {
        // A grant the wrapped store gave has nothing sealed beside it.
        if place.kind.is_the_stores() {
            return Ok(false);
        }
        let entry = self.grant_entry(holder(place), &place.handle);
        let Some(kept) = self.inner.blob_grant(&entry)? else {
            return Ok(false);
        };
        let opened = self.open_grant(&kept)?;
        if opened.sealed != held {
            return Ok(false);
        }
        let by = opened.by.as_ref().map(ActorName::actor);
        let record = self.seal(
            STORE_BLOB_GRANTS,
            &grant_binding(&entry, &kept.address),
            &grant_payload(&opened.address, &opened.holder, &opened.handle, by, sealed),
        )?;
        self.inner.reseal_blob_grant(&entry, &kept.sealed, &record)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A chunk is bound by where it is and whether it is the last, a blob by its size and its chunks.
    /// Red if one of them is left out, so that a record moved there would open.
    #[test]
    fn no_two_places_bind_alike() {
        let chunk = |chunks, index, last| chunk_binding(ChunkPlace { chunks, index }, last);
        let bound = chunk(1, 2, false);
        for other in [
            chunk(2, 2, false),
            chunk(1, 3, false),
            chunk(1, 2, true),
            chunk(2, 1, false),
        ] {
            assert_ne!(other, bound);
        }
        let bound = blob_binding(&[1; 32], 2, 3);
        for other in [([2; 32], 2, 3), ([1; 32], 3, 3), ([1; 32], 2, 2)] {
            assert_ne!(blob_binding(&other.0, other.1, other.2), bound);
        }
        let place = |kind, holder: &str, handle: &str| GrantPlace {
            kind,
            holder: holder.to_string(),
            handle: handle.to_string(),
        };
        let bound = grant_binding(&place(HolderKind::Client, "ab", "c"), &[1; 32]);
        for (other, entry) in [
            (place(HolderKind::Session, "ab", "c"), [1; 32]),
            (place(HolderKind::Client, "a", "bc"), [1; 32]),
            (place(HolderKind::Client, "ab", "c"), [2; 32]),
        ] {
            assert_ne!(grant_binding(&other, &entry), bound);
        }
    }

    /// Both forms of a blob's row are read back as they were written, and neither passes for the
    /// other. Red if a store that seals what a sealing store gives loses its record.
    #[test]
    fn a_form_is_read_back_as_it_was_written() {
        let address = [5; 32];
        let clear = BlobForm::Clear {
            chunk_bytes: u32::MAX,
            root: [6; 32],
        };
        for form in [clear, BlobForm::Sealed(b"record".to_vec())] {
            let held = blob_of(&blob_payload(&address, &form));
            assert_eq!(held, Ok((address, form)));
        }
        assert!(blob_of(b"").is_err(), "an empty payload");
    }
}
