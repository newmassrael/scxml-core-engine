// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! Blobs (docs/SCE_HOST_FEATURES.md, section 18; docs/adr/0150, D2;
//! docs/adr/0153): three operations over the store the sessions are kept in,
//! and what an exchange streams from one and into one.
//!
//! - **A host is asked in transit.** The engine has held the reference a
//!   document names to the session that holds it, and hands the host the digest
//!   in place of the handle. A reference that still names a handle, or no
//!   digest, names nothing here: `unknown_blob`.
//! - **What an invocation made is kept with its result.** The result record and
//!   the grant of the blob it names are one write under the invocation's
//!   identity (`sce_rust_session_store::ExchangeStore::keep_result`), so a start
//!   a restore makes again is answered as the first was, with nothing sent and
//!   nothing written, until the write that keeps the session past it.
//! - **What a session may have** is its deployment's number. A blob past it is
//!   `quota_exceeded`, and nothing of it is kept.

use std::sync::Arc;

use sce_rust_crypto::blobs::{BlobError, BlobReader, Blobs, Declared, Reference, Upload};
use sce_rust_runtime::{BlobInTransit, BlobRef, SessionBlobs};
use sce_rust_session_store::blob::{self, Holder, HolderKind};
use sce_rust_session_store::values::Address;
use sce_rust_session_store::{BlobStore, ExchangeStore, Identity, KeepingResult, Tenure};
use serde_json::json;

use crate::cose::{bytes_of, text_of};
use crate::http::{BodyEnded, RequestBody, ResponseBody};
use crate::{
    failure, record, Ask, ClockSource, Invocation, NamedBounds, Outcome, Params, ReferenceHost,
    Transport,
};

/// Keep bytes a machine made as a blob.
pub const BLOB_PUT: &str = "sce-host-blob-put";
/// Read a range of a blob the session holds.
pub const BLOB_READ: &str = "sce-host-blob-read";
/// End the session's grant of a blob.
pub const BLOB_RELEASE: &str = "sce-host-blob-release";

/// The operations of this section.
pub(crate) const OPERATIONS: [&str; 3] = [BLOB_PUT, BLOB_READ, BLOB_RELEASE];

/// The store could not be asked, or the session is another process's by now.
pub(crate) const UNAVAILABLE: &str = "unavailable";
/// The reference names no blob its session holds.
pub(crate) const UNKNOWN_BLOB: &str = "unknown_blob";
/// The session would have more bytes than its deployment lets one have.
pub(crate) const QUOTA_EXCEEDED: &str = "quota_exceeded";

/// The most bytes of a media type and of a file name, the bound of both fields
/// of `sce:std/host/blob_ref.scxml`.
const LABEL_MAX: usize = 255;

/// The blobs of the store a host's sessions are kept in.
pub type HostBlobs = Blobs<Arc<dyn BlobStore>>;

/// What a host given its blobs serves them by ([`ReferenceHost::set_blobs`]).
pub(crate) struct Served {
    blobs: Arc<HostBlobs>,
    /// The most bytes the blobs of one session may have together.
    most: u64,
}

impl Served {
    pub(crate) fn new(blobs: Arc<HostBlobs>, most: u64) -> Self {
        Self { blobs, most }
    }
}

/// The failure an operation reports `why` as.
fn code_of(why: &BlobError) -> &'static str {
    match why {
        BlobError::Unknown => UNKNOWN_BLOB,
        BlobError::Corrupt => "corrupt",
        // The bound of every upload here is what the session may have; the one
        // of a streamed body, where it is the lower, is told apart in
        // [`Sink::ended`].
        BlobError::PastBound { .. } => QUOTA_EXCEEDED,
        BlobError::NotDeclared | BlobError::Ended | BlobError::Store(_) => UNAVAILABLE,
    }
}

/// [`code_of`] `why`, said in the log first.
fn told(id: &str, why: &BlobError) -> &'static str {
    sce_rust_runtime::sce_log_info!("blobs of {id}: {why}");
    code_of(why)
}

/// The address of the blob `reference` names in transit, and `None` for one that
/// names nothing a host may ask for.
pub(crate) fn address_of(reference: &BlobRef) -> Option<Address> {
    blob::address_named(&reference.blob()?.sha256)
}

/// The reference the `<param>` `name` holds: the one that names nothing where the
/// document gave none, and `None` for a text that writes no reference.
pub(crate) fn reference_in(params: &Params, name: &str) -> Option<BlobRef> {
    match params.get(name).map(String::as_str) {
        None | Some("") => Some(BlobRef::default()),
        Some(text) => BlobRef::read(text),
    }
}

/// `reference` as a field of a result record.
pub(crate) fn field(reference: &BlobRef) -> serde_json::Value {
    json!({
        "handle": reference.handle,
        "size": reference.size.to_string(),
        "sha256": reference.sha256,
        "media_type": reference.media_type,
        "name": reference.name,
    })
}

/// The reference in transit to what an upload made.
pub(crate) fn in_transit(made: &Reference) -> BlobInTransit {
    BlobInTransit {
        size: made.size,
        sha256: blob::named_by(&made.sha256),
    }
}

/// The result record of `fields`, its `error` empty, as its JSON.
pub(crate) fn result(fields: serde_json::Value) -> String {
    match record(fields) {
        Outcome::Done(text) => text,
        Outcome::Refuse(_) | Outcome::Hold => unreachable!("a record is a completion"),
    }
}

/// The host clock's time, as a store is told it.
pub(crate) fn now_ms(clock: &mut dyn ClockSource) -> Option<u64> {
    u64::try_from(clock.read()?.utc_ms).ok()
}

/// The blobs an operation of one invocation works with.
pub(crate) struct InHand<'a> {
    blobs: Arc<HostBlobs>,
    most: u64,
    session: &'a SessionBlobs,
    /// Where what the invocation made is kept, and under which lease.
    exchanges: Arc<dyn ExchangeStore>,
    tenure: Option<&'a Tenure>,
    invocation: Identity<'a>,
    /// The id the invocation holds its grants under.
    id: String,
}

impl<'a> InHand<'a> {
    /// Those of `invocation`, asked as `ask` says; `None` where the host has no
    /// blobs or the session no references to any, which is one that passes them
    /// through no door (`sce_rust_runtime::BlobDoor`).
    pub(crate) fn of<T: Transport>(
        host: &ReferenceHost<T>,
        invocation: Identity<'a>,
        ask: Ask<'a>,
    ) -> Option<Self> {
        let served = host.blobs.as_ref()?;
        Some(Self {
            blobs: Arc::clone(&served.blobs),
            most: served.most,
            session: ask.blobs?,
            exchanges: Arc::clone(&host.exchanges),
            tenure: ask.tenure,
            invocation,
            id: blob::invocation(&invocation),
        })
    }

    /// Who holds what the operation uploads, or reads before its session's grant
    /// is written: a grant that ends by itself if nobody ends it.
    fn uploader(&self) -> Holder<'_> {
        Holder {
            kind: HolderKind::Upload,
            id: &self.id,
        }
    }

    /// The result the first start of the invocation that made a blob kept.
    pub(crate) fn kept(&self) -> Result<Option<String>, &'static str> {
        let kept = match self.tenure {
            Some(tenure) => tenure.kept_result(&*self.exchanges, &self.invocation),
            None => self.exchanges.kept_result(&self.invocation),
        }
        .map_err(|why| told(&self.id, &why.into()))?;
        kept.map(|bytes| String::from_utf8(bytes).map_err(|_| UNAVAILABLE))
            .transpose()
    }

    /// Begin an upload of at most `bound` bytes, and never more than the session
    /// may have.
    pub(crate) fn sink(&self, bound: u64, now_ms: u64) -> Result<Sink<'_>, &'static str> {
        let upload = self
            .blobs
            .upload(self.uploader(), bound.min(self.most), now_ms)
            .map_err(|why| told(&self.id, &why))?;
        Ok(Sink {
            id: &self.id,
            upload,
            bound,
            failed: None,
        })
    }

    /// The blob at `address`, held by the request the invocation kept, from its
    /// first byte to its last.
    pub(crate) fn source(
        &self,
        address: &Address,
        now_ms: u64,
    ) -> Result<Source<'_>, &'static str> {
        let holder = Holder {
            kind: HolderKind::Invocation,
            id: &self.id,
        };
        let reader = self
            .blobs
            .open(holder, &self.blobs.handle(holder, address), now_ms)
            .map_err(|why| told(&self.id, &why))?;
        Ok(Source {
            id: &self.id,
            reader,
            failed: None,
        })
    }

    /// Keep `result`, the record the invocation completes with, which names what
    /// its upload `made`, and answer the one it completes with: `result`, or the
    /// one another start of it kept first. Nothing is kept of a blob the session
    /// has no room for.
    pub(crate) fn keep(&self, made: &Reference, result: String) -> Result<String, &'static str> {
        let kept = if self.session.usage_with(&in_transit(made)) > self.most {
            sce_rust_runtime::sce_log_info!(
                "blobs of {}: one of {} bytes takes the session past the {} it may have",
                self.id,
                made.size,
                self.most
            );
            Err(QUOTA_EXCEEDED)
        } else {
            self.keep_result(&made.sha256, result)
        };
        // The invocation's own grant holds the blob from here on, if anything
        // does. One that is not ended now ends with its lease.
        if let Err(why) = self.blobs.release(self.uploader(), &made.handle) {
            told(&self.id, &why);
        }
        kept
    }

    fn keep_result(&self, address: &Address, result: String) -> Result<String, &'static str> {
        let (store, blobs) = (&*self.exchanges, std::slice::from_ref(address));
        let kept = match self.tenure {
            Some(tenure) => tenure.keep_result(store, &self.invocation, result.as_bytes(), blobs),
            None => store.keep_result(&self.invocation, None, result.as_bytes(), blobs),
        };
        match kept {
            Ok(KeepingResult::Kept) => Ok(result),
            Ok(KeepingResult::Held(first)) => String::from_utf8(first).map_err(|_| UNAVAILABLE),
            Ok(KeepingResult::Superseded) => {
                sce_rust_runtime::sce_log_info!(
                    "blobs of {}: the session is held by this process no more",
                    self.id
                );
                Err(UNAVAILABLE)
            }
            Err(why) => Err(told(&self.id, &why.into())),
        }
    }
}

/// A blob sent as the body of a request, a chunk at a time, each checked before
/// it is handed on.
pub(crate) struct Source<'a> {
    id: &'a str,
    reader: BlobReader<'a, Arc<dyn BlobStore>>,
    failed: Option<&'static str>,
}

impl Source<'_> {
    /// Why it gave less than the whole, if it did.
    pub(crate) fn failed(&self) -> Option<&'static str> {
        self.failed
    }
}

impl RequestBody for Source<'_> {
    fn length(&self) -> u64 {
        self.reader.reference().size
    }

    fn next_piece(&mut self) -> Result<Option<Vec<u8>>, BodyEnded> {
        self.reader.next_chunk().map_err(|why| {
            self.failed = Some(told(self.id, &why));
            BodyEnded
        })
    }
}

/// An upload the body of a response is streamed into.
pub(crate) struct Sink<'a> {
    id: &'a str,
    upload: Upload<'a, Arc<dyn BlobStore>>,
    /// The most bytes the host reads of the body, whatever the session may have.
    bound: u64,
    failed: Option<&'static str>,
}

impl Sink<'_> {
    /// Why it took no more, if it did not take all it was given.
    pub(crate) fn failed(&self) -> Option<&'static str> {
        self.failed
    }

    fn ended(&mut self, why: &BlobError) -> &'static str {
        let code = match why {
            BlobError::PastBound { bound } if *bound == self.bound => {
                sce_rust_runtime::sce_log_info!("blobs of {}: {why}", self.id);
                "response_too_large"
            }
            _ => told(self.id, why),
        };
        self.failed = Some(code);
        code
    }

    /// Take `bytes`, which came at `now_ms`.
    fn write(&mut self, bytes: &[u8], now_ms: u64) -> Result<(), &'static str> {
        match self.upload.write(bytes, now_ms) {
            Ok(()) => Ok(()),
            Err(why) => Err(self.ended(&why)),
        }
    }

    /// Make what was taken a blob.
    pub(crate) fn finish(self, now_ms: u64) -> Result<Reference, &'static str> {
        let id = self.id;
        self.upload
            .finish(Declared::default(), None, now_ms)
            .map_err(|why| told(id, &why))
    }
}

/// A [`Sink`] with the clock each piece is timed by: an upload's lease is moved
/// by every chunk of it that is kept.
pub(crate) struct TimedSink<'s, 'a> {
    pub(crate) sink: &'s mut Sink<'a>,
    pub(crate) clock: &'s mut dyn ClockSource,
}

impl ResponseBody for TimedSink<'_, '_> {
    fn take(&mut self, piece: &[u8]) -> Result<(), BodyEnded> {
        let Some(now_ms) = now_ms(self.clock) else {
            self.sink.failed = Some(UNAVAILABLE);
            return Err(BodyEnded);
        };
        self.sink.write(piece, now_ms).map_err(|_| BodyEnded)
    }
}

/// Whether the host refuses `operation` with `params` before it starts it: a put
/// of a byte string or of a label past its field's bound, a read whose offset or
/// length is no number or whose length is past the bound of the answer's
/// `bytes`, and a reference that is none.
pub(crate) fn refuses(operation: &str, params: &Params, bounds: &NamedBounds) -> bool {
    let text = |name: &str| params.get(name).map(String::as_str).unwrap_or("");
    let names_one = || reference_in(params, "blob").is_some();
    match operation {
        BLOB_PUT => {
            !bytes_of(text("bytes")).is_some_and(|bytes| bytes.len() <= bounds.blob_put)
                || [text("media_type"), text("name")]
                    .iter()
                    .any(|label| label.len() > LABEL_MAX)
        }
        BLOB_READ => range(params, bounds).is_none() || !names_one(),
        BLOB_RELEASE => !names_one(),
        other => unreachable!("`{other}` is no operation of blobs"),
    }
}

/// The offset and the length a read asks for.
fn range(params: &Params, bounds: &NamedBounds) -> Option<(u64, u64)> {
    let offset = params.get("offset")?.parse().ok()?;
    let length: u32 = params.get("length")?.parse().ok()?;
    (usize::try_from(length).ok()? <= bounds.blob_read).then_some((offset, u64::from(length)))
}

/// Perform `operation` of `invocation`, its arguments accepted.
pub(crate) fn perform<T: Transport>(
    host: &mut ReferenceHost<T>,
    operation: &str,
    invocation: &Invocation,
    params: &Params,
    ask: Ask<'_>,
) -> Outcome {
    let Some(in_hand) = InHand::of(host, invocation.identity(), ask) else {
        return failure(operation, UNAVAILABLE);
    };
    let answer = match operation {
        BLOB_PUT => put(host, &in_hand, params),
        BLOB_READ => read(host, &in_hand, params),
        BLOB_RELEASE => release(&in_hand, params),
        other => unreachable!("`{other}` is no operation of blobs"),
    };
    answer.map_or_else(|code| failure(operation, code), Outcome::Done)
}

fn put<T: Transport>(
    host: &mut ReferenceHost<T>,
    in_hand: &InHand<'_>,
    params: &Params,
) -> Result<String, &'static str> {
    if let Some(first) = in_hand.kept()? {
        return Ok(first);
    }
    let text = |name: &str| params.get(name).map(String::as_str).unwrap_or("");
    let bytes = bytes_of(text("bytes")).expect("the arguments were accepted");
    let now_ms = now_ms(&mut *host.clock).ok_or(UNAVAILABLE)?;
    let mut sink = in_hand.sink(u64::MAX, now_ms)?;
    sink.write(&bytes, now_ms)?;
    let made = sink.finish(now_ms)?;
    let reference = BlobRef::in_transit(in_transit(&made), text("media_type"), text("name"));
    in_hand.keep(&made, result(json!({ "blob": field(&reference) })))
}

fn read<T: Transport>(
    host: &mut ReferenceHost<T>,
    in_hand: &InHand<'_>,
    params: &Params,
) -> Result<String, &'static str> {
    let (offset, length) = range(params, &host.bounds).expect("the arguments were accepted");
    let reference = reference_in(params, "blob").expect("the arguments were accepted");
    let address = address_of(&reference).ok_or(UNKNOWN_BLOB)?;
    let now_ms = now_ms(&mut *host.clock).ok_or(UNAVAILABLE)?;
    let blobs = &in_hand.blobs;
    let session = Holder {
        kind: HolderKind::Session,
        id: in_hand.invocation.session,
    };
    let bytes = match bytes_in(blobs, session, &address, (offset, length), now_ms) {
        // The session has the blob, as the engine held the reference to, and what
        // gives it its grant is the write that keeps its next state: the read takes
        // one of its own for as long as it lasts.
        Err(BlobError::Unknown) => {
            let uploader = in_hand.uploader();
            blobs
                .give(&address, uploader, None, now_ms)
                .and_then(|handle| {
                    let bytes = bytes_in(blobs, uploader, &address, (offset, length), now_ms);
                    if let Err(why) = blobs.release(uploader, &handle) {
                        told(&in_hand.id, &why);
                    }
                    bytes
                })
        }
        read => read,
    }
    .map_err(|why| told(&in_hand.id, &why))?;
    Ok(result(json!({ "bytes": text_of(&bytes) })))
}

/// The bytes of `range`, an offset and a length, that the blob at `address` has,
/// asked for as `holder`.
fn bytes_in(
    blobs: &HostBlobs,
    holder: Holder<'_>,
    address: &Address,
    range: (u64, u64),
    now_ms: u64,
) -> Result<Vec<u8>, BlobError> {
    let reader = blobs.open(holder, &blobs.handle(holder, address), now_ms)?;
    let mut bytes = Vec::new();
    if let Some(mut reader) = reader.range(range.0, range.1) {
        while let Some(chunk) = reader.next_chunk()? {
            bytes.extend_from_slice(&chunk);
        }
    }
    Ok(bytes)
}

fn release(in_hand: &InHand<'_>, params: &Params) -> Result<String, &'static str> {
    let reference = reference_in(params, "blob").expect("the arguments were accepted");
    let blob = reference.blob().ok_or(UNKNOWN_BLOB)?;
    Ok(result(
        json!({ "released": in_hand.session.release(&blob) }),
    ))
}
