// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The requests outbound exchanges keep (ADR 0150, D6) sealed (ADR 0109, D8).
//!
//! - A request is kept under the identity whose session and invoke are each the entry of their
//!   text, as a put-if's first result is (module `kv`), so neither is in the clear on the medium;
//!   its incarnation and its start are kept as they are, random bytes and a count that name no one.
//! - Its value is the record of the payload `[session, invoke, request]`, a CBOR array of the
//!   session's and the invoke's text and the request's bytes, sealed for the store
//!   [`STORE_EXCHANGE_REQUESTS`] and the identity's entry, so a request moved to another identity
//!   does not open, nor one changed by a byte; the time it was kept at is the wrapped store's.
//! - The wrapped store orders its requests by their entries, which say nothing of the identities'
//!   order, so a listing (`requests_after`) opens every request the store holds and orders the
//!   identities they hold: its cost grows with the store. A host lists them only for a re-seal
//!   pass, which reads the wrapped store's own listing.

use std::collections::BTreeMap;

use sce_forge_runtime::cbor::{read_bytes, read_text, write_array_head, write_bytes, write_text};
use sce_rust_session_store::{
    ExchangeStore, Failure, Identity, Keeping, KeptIdentity, KeptRequest,
};
use zeroize::Zeroizing;

use super::{decoded, encoded, expect_items, Reseal, Resealed, SealError, Sealed};
use crate::cose::put;

/// The name the requests of an `ExchangeStore` are sealed for.
pub const STORE_EXCHANGE_REQUESTS: &str = "exchange_requests";

/// How many requests one page of a pass over the wrapped store lists.
const PAGE: usize = 256;

/// The payload of the request `request` kept under `identity`.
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

/// The session, the invoke and the request a request's payload holds.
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

impl<S> Sealed<S> {
    /// The request the record `record` kept under `identity` holds, whose identity the wrapped
    /// store keeps as `indexed`; refused when it was sealed for another identity.
    fn open_request(
        &self,
        identity: &Identity<'_>,
        indexed: &Identity<'_>,
        record: &[u8],
    ) -> Result<Vec<u8>, Failure> {
        let plaintext = self.open(STORE_EXCHANGE_REQUESTS, &entry_of(indexed), record)?;
        let (session, invoke, request) = request_of(&plaintext)?;
        if session != identity.session || invoke != identity.invoke {
            return Err(SealError::Refused.into());
        }
        Ok(request)
    }

    /// The record of `request` kept under `identity`, whose identity the wrapped store keeps as
    /// `indexed`.
    fn seal_request(
        &self,
        identity: &Identity<'_>,
        indexed: &Identity<'_>,
        request: &[u8],
    ) -> Result<Vec<u8>, Failure> {
        self.seal(
            STORE_EXCHANGE_REQUESTS,
            &entry_of(indexed),
            &payload(identity, request),
        )
    }
}

impl<S: ExchangeStore> Sealed<S> {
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
                    &entry_of(&indexed.identity()),
                    &held.request,
                )?;
                let (session, invoke, request) = request_of(&plaintext)?;
                let identity = KeptIdentity {
                    session,
                    incarnation: indexed.incarnation,
                    invoke,
                    start: indexed.start,
                };
                if self.indexed_identity(&identity.identity()).identity() != indexed.identity() {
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
                    &entry_of(&identity),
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
        identity: &Identity<'_>,
        request: &KeptRequest,
    ) -> Result<Keeping, Failure> {
        let indexed = self.indexed_identity(identity);
        let sealed = KeptRequest {
            request: self.seal_request(identity, &indexed.identity(), &request.request)?,
            kept_ms: request.kept_ms,
        };
        match self.inner.keep_request(&indexed.identity(), &sealed)? {
            Keeping::Kept => Ok(Keeping::Kept),
            Keeping::Held(held) => Ok(Keeping::Held(KeptRequest {
                request: self.open_request(identity, &indexed.identity(), &held.request)?,
                kept_ms: held.kept_ms,
            })),
        }
    }

    fn kept_request(&self, identity: &Identity<'_>) -> Result<Option<KeptRequest>, Failure> {
        let indexed = self.indexed_identity(identity);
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
        identity: &Identity<'_>,
        held: &[u8],
        request: &[u8],
    ) -> Result<bool, Failure> {
        let indexed = self.indexed_identity(identity);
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
