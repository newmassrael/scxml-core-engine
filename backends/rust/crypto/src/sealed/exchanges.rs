// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The requests outbound exchanges keep (ADR 0150, D6) sealed (ADR 0109, D8).
//!
//! - An invocation's request is kept under the identity whose session and invoke are each the entry
//!   of their text, as a put-if's first result is (module `kv`), so neither is in the clear on the
//!   medium; its incarnation and its start are kept as they are, random bytes and a count that name
//!   no one.
//! - Its value is the record of the payload `[session, invoke, request]`, a CBOR array of the
//!   session's and the invoke's text and the request's bytes, sealed for the store
//!   [`STORE_EXCHANGE_REQUESTS`] and the identity's entry, so a request moved to another identity
//!   does not open, nor one changed by a byte; the time it was kept at is the wrapped store's.
//! - A request kept for the entry of a journal (ADR 0243, D6) is kept under its identity as given:
//!   the store's identity, the position, and the names of a machine, a seam and an operation, which
//!   the deployment's documents give and no value of a session is. Its value is the record of the
//!   payload `[request]`, sealed for the same store and the whole identity ([`fact_entry`]).
//! - The result of an invocation that made a blob (ADR 0153, "What ADR 0150 must change") is sealed
//!   as its request is, for the store [`STORE_INVOCATION_RESULTS`], so neither opens for the other;
//!   the blobs either names are given to the wrapped store by their entries, which holds them under
//!   the id of the identity it keeps them by.
//! - The lease a request is kept under is named to the wrapped store by its key's entry, under which
//!   that store holds it, and an operation a write is done with by the identity its request is kept
//!   under there.
//! - The wrapped store orders its requests by their entries, which say nothing of the identities'
//!   order, so a listing (`requests_after`) opens every request the store holds and orders the
//!   identities they hold: its cost grows with the store. A host lists them only for a re-seal
//!   pass, which reads the wrapped store's own listing.

use std::collections::BTreeMap;

use sce_forge_runtime::cbor::{
    read_bytes, read_text, write_array_head, write_bytes, write_text, write_uint,
};
use sce_rust_session_store::{
    Address, ExchangeStore, FactIdentity, Failure, HeldLease, Identity, Keeping, KeepingResult,
    KeptIdentity, KeptRequest, OperationIdentity,
};
use zeroize::Zeroizing;

use super::{decoded, encoded, expect_items, Reseal, Resealed, SealError, Sealed};
use crate::cose::put;

/// The name the requests of an `ExchangeStore` are sealed for.
pub const STORE_EXCHANGE_REQUESTS: &str = "exchange_requests";
/// The name the results of its invocations are sealed for.
pub const STORE_INVOCATION_RESULTS: &str = "invocation_results";

/// How many requests one page of a pass over the wrapped store lists.
const PAGE: usize = 256;

/// The payload of `request`, a request or a result, kept under `identity`.
fn payload(identity: &Identity<'_>, request: &[u8]) -> Zeroizing<Vec<u8>> {
    encoded(
        identity.session.len() + identity.invoke.len() + request.len() + 27,
        |w| {
            put(write_array_head(w, 3));
            put(write_text(w, identity.session));
            put(write_text(w, identity.invoke));
            put(write_bytes(w, request));
        },
    )
}

/// The session, the invoke and the request or the result a payload holds.
fn request_of(plaintext: &[u8]) -> Result<(String, String, Vec<u8>), SealError> {
    decoded(plaintext, |c| {
        expect_items(c, 3)?;
        let session = read_text(c, None)?.to_string();
        let invoke = read_text(c, None)?.to_string();
        let request = read_bytes(c, None)?.to_vec();
        Ok((session, invoke, request))
    })
}

/// The bytes a request is sealed for: the identity the wrapped store keeps it under, its session's
/// and its invoke's entries, its start and its incarnation, written so that no two identities
/// write the same bytes (an entry is lowercase hexadecimal, which holds no `:`).
fn entry_of(indexed: &Identity<'_>) -> Vec<u8> {
    let mut entry =
        format!("{}:{}:{}:", indexed.session, indexed.invoke, indexed.start).into_bytes();
    entry.extend_from_slice(indexed.kept_incarnation());
    entry
}

/// The bytes a request kept for the entry of a journal is sealed for: `entry:` and the
/// deterministic CBOR array of the identity's members, so that no two identities write the same
/// bytes, and none writes those of an invocation's ([`entry_of`]), whose text before the first
/// colon is hexadecimal digits.
fn fact_entry(fact: &FactIdentity<'_>) -> Vec<u8> {
    let mut entry = b"entry:".to_vec();
    entry.extend_from_slice(&encoded(
        fact.store.len() + fact.machine.len() + fact.seam.len() + fact.operation.len() + 5 * 9 + 1,
        |w| {
            put(write_array_head(w, 5));
            put(write_text(w, fact.store));
            put(write_uint(w, fact.position));
            put(write_text(w, fact.machine));
            put(write_text(w, fact.seam));
            put(write_text(w, fact.operation));
        },
    ));
    entry
}

/// The payload of the request `request` kept for the entry of a journal.
fn fact_payload(request: &[u8]) -> Zeroizing<Vec<u8>> {
    encoded(request.len() + 10, |w| {
        put(write_array_head(w, 1));
        put(write_bytes(w, request));
    })
}

/// The request the payload of one kept for the entry of a journal holds.
fn fact_request_of(plaintext: &[u8]) -> Result<Vec<u8>, SealError> {
    decoded(plaintext, |c| {
        expect_items(c, 1)?;
        Ok(read_bytes(c, None)?.to_vec())
    })
}

/// The bytes a record is sealed for, by the identity the wrapped store keeps it under.
fn sealed_for(indexed: &OperationIdentity<'_>) -> Vec<u8> {
    match indexed {
        OperationIdentity::Invocation(identity) => entry_of(identity),
        OperationIdentity::Fact(fact) => fact_entry(fact),
    }
}

impl<S> Sealed<S> {
    /// The result the record `record` kept under `identity` holds, whose identity the wrapped store
    /// keeps as `indexed`; refused when it was sealed for another identity.
    fn open_result(
        &self,
        identity: &Identity<'_>,
        indexed: &Identity<'_>,
        record: &[u8],
    ) -> Result<Vec<u8>, Failure> {
        let plaintext = self.open(STORE_INVOCATION_RESULTS, &entry_of(indexed), record)?;
        let (session, invoke, result) = request_of(&plaintext)?;
        if session != identity.session || invoke != identity.invoke {
            return Err(SealError::Refused.into());
        }
        Ok(result)
    }

    /// The record of `result` kept under `identity`, whose identity the wrapped store keeps as
    /// `indexed`.
    fn seal_result(
        &self,
        identity: &Identity<'_>,
        indexed: &Identity<'_>,
        result: &[u8],
    ) -> Result<Vec<u8>, Failure> {
        self.seal(
            STORE_INVOCATION_RESULTS,
            &entry_of(indexed),
            &payload(identity, result),
        )
    }

    /// The identity the wrapped store keeps `identity`'s request under.
    pub(super) fn indexed_operation(&self, identity: &OperationIdentity<'_>) -> KeptIdentity {
        match identity {
            OperationIdentity::Invocation(identity) => KeptIdentity::of(
                &OperationIdentity::Invocation(self.indexed_identity(identity).identity()),
            ),
            OperationIdentity::Fact(_) => KeptIdentity::of(identity),
        }
    }

    /// The request the record `record` kept under `identity` holds, whose identity the wrapped
    /// store keeps as `indexed`; refused when it was sealed for another identity.
    fn open_request(
        &self,
        identity: &OperationIdentity<'_>,
        indexed: &OperationIdentity<'_>,
        record: &[u8],
    ) -> Result<Vec<u8>, Failure> {
        let plaintext = self.open(STORE_EXCHANGE_REQUESTS, &sealed_for(indexed), record)?;
        match identity {
            OperationIdentity::Invocation(identity) => {
                let (session, invoke, request) = request_of(&plaintext)?;
                if session != identity.session || invoke != identity.invoke {
                    return Err(SealError::Refused.into());
                }
                Ok(request)
            }
            OperationIdentity::Fact(_) => Ok(fact_request_of(&plaintext)?),
        }
    }

    /// The record of `request` kept under `identity`, whose identity the wrapped store keeps as
    /// `indexed`.
    fn seal_request(
        &self,
        identity: &OperationIdentity<'_>,
        indexed: &OperationIdentity<'_>,
        request: &[u8],
    ) -> Result<Vec<u8>, Failure> {
        let payload = match identity {
            OperationIdentity::Invocation(identity) => payload(identity, request),
            OperationIdentity::Fact(_) => fact_payload(request),
        };
        self.seal(STORE_EXCHANGE_REQUESTS, &sealed_for(indexed), &payload)
    }
}

impl<S: ExchangeStore> Sealed<S> {
    /// Every result the wrapped store holds, opened, by its identity.
    fn opened_results(&self) -> Result<BTreeMap<KeptIdentity, Vec<u8>>, Failure> {
        let mut results = BTreeMap::new();
        self.each_result(|indexed, held| {
            let plaintext = self.open(STORE_INVOCATION_RESULTS, &entry_of(indexed), held)?;
            let (session, invoke, result) = request_of(&plaintext)?;
            let identity = Identity {
                session: &session,
                incarnation: indexed.incarnation,
                invoke: &invoke,
                start: indexed.start,
            };
            if self.indexed_identity(&identity).identity() != *indexed {
                return Err(SealError::Refused.into());
            }
            results.insert(
                KeptIdentity::of(&OperationIdentity::Invocation(identity)),
                result,
            );
            Ok(())
        })?;
        Ok(results)
    }

    /// Call `each` with every result the wrapped store holds and the identity it keeps it under.
    fn each_result(
        &self,
        mut each: impl FnMut(&Identity<'_>, &[u8]) -> Result<(), Failure>,
    ) -> Result<(), Failure> {
        let mut after: Option<KeptIdentity> = None;
        loop {
            let page = self.inner.results_after(after.as_ref(), PAGE)?;
            let Some((last, _)) = page.last() else {
                return Ok(());
            };
            after = Some(last.clone());
            for (indexed, held) in &page {
                if let OperationIdentity::Invocation(indexed) = indexed.identity() {
                    each(&indexed, held)?;
                }
            }
        }
    }

    /// Write every result sealed under a key other than the active one again under the active one,
    /// as [`Self::reseal_requests`] does the requests.
    pub fn reseal_results(&self) -> Result<Resealed, Failure> {
        let mut resealed = Resealed::default();
        self.each_result(|indexed, held| {
            match self.reseal_record(STORE_INVOCATION_RESULTS, &entry_of(indexed), held)? {
                Reseal::Current => {}
                Reseal::Refused => resealed.refused += 1,
                Reseal::Record(record) => {
                    resealed.count(self.inner.reseal_result(indexed, held, &record)?);
                }
            }
            Ok(())
        })?;
        Ok(resealed)
    }

    /// Every request the wrapped store holds, opened, by its identity.
    fn opened_requests(&self) -> Result<BTreeMap<KeptIdentity, KeptRequest>, Failure> {
        let mut requests = BTreeMap::new();
        let mut after: Option<KeptIdentity> = None;
        loop {
            let page = self.inner.requests_after(after.as_ref(), PAGE)?;
            let Some((last, _)) = page.last() else {
                break;
            };
            let last = last.clone();
            for (indexed, held) in page {
                let plaintext = self.open(
                    STORE_EXCHANGE_REQUESTS,
                    &sealed_for(&indexed.identity()),
                    &held.request,
                )?;
                let (identity, request) = match &indexed {
                    KeptIdentity::Invocation {
                        incarnation, start, ..
                    } => {
                        let (session, invoke, request) = request_of(&plaintext)?;
                        let identity = KeptIdentity::Invocation {
                            session,
                            incarnation: *incarnation,
                            invoke,
                            start: *start,
                        };
                        (identity, request)
                    }
                    KeptIdentity::Fact { .. } => (indexed.clone(), fact_request_of(&plaintext)?),
                };
                if self.indexed_operation(&identity.identity()) != indexed {
                    return Err(SealError::Refused.into());
                }
                requests.insert(
                    identity,
                    KeptRequest {
                        request,
                        kept_ms: held.kept_ms,
                    },
                );
            }
            after = Some(last);
        }
        Ok(requests)
    }

    /// Write every request sealed under a key other than the active one again under the active
    /// one, each by the wrapped store's replacement from the bytes the pass read, its time kept:
    /// one another process changed in between is left for a later pass. One that does not open is
    /// counted and left.
    pub fn reseal_requests(&self) -> Result<Resealed, Failure> {
        let mut resealed = Resealed::default();
        let mut after: Option<KeptIdentity> = None;
        loop {
            let page = self.inner.requests_after(after.as_ref(), PAGE)?;
            let Some((last, _)) = page.last() else {
                break;
            };
            let last = last.clone();
            for (indexed, held) in page {
                let identity = indexed.identity();
                match self.reseal_record(
                    STORE_EXCHANGE_REQUESTS,
                    &sealed_for(&identity),
                    &held.request,
                )? {
                    Reseal::Current => {}
                    Reseal::Refused => resealed.refused += 1,
                    Reseal::Record(record) => {
                        resealed.count(self.inner.reseal_request(
                            &identity,
                            &held.request,
                            &record,
                        )?);
                    }
                }
            }
            after = Some(last);
        }
        Ok(resealed)
    }
}

impl<S: ExchangeStore> ExchangeStore for Sealed<S> {
    fn keep_request(
        &self,
        identity: &OperationIdentity<'_>,
        under: Option<HeldLease<'_>>,
        request: &KeptRequest,
    ) -> Result<Keeping, Failure> {
        let indexed = self.indexed_operation(identity);
        let entry = under.map(|lease| (self.digest_of(lease.key), lease.fence));
        let under = entry
            .as_ref()
            .map(|(key, fence)| HeldLease { key, fence: *fence });
        let sealed = KeptRequest {
            request: self.seal_request(identity, &indexed.identity(), &request.request)?,
            kept_ms: request.kept_ms,
        };
        match self
            .inner
            .keep_request(&indexed.identity(), under, &sealed)?
        {
            Keeping::Kept => Ok(Keeping::Kept),
            Keeping::Superseded => Ok(Keeping::Superseded),
            Keeping::Held(held) => Ok(Keeping::Held(KeptRequest {
                request: self.open_request(identity, &indexed.identity(), &held.request)?,
                kept_ms: held.kept_ms,
            })),
        }
    }

    fn keep_request_holding(
        &self,
        identity: &Identity<'_>,
        under: Option<HeldLease<'_>>,
        request: &KeptRequest,
        blobs: &[Address],
    ) -> Result<Keeping, Failure> {
        let operation = OperationIdentity::Invocation(*identity);
        let indexed = self.indexed_identity(identity);
        let indexed = indexed.identity();
        let entry = under.map(|lease| (self.digest_of(lease.key), lease.fence));
        let under = entry
            .as_ref()
            .map(|(key, fence)| HeldLease { key, fence: *fence });
        let of = OperationIdentity::Invocation(indexed);
        let sealed = KeptRequest {
            request: self.seal_request(&operation, &of, &request.request)?,
            kept_ms: request.kept_ms,
        };
        let blobs = self.blob_entries(blobs);
        match self
            .inner
            .keep_request_holding(&indexed, under, &sealed, &blobs)?
        {
            Keeping::Kept => Ok(Keeping::Kept),
            Keeping::Superseded => Ok(Keeping::Superseded),
            Keeping::Held(held) => Ok(Keeping::Held(KeptRequest {
                request: self.open_request(&operation, &of, &held.request)?,
                kept_ms: held.kept_ms,
            })),
        }
    }

    fn keep_result(
        &self,
        identity: &Identity<'_>,
        under: Option<HeldLease<'_>>,
        result: &[u8],
        blobs: &[Address],
    ) -> Result<KeepingResult, Failure> {
        let indexed = self.indexed_identity(identity);
        let indexed = indexed.identity();
        let entry = under.map(|lease| (self.digest_of(lease.key), lease.fence));
        let under = entry
            .as_ref()
            .map(|(key, fence)| HeldLease { key, fence: *fence });
        let sealed = self.seal_result(identity, &indexed, result)?;
        let blobs = self.blob_entries(blobs);
        match self.inner.keep_result(&indexed, under, &sealed, &blobs)? {
            KeepingResult::Kept => Ok(KeepingResult::Kept),
            KeepingResult::Superseded => Ok(KeepingResult::Superseded),
            KeepingResult::Held(held) => Ok(KeepingResult::Held(
                self.open_result(identity, &indexed, &held)?,
            )),
        }
    }

    fn kept_result(&self, identity: &Identity<'_>) -> Result<Option<Vec<u8>>, Failure> {
        let indexed = self.indexed_identity(identity);
        let indexed = indexed.identity();
        self.inner
            .kept_result(&indexed)?
            .map(|held| self.open_result(identity, &indexed, &held))
            .transpose()
    }

    fn results_after(
        &self,
        after: Option<&KeptIdentity>,
        limit: usize,
    ) -> Result<Vec<(KeptIdentity, Vec<u8>)>, Failure> {
        Ok(self
            .opened_results()?
            .into_iter()
            .filter(|(identity, _)| after.is_none_or(|after| identity > after))
            .take(limit)
            .collect())
    }

    fn reseal_result(
        &self,
        identity: &Identity<'_>,
        held: &[u8],
        result: &[u8],
    ) -> Result<bool, Failure> {
        let indexed = self.indexed_identity(identity);
        let indexed = indexed.identity();
        let Some(record) = self.inner.kept_result(&indexed)? else {
            return Ok(false);
        };
        if self.open_result(identity, &indexed, &record)? != held {
            return Ok(false);
        }
        let replacement = self.seal_result(identity, &indexed, result)?;
        self.inner.reseal_result(&indexed, &record, &replacement)
    }

    fn kept_request(
        &self,
        identity: &OperationIdentity<'_>,
    ) -> Result<Option<KeptRequest>, Failure> {
        let indexed = self.indexed_operation(identity);
        let Some(held) = self.inner.kept_request(&indexed.identity())? else {
            return Ok(None);
        };
        Ok(Some(KeptRequest {
            request: self.open_request(identity, &indexed.identity(), &held.request)?,
            kept_ms: held.kept_ms,
        }))
    }

    fn requests_after(
        &self,
        after: Option<&KeptIdentity>,
        limit: usize,
    ) -> Result<Vec<(KeptIdentity, KeptRequest)>, Failure> {
        Ok(self
            .opened_requests()?
            .into_iter()
            .filter(|(identity, _)| after.is_none_or(|after| identity > after))
            .take(limit)
            .collect())
    }

    fn reseal_request(
        &self,
        identity: &OperationIdentity<'_>,
        held: &[u8],
        request: &[u8],
    ) -> Result<bool, Failure> {
        let indexed = self.indexed_operation(identity);
        let Some(row) = self.inner.kept_request(&indexed.identity())? else {
            return Ok(false);
        };
        if self.open_request(identity, &indexed.identity(), &row.request)? != held {
            return Ok(false);
        }
        let replacement = self.seal_request(identity, &indexed.identity(), request)?;
        self.inner
            .reseal_request(&indexed.identity(), &row.request, &replacement)
    }
}
