// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The blobs of a store in memory (module [`crate::blob`]).

use std::collections::{BTreeMap, BTreeSet};
use std::ops::Bound;

use super::MemoryStore;
use crate::blob::{
    rules, BlobForm, BlobRow, BlobStore, BlobUsage, Chunk, ChunkDigest, ChunkPlace, Finishing,
    Grant, GrantChange, GrantPlace, GrantRow, HeldBlob, Holder, HolderKind,
};
use crate::journal::ActorName;
use crate::values::Address;
use crate::{moment, Failure};

/// What the store keeps of blobs.
#[derive(Default)]
pub(super) struct BlobRecords {
    /// Each blob by its number, those that are collected among them until their chunks are gone.
    blobs: BTreeMap<u64, Blob>,
    /// The one kept blob of each address.
    kept: BTreeMap<Address, u64>,
    /// The blobs no grant names any more.
    collecting: BTreeSet<u64>,
    chunks: BTreeMap<ChunkPlace, Chunk>,
    grants: BTreeMap<GrantPlace, Given>,
    uploads: BTreeMap<u64, Upload>,
}

struct Blob {
    address: Address,
    size: u64,
    chunks: u64,
    form: BlobForm,
    corrupt: bool,
    grants: u64,
}

struct Given {
    blob: u64,
    until_ms: Option<u64>,
    by: Option<ActorName>,
    sealed: Vec<u8>,
}

/// An upload, or what one left: its lease ended and its chunks are the sweep's.
struct Upload {
    kind: HolderKind,
    holder: String,
    bound: u64,
    until_ms: u64,
    /// The number its chunks are under, which is another than its own once it repaired a blob.
    chunks: u64,
}

fn place_of(holder: Holder<'_>, handle: &str) -> GrantPlace {
    GrantPlace {
        kind: holder.kind,
        holder: holder.id.to_string(),
        handle: handle.to_string(),
    }
}

impl BlobRecords {
    /// The row of `grant`, kept at `place`.
    fn row(&self, place: &GrantPlace, grant: &Given) -> Option<GrantRow> {
        self.blobs.get(&grant.blob).map(|blob| GrantRow {
            place: place.clone(),
            address: blob.address,
            until_ms: grant.until_ms,
            by: grant.by.clone(),
            sealed: grant.sealed.clone(),
        })
    }

    /// The places of the chunks kept under `chunks`, at most `limit` of them.
    fn places(&self, chunks: u64, limit: usize) -> Vec<ChunkPlace> {
        let all = ChunkPlace { chunks, index: 0 }..=ChunkPlace {
            chunks,
            index: u32::MAX,
        };
        self.chunks
            .range(all)
            .take(limit)
            .map(|(place, _)| *place)
            .collect()
    }

    /// The places of the grants of `holder`.
    fn places_of(&self, holder: Holder<'_>) -> Vec<GrantPlace> {
        self.grants
            .range(place_of(holder, "")..)
            .take_while(|(place, _)| place.kind == holder.kind && place.holder == holder.id)
            .map(|(place, _)| place.clone())
            .collect()
    }

    /// Give `grant` of `blob`, count it, and answer the blob the handle named before.
    fn give(&mut self, blob: u64, grant: &Grant<'_>) -> Option<u64> {
        let place = place_of(grant.holder, grant.handle);
        let given = grant.until_ms.map(moment);
        let until_ms = match self.grants.get(&place) {
            Some(held) if held.blob == blob => rules::renewed(held.until_ms, given),
            _ => given,
        };
        let before = self.end(&place);
        self.grants.insert(
            place,
            Given {
                blob,
                until_ms,
                by: grant.by.map(|by| by.to_name()),
                sealed: grant.sealed.to_vec(),
            },
        );
        if let Some(blob) = self.blobs.get_mut(&blob) {
            blob.grants += 1;
        }
        before
    }

    /// End the grant at `place`, if there is one, and answer the blob it named.
    fn end(&mut self, place: &GrantPlace) -> Option<u64> {
        let ended = self.grants.remove(place)?;
        if let Some(blob) = self.blobs.get_mut(&ended.blob) {
            blob.grants -= 1;
        }
        Some(ended.blob)
    }

    /// Mark each of `blobs` that no grant names as collected.
    fn collect(&mut self, blobs: &BTreeSet<u64>) {
        for number in blobs {
            let Some(blob) = self.blobs.get(number).filter(|blob| blob.grants == 0) else {
                continue;
            };
            if self.collecting.insert(*number) {
                self.kept.remove(&blob.address);
            }
        }
    }

    fn finish(&mut self, finishing: &Finishing<'_>) -> bool {
        let Some(upload) = self
            .uploads
            .get_mut(&finishing.upload)
            .filter(|upload| rules::stands(Some(upload.until_ms), finishing.now_ms))
        else {
            return false;
        };
        let kept = self.kept.get(finishing.address).copied();
        let blob = match kept.and_then(|number| Some((number, self.blobs.get_mut(&number)?))) {
            Some((number, held)) => {
                if held.corrupt {
                    std::mem::swap(&mut held.chunks, &mut upload.chunks);
                    held.form = finishing.form.clone();
                    held.corrupt = false;
                }
                // What is left of it is the sweep's.
                upload.until_ms = 0;
                number
            }
            None => {
                let chunks = upload.chunks;
                self.uploads.remove(&finishing.upload);
                self.kept.insert(*finishing.address, finishing.upload);
                self.blobs.insert(
                    finishing.upload,
                    Blob {
                        address: *finishing.address,
                        size: finishing.size,
                        chunks,
                        form: finishing.form.clone(),
                        corrupt: false,
                        grants: 0,
                    },
                );
                finishing.upload
            }
        };
        let before = self.give(blob, &finishing.grant).into_iter().collect();
        self.collect(&before);
        true
    }

    fn change(&mut self, changes: &[GrantChange<'_>]) -> bool {
        let gives_of_none = changes.iter().any(|change| match change {
            GrantChange::Give { address, .. } => !self.kept.contains_key(*address),
            GrantChange::End { .. } | GrantChange::EndAll { .. } => false,
        });
        if gives_of_none {
            return false;
        }
        let mut ended = BTreeSet::new();
        for change in changes {
            match change {
                GrantChange::Give { address, grant } => {
                    if let Some(blob) = self.kept.get(*address).copied() {
                        ended.extend(self.give(blob, grant));
                    }
                }
                GrantChange::End { holder, handle } => {
                    ended.extend(self.end(&place_of(*holder, handle)));
                }
                GrantChange::EndAll { holder } => {
                    for place in self.places_of(*holder) {
                        ended.extend(self.end(&place));
                    }
                }
            }
        }
        self.collect(&ended);
        true
    }

    /// The grants whose end has come, at most `limit` of them.
    fn ended_grants(&self, now_ms: u64, limit: usize) -> Vec<GrantPlace> {
        self.grants
            .iter()
            .filter(|(_, grant)| !rules::stands(grant.until_ms, now_ms))
            .take(limit)
            .map(|(place, _)| place.clone())
            .collect()
    }

    /// The uploads whose lease ended, each with the number its chunks are under.
    fn ended_uploads(&self, now_ms: u64) -> Vec<(u64, u64)> {
        self.uploads
            .iter()
            .filter(|(_, upload)| !rules::stands(Some(upload.until_ms), now_ms))
            .map(|(number, upload)| (*number, upload.chunks))
            .collect()
    }

    /// Delete at most `left` chunks kept under `chunks`, and answer how many rows that leaves the
    /// call, and `None` when there may be more chunks.
    fn delete_chunks(&mut self, chunks: u64, left: usize) -> Option<usize> {
        let places = self.places(chunks, left);
        for place in &places {
            self.chunks.remove(place);
        }
        // The row of what they were of is one more.
        left.checked_sub(places.len() + 1)
    }

    fn sweep(&mut self, now_ms: u64, limit: usize) {
        let ended = self.ended_grants(now_ms, limit);
        let mut left = limit - ended.len();
        let blobs = ended.iter().filter_map(|place| self.end(place)).collect();
        self.collect(&blobs);
        for (number, chunks) in self.ended_uploads(now_ms) {
            let Some(after) = self.delete_chunks(chunks, left) else {
                return;
            };
            self.uploads.remove(&number);
            left = after;
        }
        for number in self.collecting.clone() {
            let chunks = self.blobs.get(&number).map(|blob| blob.chunks);
            let Some(after) = chunks.and_then(|chunks| self.delete_chunks(chunks, left)) else {
                return;
            };
            self.blobs.remove(&number);
            self.collecting.remove(&number);
            left = after;
        }
    }
}

impl BlobStore for MemoryStore {
    fn stage_blob(&self, holder: Holder<'_>, bound: u64, until_ms: u64) -> Result<u64, Failure> {
        let mut records = self.records();
        let number = records.next_number();
        records.blobs.uploads.insert(
            number,
            Upload {
                kind: holder.kind,
                holder: holder.id.to_string(),
                bound,
                until_ms: moment(until_ms),
                chunks: number,
            },
        );
        Ok(number)
    }

    fn keep_chunk(
        &self,
        place: ChunkPlace,
        chunk: &Chunk,
        now_ms: u64,
        until_ms: u64,
    ) -> Result<bool, Failure> {
        let blobs = &mut self.records().blobs;
        let Some(upload) = blobs
            .uploads
            .get_mut(&place.chunks)
            .filter(|upload| rules::stands(Some(upload.until_ms), now_ms))
        else {
            return Ok(false);
        };
        upload.until_ms = upload.until_ms.max(moment(until_ms));
        blobs.chunks.insert(place, chunk.clone());
        Ok(true)
    }

    fn finish_blob(&self, finishing: &Finishing<'_>) -> Result<bool, Failure> {
        Ok(self.records().blobs.finish(finishing))
    }

    fn change_grants(&self, changes: &[GrantChange<'_>]) -> Result<bool, Failure> {
        Ok(self.records().blobs.change(changes))
    }

    fn held_blob(
        &self,
        holder: Holder<'_>,
        handle: &str,
        now_ms: u64,
    ) -> Result<Option<HeldBlob>, Failure> {
        let blobs = &self.records().blobs;
        Ok(blobs
            .grants
            .get(&place_of(holder, handle))
            .filter(|grant| rules::stands(grant.until_ms, now_ms))
            .and_then(|grant| blobs.blobs.get(&grant.blob))
            .map(|blob| HeldBlob {
                address: blob.address,
                size: blob.size,
                chunks: blob.chunks,
                form: blob.form.clone(),
                corrupt: blob.corrupt,
            }))
    }

    fn blob_usage(&self, holder: Holder<'_>, now_ms: u64) -> Result<BlobUsage, Failure> {
        let blobs = &self.records().blobs;
        let mut usage = BlobUsage::default();
        for place in blobs.places_of(holder) {
            let Some(grant) = blobs
                .grants
                .get(&place)
                .filter(|grant| rules::stands(grant.until_ms, now_ms))
            else {
                continue;
            };
            usage.blobs += 1;
            usage.bytes += blobs.blobs.get(&grant.blob).map_or(0, |blob| blob.size);
        }
        for upload in blobs.uploads.values() {
            if upload.kind == holder.kind
                && upload.holder == holder.id
                && rules::stands(Some(upload.until_ms), now_ms)
            {
                usage.uploads += 1;
                usage.staged += upload.bound;
            }
        }
        Ok(usage)
    }

    fn chunk_digests(&self, chunks: u64) -> Result<Vec<ChunkDigest>, Failure> {
        let blobs = &self.records().blobs;
        Ok(blobs
            .places(chunks, usize::MAX)
            .into_iter()
            .filter_map(|place| {
                blobs.chunks.get(&place).map(|chunk| ChunkDigest {
                    index: place.index,
                    last: chunk.last,
                    digest: chunk.digest.clone(),
                })
            })
            .collect())
    }

    fn chunk(&self, place: ChunkPlace) -> Result<Option<Chunk>, Failure> {
        Ok(self.records().blobs.chunks.get(&place).cloned())
    }

    fn mark_corrupt(&self, chunks: u64) -> Result<bool, Failure> {
        let blobs = &mut self.records().blobs;
        let collecting = &blobs.collecting;
        let held = blobs
            .blobs
            .iter_mut()
            .find(|(number, blob)| blob.chunks == chunks && !collecting.contains(number));
        Ok(match held {
            Some((_, blob)) => {
                blob.corrupt = true;
                true
            }
            None => false,
        })
    }

    fn sweep_blobs(&self, now_ms: u64, limit: usize) -> Result<bool, Failure> {
        let blobs = &mut self.records().blobs;
        blobs.sweep(now_ms, limit);
        Ok(!blobs.ended_grants(now_ms, 1).is_empty()
            || !blobs.ended_uploads(now_ms).is_empty()
            || !blobs.collecting.is_empty())
    }

    fn blobs_after(&self, after: Option<u64>, limit: usize) -> Result<Vec<BlobRow>, Failure> {
        let from = after.map_or(Bound::Unbounded, Bound::Excluded);
        Ok(self
            .records()
            .blobs
            .blobs
            .range((from, Bound::Unbounded))
            .take(limit)
            .map(|(number, blob)| BlobRow {
                blob: *number,
                address: blob.address,
                size: blob.size,
                chunks: blob.chunks,
                form: blob.form.clone(),
            })
            .collect())
    }

    fn reseal_blob(&self, blob: u64, held: &BlobForm, sealed: &BlobForm) -> Result<bool, Failure> {
        Ok(match self.records().blobs.blobs.get_mut(&blob) {
            Some(kept) if kept.form == *held => {
                kept.form = sealed.clone();
                true
            }
            _ => false,
        })
    }

    fn chunks_after(
        &self,
        after: Option<ChunkPlace>,
        limit: usize,
    ) -> Result<Vec<ChunkPlace>, Failure> {
        let from = after.map_or(Bound::Unbounded, Bound::Excluded);
        Ok(self
            .records()
            .blobs
            .chunks
            .range((from, Bound::Unbounded))
            .take(limit)
            .map(|(place, _)| *place)
            .collect())
    }

    fn reseal_chunk(
        &self,
        place: ChunkPlace,
        held: &Chunk,
        sealed: &Chunk,
    ) -> Result<bool, Failure> {
        Ok(match self.records().blobs.chunks.get_mut(&place) {
            Some(kept) if kept == held => {
                *kept = sealed.clone();
                true
            }
            _ => false,
        })
    }

    fn blob_grants_after(
        &self,
        after: Option<&GrantPlace>,
        limit: usize,
    ) -> Result<Vec<GrantRow>, Failure> {
        let blobs = &self.records().blobs;
        let from = after.map_or(Bound::Unbounded, Bound::Excluded);
        Ok(blobs
            .grants
            .range::<GrantPlace, _>((from, Bound::Unbounded))
            .filter_map(|(place, grant)| blobs.row(place, grant))
            .take(limit)
            .collect())
    }

    fn blob_grant(&self, place: &GrantPlace) -> Result<Option<GrantRow>, Failure> {
        let blobs = &self.records().blobs;
        let grant = blobs.grants.get(place);
        Ok(grant.and_then(|grant| blobs.row(place, grant)))
    }

    fn reseal_blob_grant(
        &self,
        place: &GrantPlace,
        held: &[u8],
        sealed: &[u8],
    ) -> Result<bool, Failure> {
        Ok(match self.records().blobs.grants.get_mut(place) {
            Some(grant) if grant.sealed == held => {
                grant.sealed = sealed.to_vec();
                true
            }
            _ => false,
        })
    }
}
