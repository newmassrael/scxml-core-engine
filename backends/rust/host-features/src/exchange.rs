// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! An outbound HTTP exchange the document states the retry of
//! (`sce-host-http-exchange`, docs/SCE_HOST_FEATURES.md section 5;
//! docs/adr/0150, D3 and D6).
//!
//! - **The request is kept before it is sent.** Under the invocation's
//!   identity, in the store that keeps the session's checkpoints
//!   ([`sce_rust_session_store::ExchangeStore`]), with the host clock's time.
//!   A start under an identity that has a kept request is a repeat, with
//!   `restarted` set or not, and sends the kept request, not the one the start
//!   hands the host; a start under one with none was never sent.
//! - **It is kept only for the process that holds the session** (the amendment
//!   of 2026-12-27 to docs/adr/0150): a start made in a [`Tenure`] keeps its
//!   request under the lease of the session, so one whose session another
//!   process took over meanwhile keeps none and sends nothing, whatever the
//!   session's new holder deleted.
//! - **A call of a seam makes the same exchange under its own identity**
//!   (docs/adr/0243, D1 and D6; [`ReferenceHost::exchange_for`]): the engine
//!   hands the seam's world the identity of the call, and the world hands it
//!   here with the request. A call made for no entry of a journal is named by
//!   its invocation, as an exchange a document starts is; one a follower makes
//!   for the entry it took last is named by the entry, so the document's next
//!   start after a transient outcome, a restore's and a session made again's
//!   each send the request the first kept, under the key the first carried,
//!   until the session leaves the entry.
//! - **A request with `idempotent` true carries the invocation's key** in
//!   every attempt (`sce_rust_crypto::idempotency`), and no attempt of it
//!   starts later than the deployment's `idempotency_window_ms` after its
//!   kept time: past it the exchange completes `outcome_unknown`.
//! - **A repeat of a `POST` or a `PATCH` without a key is not sent**: it
//!   completes `outcome_unknown` (Birrell and Nelson, 1984).
//! - **A transient outcome is sent again**, up to `retry_max` times: no
//!   response, `408`, `429`, `502`, `503`, `504`, and `409` for a keyed
//!   request. Each wait is the standard library's `retry_next_backoff` and
//!   `retry_jittered` (`sce:std/mesh`), the functions the Mesh's sends wait
//!   by, a `Retry-After` longer than it and at most `retry_max_ms` honoured. A
//!   `Retry-After` past `retry_max_ms`, or a wait that would end past the
//!   invocation's deadline, is not waited: the exchange completes with the
//!   attempt's outcome.
//! - **A request names its credential** (docs/adr/0150, D5; module
//!   `outbound`): the host refuses one whose URL's origin the credential does
//!   not name (`credential_refused`) before anything is sent, writes its
//!   header at each attempt, and sends a request a server answered `401` with
//!   `error="invalid_token"` once more under a refreshed token, which
//!   `attempts` counts and `retry_max` does not. A document writes no
//!   `Authorization`, `Proxy-Authorization` or `Cookie` itself, nor the field
//!   of the `header` credential it names, and the result leaves out
//!   `Set-Cookie`, `Authentication-Info` and `Proxy-Authentication-Info`.
//! - **A body past a record is a blob** (docs/adr/0150, D3; docs/adr/0153): a
//!   request's is streamed from the store, and a response's into it, at most one
//!   chunk of either held at a time. The kept request holds the blob it names
//!   and the kept result the one it made, so a start under an identity that has
//!   a kept result is answered with it, whatever a server would say now. Each
//!   attempt streams anew: what an attempt made that is sent again is no blob.
//! - **A form is a record whose fields are its parts** (docs/adr/0150, D4; module
//!   `form`): its texts and its boundary are kept with the request, and its files
//!   are streamed as a body is.

use std::collections::{BTreeMap, VecDeque};

use sce_rust_crypto::idempotency::{idempotency_key, operation_of, IDEMPOTENCY_KEY_FIELD};
use sce_rust_mesh::generated::retry_jittered::retry_jittered;
use sce_rust_mesh::generated::retry_next_backoff::retry_next_backoff;
use sce_rust_runtime::BlobRef;
use sce_rust_session_store::blob::{address_named, CollectedBlob};
use sce_rust_session_store::values::Address;
use sce_rust_session_store::{Failure, Keeping, KeptIdentity, KeptRequest, OperationIdentity};
use serde_json::{json, Value};
use zeroize::Zeroize;

use crate::blobs::{self, InHand, Sink, Source, TimedSink, UNAVAILABLE, UNKNOWN_BLOB};
use crate::form::{Form, Stretch};
use crate::http::{
    acceptable, answered, header_lines, Answer, BodyEnded, HttpRequest, HttpResponse, RequestBody,
    ResponseBody, TransportFailure, NOT_IDEMPOTENT,
};
use crate::outbound::{
    self, OutboundCredential, Secret, CREDENTIAL_NAME_MAX, FIELDS_LEFT_OUT, FIELDS_THE_HOST_WRITES,
};
use crate::{record, Ask, NamedBounds, Outcome, Params, ReferenceHost, Transport};

/// The type of an exchange retried under its invocation's key.
pub const HTTP_EXCHANGE: &str = "sce-host-http-exchange";

/// The field the host writes for a form, whose boundary it draws.
const CONTENT_TYPE: &str = "Content-Type";

/// The most times a request states it is sent again.
pub const RETRY_MAX: u8 = 10;

/// The least `retry_multiplier_milli`: a wait does not shrink.
const MULTIPLIER_MIN_MILLI: u16 = 1000;

/// The failure that does not say nothing changed (docs/SCE_HOST_FEATURES.md,
/// section 1).
const OUTCOME_UNKNOWN: &str = "outcome_unknown";

/// What the deployment states of the servers its exchanges reach, which a host
/// that serves [`HTTP_EXCHANGE`] is not made without
/// (`crate::ReferenceHost::set_exchange_policy`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ExchangePolicy {
    idempotency_window_ms: u64,
    jitter_pct: u8,
}

impl ExchangePolicy {
    /// Servers that keep an idempotency key for `idempotency_window_ms`, and
    /// waits spread by up to `jitter_pct` percent either way; `None` for a
    /// window of 0 or a spread past 100.
    pub fn new(idempotency_window_ms: u64, jitter_pct: u8) -> Option<Self> {
        (idempotency_window_ms > 0 && jitter_pct <= 100).then_some(Self {
            idempotency_window_ms,
            jitter_pct,
        })
    }

    /// How long the servers keep a key: no attempt of a keyed request starts
    /// later than this after its request was kept.
    pub fn idempotency_window_ms(&self) -> u64 {
        self.idempotency_window_ms
    }

    /// How far each wait is spread either way, in percent of itself.
    pub fn jitter_pct(&self) -> u8 {
        self.jitter_pct
    }
}

/// The body of a request, as it is kept.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Body {
    /// The record's own text.
    Text(String),
    /// The blob whose bytes have this digest, in lowercase hexadecimal; the empty
    /// text for a reference that names a handle, which no host may ask by.
    Blob(String),
    /// The parts of a form (docs/adr/0150, D4).
    Form(Form),
}

impl Body {
    /// The body as the kept request holds it: a text, or an object that says
    /// which other it is.
    fn kept(&self) -> Value {
        match self {
            Body::Text(text) => json!(text),
            Body::Blob(sha256) => json!({ "blob": sha256 }),
            Body::Form(form) => json!({ "form": form.kept() }),
        }
    }

    /// The body `kept` is, `None` for a value that is none.
    fn of_kept(kept: &Value) -> Option<Self> {
        match kept {
            Value::String(text) => Some(Body::Text(text.clone())),
            other => match other.get("form") {
                Some(form) => Form::of_kept(form).map(Body::Form),
                None => Some(Body::Blob(other.get("blob")?.as_str()?.to_string())),
            },
        }
    }

    /// It as it is sent, in its order.
    fn stretches(&self) -> Vec<Stretch<'_>> {
        match self {
            Body::Text(text) => vec![Stretch::Text(text.clone())],
            Body::Blob(sha256) => vec![Stretch::File(sha256)],
            Body::Form(form) => form.stretches(),
        }
    }

    /// Whether any of it is streamed from the store.
    fn is_streamed(&self) -> bool {
        match self {
            Body::Text(_) => false,
            Body::Blob(_) => true,
            Body::Form(form) => form.files().next().is_some(),
        }
    }

    /// The address of each blob it is streamed from, once each; `unknown_blob` for
    /// a reference that names none.
    fn blobs(&self) -> Result<Vec<Address>, &'static str> {
        let mut blobs = Vec::new();
        let mut name = |sha256: &str| -> Result<(), &'static str> {
            let address = address_named(sha256).ok_or(UNKNOWN_BLOB)?;
            if !blobs.contains(&address) {
                blobs.push(address);
            }
            Ok(())
        };
        match self {
            Body::Text(_) => {}
            Body::Blob(sha256) => name(sha256)?,
            Body::Form(form) => form.files().try_for_each(name)?,
        }
        Ok(blobs)
    }
}

/// The request an exchange sends, as it is kept.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Request {
    method: String,
    url: String,
    /// The document's header lines, as it wrote them.
    headers: String,
    body: Body,
    /// Whether every attempt carries the invocation's key.
    keyed: bool,
    /// The name of the credential each attempt presents, empty for none: a
    /// name, never a secret.
    credential: String,
    /// Whether the body of its response is streamed into a blob.
    response_to_blob: bool,
}

impl Request {
    /// The bytes the store keeps: the JSON array of its members in their order,
    /// the last of them left out where the response is read into the record.
    fn kept(&self) -> Vec<u8> {
        let mut members = vec![
            json!(self.method),
            json!(self.url),
            json!(self.headers),
            self.body.kept(),
            json!(self.keyed),
            json!(self.credential),
        ];
        if self.response_to_blob {
            members.push(json!(true));
        }
        Value::Array(members).to_string().into_bytes()
    }

    /// The request `bytes` keep, `None` for bytes that keep none.
    fn of_kept(bytes: &[u8]) -> Option<Self> {
        let members: Vec<Value> = serde_json::from_slice(bytes).ok()?;
        let (members, response_to_blob) = match members.as_slice() {
            [first @ .., Value::Bool(into)] if first.len() == 6 => (first, *into),
            members => (members, false),
        };
        let [method, url, headers, body, keyed, credential] = members else {
            return None;
        };
        let text = |member: &Value| member.as_str().map(str::to_string);
        Some(Self {
            method: text(method)?,
            url: text(url)?,
            headers: text(headers)?,
            body: Body::of_kept(body)?,
            keyed: keyed.as_bool()?,
            credential: text(credential)?,
            response_to_blob,
        })
    }

    /// Whether it is sent or answered by way of the store's blobs.
    fn streams(&self) -> bool {
        self.response_to_blob || self.body.is_streamed()
    }
}

/// How the document states a transient outcome is sent again.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Retry {
    max: u8,
    initial_ms: u32,
    max_ms: u32,
    multiplier_milli: u16,
}

/// The request and retry `params` state, or `None` when the host refuses them
/// (`invalid_argument`): those of `sce-host-http-fetch`
/// ([`crate::http::acceptable`]); a `retry_max` past [`RETRY_MAX`]; a
/// `retry_multiplier_milli` below 1000; a number or a boolean that is none; a
/// retry with a first wait of 0 or a longest wait below the first, which no
/// wait is made from; a `POST` or a `PATCH` sent again without a key, which
/// a server may apply twice; a keyed request whose document writes the key's
/// field itself, which the host writes; a `body_blob` that is no reference, or
/// one that names a blob beside a `body`; a `form` that is none ([`Form::given`]),
/// or one beside either or beside a `Content-Type` of the document, which the host
/// writes for a form; a credential's name longer than
/// [`CREDENTIAL_NAME_MAX`]; and a header line the host writes for a
/// credential, whichever the request names (`Authorization`,
/// `Proxy-Authorization`, `Cookie`, and the field of the `header` credential
/// in `credentials` it names).
fn arguments(
    params: &Params,
    bounds: &NamedBounds,
    credentials: &BTreeMap<String, OutboundCredential>,
) -> Option<(Request, Retry)> {
    let text = |name: &str| params.get(name).map(String::as_str).unwrap_or("");
    let (method, url, headers, body) = (text("method"), text("url"), text("headers"), text("body"));
    let credential = text("credential");
    if !acceptable(method, url, headers, body, bounds) || credential.len() > CREDENTIAL_NAME_MAX {
        return None;
    }
    let lines = header_lines(headers)?;
    let field = credentials
        .get(credential)
        .and_then(OutboundCredential::field);
    let written = |name: &str| {
        FIELDS_THE_HOST_WRITES
            .iter()
            .chain(field.as_slice())
            .any(|written| name.eq_ignore_ascii_case(written))
    };
    if lines.iter().any(|(name, _)| written(name)) {
        return None;
    }
    let streamed = blobs::reference_in(params, "body_blob")?;
    let form = Form::given(params, bounds).ok()?;
    let body = match (body, streamed.names_nothing(), form) {
        (text, true, None) => Body::Text(text.to_string()),
        ("", false, None) => {
            Body::Blob(streamed.blob().map(|blob| blob.sha256).unwrap_or_default())
        }
        ("", true, Some(form)) => Body::Form(form),
        (_, false, _) | (_, true, Some(_)) => return None,
    };
    let writes = |field: &str| {
        lines
            .iter()
            .any(|(name, _)| name.eq_ignore_ascii_case(field))
    };
    if matches!(body, Body::Form(_)) && writes(CONTENT_TYPE) {
        return None;
    }
    let flag = |name: &str, unsaid: &str| match params.get(name).map_or(unsaid, String::as_str) {
        "true" => Some(true),
        "false" => Some(false),
        _ => None,
    };
    let retry = Retry {
        max: text("retry_max").parse().ok()?,
        initial_ms: text("retry_initial_ms").parse().ok()?,
        max_ms: text("retry_max_ms").parse().ok()?,
        multiplier_milli: text("retry_multiplier_milli").parse().ok()?,
    };
    let keyed = flag("idempotent", "")?;
    // The world of a seam says nothing of blobs, which it is handed none of.
    let response_to_blob = flag("response_to_blob", "false")?;
    if retry.max > RETRY_MAX || retry.multiplier_milli < MULTIPLIER_MIN_MILLI {
        return None;
    }
    if retry.max > 0 && (retry.initial_ms == 0 || retry.max_ms < retry.initial_ms) {
        return None;
    }
    if retry.max > 0 && NOT_IDEMPOTENT.contains(&method) && !keyed {
        return None;
    }
    if keyed && writes(IDEMPOTENCY_KEY_FIELD) {
        return None;
    }
    Some((
        Request {
            method: method.to_string(),
            url: url.to_string(),
            headers: headers.to_string(),
            body,
            keyed,
            credential: credential.to_string(),
            response_to_blob,
        },
        retry,
    ))
}

/// Whether the host refuses an exchange of `params` before it starts it,
/// `credentials` the ones the deployment configured.
pub(crate) fn refuses(
    params: &Params,
    bounds: &NamedBounds,
    credentials: &BTreeMap<String, OutboundCredential>,
) -> bool {
    arguments(params, bounds, credentials).is_none()
}

/// The fields of the result record at their zero, `attempts` the requests
/// sent: what a failure carries.
pub(crate) fn zero(attempts: u8) -> Value {
    json!({
        "status": 0,
        "headers": "",
        "body": "",
        "body_blob": blobs::field(&BlobRef::default()),
        "attempts": attempts,
    })
}

/// The failure `code` after `attempts` requests were sent.
fn failed(code: &str, attempts: u8) -> Outcome {
    let mut fields = zero(attempts);
    fields["error"] = json!(code);
    Outcome::Done(fields.to_string())
}

/// Whether a response of `status` reports a condition expected to pass: `408`,
/// `429`, `502`, `503` and `504`, and, for a request that carries a key,
/// `409`, by which a server says a request with that key is still being
/// processed.
fn transient(status: u16, keyed: bool) -> bool {
    matches!(status, 408 | 429 | 502 | 503 | 504) || (keyed && status == 409)
}

/// What became of an exchange the world of a seam made
/// ([`ReferenceHost::exchange_for`]): the fields of the operation's result
/// record (docs/SCE_HOST_FEATURES.md, section 5), read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Exchanged {
    /// The failure's code; empty when a server answered, whatever its status.
    pub error: String,
    /// The status of the answer, 0 for a failure.
    pub status: u16,
    /// The header lines of the answer, one a line.
    pub headers: String,
    /// The body of the answer.
    pub body: String,
    /// How many requests were sent.
    pub attempts: u8,
}

impl Exchanged {
    /// What `outcome`, of an exchange, says. One the host refused to start is
    /// the failure `invalid_argument` of no request sent. One whose transport
    /// has not answered is `network`, no response, as an attempt whose
    /// response was lost is, after the one request at least it sent: whether
    /// the server applied it is not known, and a start of it again is the same
    /// request.
    pub fn of(outcome: Outcome) -> Self {
        let failed = |code: &str| Self {
            error: code.to_string(),
            status: 0,
            headers: String::new(),
            body: String::new(),
            attempts: 0,
        };
        let record = match outcome {
            Outcome::Done(record) => record,
            Outcome::Refuse(_) => return failed("invalid_argument"),
            Outcome::Hold => {
                return Self {
                    attempts: 1,
                    ..failed(TransportFailure::Network.code())
                }
            }
        };
        let record: Value = serde_json::from_str(&record).expect("the host writes its records");
        let text = |name: &str| record[name].as_str().unwrap_or_default().to_string();
        let number = |name: &str| record[name].as_u64().unwrap_or_default();
        Self {
            error: text("error"),
            status: u16::try_from(number("status")).unwrap_or_default(),
            headers: text("headers"),
            body: text("body"),
            attempts: u8::try_from(number("attempts")).unwrap_or(u8::MAX),
        }
    }
}

/// The identity of a call of a seam that waits, as the engine hands it to the
/// seam's world (`sce_rust_runtime::seam_call_identity`; docs/adr/0243, D1):
/// what a world makes its handle of the call of, and hands to
/// [`ReferenceHost::exchange_for`] with the exchange the call makes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CallIdentity(KeptIdentity);

impl CallIdentity {
    /// The identity `bytes` write, `None` for bytes the engine writes for no
    /// call.
    pub fn read(bytes: &[u8]) -> Option<Self> {
        operation_of(bytes).map(Self)
    }

    /// The operation the call's exchange is kept and keyed under.
    pub(crate) fn operation(&self) -> OperationIdentity<'_> {
        self.0.identity()
    }

    /// The operation, as a [`Tenure`] is told a start of it begins.
    pub(crate) fn into_operation(self) -> KeptIdentity {
        self.0
    }

    /// The call, as the host's log names it.
    pub(crate) fn named(&self) -> String {
        match &self.0 {
            KeptIdentity::Invocation { invoke, .. } => invoke.clone(),
            KeptIdentity::Fact {
                position,
                machine,
                seam,
                operation,
                ..
            } => format!("{seam}.{operation} of {machine} for the entry at {position}"),
        }
    }
}

/// Why a request was not kept: `unknown_blob` where the one it names is kept no
/// more.
fn unkept(why: &Failure) -> &'static str {
    let collected =
        std::error::Error::source(why).is_some_and(<dyn std::error::Error>::is::<CollectedBlob>);
    if collected {
        UNKNOWN_BLOB
    } else {
        UNAVAILABLE
    }
}

/// The body of an attempt, what of it is in hand between the blobs it is streamed
/// from.
struct Pieces<'a> {
    left: VecDeque<Piece<'a>>,
    length: u64,
    /// Why it gave less than the whole, if it did.
    failed: Option<&'static str>,
}

enum Piece<'a> {
    Text(String),
    /// Boxed, as it holds the reader's place in the blob beside what the reader
    /// checks each chunk by: many times a text.
    Blob(Box<Source<'a>>),
}

impl<'a> Pieces<'a> {
    /// Those of `body`, each blob opened under the request `in_hand` keeps.
    fn of(body: &Body, in_hand: &'a InHand<'_>, now_ms: u64) -> Result<Self, &'static str> {
        let (mut left, mut length) = (VecDeque::new(), 0);
        for stretch in body.stretches() {
            let piece = match stretch {
                Stretch::Text(text) => {
                    length += text.len() as u64;
                    Piece::Text(text)
                }
                Stretch::File(sha256) => {
                    let address = address_named(sha256).ok_or(UNKNOWN_BLOB)?;
                    let source = in_hand.source(&address, now_ms)?;
                    length += source.length();
                    Piece::Blob(Box::new(source))
                }
            };
            left.push_back(piece);
        }
        Ok(Self {
            left,
            length,
            failed: None,
        })
    }
}

impl RequestBody for Pieces<'_> {
    fn length(&self) -> u64 {
        self.length
    }

    fn next_piece(&mut self) -> Result<Option<Vec<u8>>, BodyEnded> {
        while let Some(piece) = self.left.front_mut() {
            let bytes = match piece {
                Piece::Text(text) => Some(std::mem::take(text).into_bytes()),
                Piece::Blob(source) => match source.next_piece() {
                    Ok(bytes) => bytes,
                    Err(ended) => {
                        self.failed = source.failed();
                        return Err(ended);
                    }
                },
            };
            match bytes {
                Some(bytes) if !bytes.is_empty() => return Ok(Some(bytes)),
                _ => drop(self.left.pop_front()),
            }
        }
        Ok(None)
    }
}

/// What the streams of one attempt are: both are opened before it is sent, and
/// neither is used by another.
struct Streams<'a> {
    source: Option<Pieces<'a>>,
    sink: Option<Sink<'a>>,
}

/// The streams `request` needs; none for one that streams nothing. A response to
/// `HEAD` has no body, so it names no blob. `bound` is the most of a response's
/// body the host reads into a blob.
fn streams<'a>(
    in_hand: Option<&'a InHand<'_>>,
    request: &Request,
    bound: usize,
    now_ms: Option<u64>,
) -> Result<Streams<'a>, &'static str> {
    if !request.streams() {
        return Ok(Streams {
            source: None,
            sink: None,
        });
    }
    let (in_hand, now_ms) = in_hand.zip(now_ms).ok_or(UNAVAILABLE)?;
    let source = if request.body.is_streamed() {
        Some(Pieces::of(&request.body, in_hand, now_ms)?)
    } else {
        None
    };
    let sink = if request.response_to_blob && request.method != "HEAD" {
        Some(in_hand.sink(u64::try_from(bound).unwrap_or(u64::MAX), now_ms)?)
    } else {
        None
    };
    Ok(Streams { source, sink })
}

/// Send `attempt` once, over `streams` where it has any. `Err` is the code of a
/// stream that ended before its end, and of a transport that streams none.
fn send<T: Transport>(
    host: &mut ReferenceHost<T>,
    id: &str,
    attempt: &HttpRequest,
    streams: &mut Streams<'_>,
) -> Result<Answer, &'static str> {
    let Streams { source, sink } = streams;
    if source.is_none() && sink.is_none() {
        return Ok(host.transport.exchange(attempt));
    }
    let ReferenceHost {
        transport, clock, ..
    } = host;
    let mut timed = sink.as_mut().map(|sink| TimedSink {
        sink,
        clock: &mut **clock,
    });
    let answer = transport.exchange_streaming(
        attempt,
        source.as_mut().map(|source| source as &mut dyn RequestBody),
        timed.as_mut().map(|timed| timed as &mut dyn ResponseBody),
    );
    let Some(answer) = answer else {
        sce_rust_runtime::sce_log_info!(
            "{HTTP_EXCHANGE} {id}: the host's transport streams no body"
        );
        return Err(UNAVAILABLE);
    };
    let ended = source
        .as_ref()
        .and_then(|source| source.failed)
        .or_else(|| sink.as_ref().and_then(Sink::failed));
    ended.map_or(Ok(answer), Err)
}

/// Perform an exchange of `identity`, an operation the host's log names `id`,
/// whose arguments were accepted, asked as `ask` says: within the milliseconds
/// its document gave it, if it gave any, and its request kept in the holding of
/// the session that makes it, if it is held.
pub(crate) fn perform<T: Transport>(
    host: &mut ReferenceHost<T>,
    identity: &OperationIdentity<'_>,
    id: &str,
    params: &Params,
    ask: Ask<'_>,
) -> Outcome {
    let Ask {
        tenure,
        deadline_ms,
        ..
    } = ask;
    let policy = host
        .exchange_policy
        .expect("a host that serves the exchange holds its policy");
    let Some((mut given, retry)) = arguments(params, &host.bounds, &host.outbound_credentials)
    else {
        unreachable!("the arguments were accepted")
    };
    let Some(began) = host.clock.read() else {
        sce_rust_runtime::sce_log_info!("{HTTP_EXCHANGE} {id}: the clock gave no time");
        return failed(UNAVAILABLE, 0);
    };
    let Ok(now_ms) = u64::try_from(began.utc_ms) else {
        return failed(UNAVAILABLE, 0);
    };
    let found = match tenure {
        Some(tenure) => tenure.kept_request(&*host.exchanges, identity),
        None => host.exchanges.kept_request(identity),
    };
    let kept = match found {
        Ok(kept) => kept,
        Err(why) => {
            sce_rust_runtime::sce_log_info!("{HTTP_EXCHANGE} {id}: no kept request read, {why}");
            return failed(UNAVAILABLE, 0);
        }
    };
    // What an entry of a journal is carried out by is no session's, so it has no
    // blobs: a call of a seam, whose world is handed none.
    let in_hand = match identity {
        OperationIdentity::Invocation(invocation) => InHand::of(host, *invocation, ask),
        OperationIdentity::Fact(_) => None,
    };
    if let (Some(in_hand), Some(_)) = (&in_hand, &kept) {
        match in_hand.kept() {
            Ok(None) => {}
            Ok(Some(first)) => {
                sce_rust_runtime::sce_log_info!(
                    "{HTTP_EXCHANGE} {id}: started again, answered as first"
                );
                return Outcome::Done(first);
            }
            Err(code) => return failed(code, 0),
        }
    }
    // The key is made before the request is kept: a kept request is the mark
    // that it may have been sent.
    let mut key = None;
    let (request, kept_ms, repeat) = match kept {
        Some(kept) => (Request::of_kept(&kept.request), kept.kept_ms, true),
        None => {
            // A credential the host does not present to the URL refuses the
            // exchange before its request is kept, the mark that it may have
            // been sent.
            if let Err(code) = outbound::admits(host, &given.credential, &given.url) {
                return failed(code, 0);
            }
            if given.streams() && in_hand.is_none() {
                sce_rust_runtime::sce_log_info!(
                    "{HTTP_EXCHANGE} {id}: the host has no blobs of the session"
                );
                return failed(UNAVAILABLE, 0);
            }
            let named = match given.body.blobs() {
                Ok(named) => named,
                Err(code) => return failed(code, 0),
            };
            if let Body::Form(form) = given.body {
                let Some(form) = form.bounded(&mut *host.random) else {
                    sce_rust_runtime::sce_log_info!(
                        "{HTTP_EXCHANGE} {id}: the random source gave no boundary of the form"
                    );
                    return failed(UNAVAILABLE, 0);
                };
                given.body = Body::Form(form);
            }
            if given.keyed {
                match key_of(host, identity, id, now_ms) {
                    Some(made) => key = Some(made),
                    None => return failed(UNAVAILABLE, 0),
                }
            }
            let keeping = KeptRequest {
                request: given.kept(),
                kept_ms: now_ms,
            };
            let store = &*host.exchanges;
            let kept = match identity {
                OperationIdentity::Invocation(invocation) if !named.is_empty() => match tenure {
                    Some(tenure) => {
                        tenure.keep_request_holding(store, invocation, &keeping, &named)
                    }
                    None => store.keep_request_holding(invocation, None, &keeping, &named),
                },
                _ => match tenure {
                    Some(tenure) => tenure.keep_request(store, identity, &keeping),
                    None => store.keep_request(identity, None, &keeping),
                },
            };
            match kept {
                Ok(Keeping::Kept) => (Some(given), now_ms, false),
                // The process that holds the session now makes the exchange, or its session is
                // done with it.
                Ok(Keeping::Superseded) => {
                    sce_rust_runtime::sce_log_info!(
                        "{HTTP_EXCHANGE} {id}: not sent, the session is held by this process no \
                         more"
                    );
                    return failed(UNAVAILABLE, 0);
                }
                // Another start of the invocation kept its request first.
                Ok(Keeping::Held(other)) => (Request::of_kept(&other.request), other.kept_ms, true),
                Err(why) => {
                    sce_rust_runtime::sce_log_info!(
                        "{HTTP_EXCHANGE} {id}: the request was not kept, {why}"
                    );
                    return failed(unkept(&why), 0);
                }
            }
        }
    };
    let Some(request) = request else {
        sce_rust_runtime::sce_log_info!("{HTTP_EXCHANGE} {id}: the kept request is unreadable");
        return failed(UNAVAILABLE, 0);
    };
    if repeat && !request.keyed && NOT_IDEMPOTENT.contains(&request.method.as_str()) {
        sce_rust_runtime::sce_log_info!(
            "{HTTP_EXCHANGE} {id}: a {} without a key, started again, is not sent again",
            request.method
        );
        return failed(OUTCOME_UNKNOWN, 0);
    }
    if let Err(code) = outbound::admits(host, &request.credential, &request.url) {
        return failed(code, 0);
    }
    let credential = host.outbound_credentials.get(&request.credential).cloned();
    if request.keyed && key.is_none() {
        match key_of(host, identity, id, now_ms) {
            Some(made) => key = Some(made),
            None => return failed(UNAVAILABLE, 0),
        }
    }
    let Some(mut headers) = header_lines(&request.headers) else {
        return failed(UNAVAILABLE, 0);
    };
    if let Some(key) = key {
        headers.push((IDEMPOTENCY_KEY_FIELD.to_string(), key));
    }
    if let Body::Form(form) = &request.body {
        headers.push((CONTENT_TYPE.to_string(), form.content_type()));
    }
    let sent = HttpRequest {
        method: request.method.clone(),
        url: request.url.clone(),
        headers,
        body: if request.body.is_streamed() {
            String::new()
        } else {
            let whole = request
                .body
                .stretches()
                .into_iter()
                .map(|stretch| match stretch {
                    Stretch::Text(text) => text,
                    Stretch::File(_) => unreachable!("a body with a file is streamed"),
                });
            whole.collect()
        },
    };
    let deadline_at = deadline_ms.map(|ms| {
        began
            .monotonic_ms
            .saturating_add(i64::try_from(ms).unwrap_or(i64::MAX))
    });
    let mut attempts: u8 = 0;
    let mut backoff: Option<i64> = None;
    // The access token a server answered `invalid_token`, and whether the
    // request was sent again for it, which happens once.
    let mut rejected: Option<Secret> = None;
    let mut resent = false;
    loop {
        if request.keyed {
            let now = host
                .clock
                .read()
                .and_then(|reading| u64::try_from(reading.utc_ms).ok());
            let within = now
                .is_some_and(|now| now.saturating_sub(kept_ms) <= policy.idempotency_window_ms());
            if !within {
                sce_rust_runtime::sce_log_info!(
                    "{HTTP_EXCHANGE} {id}: past the window the servers keep a key in, not sent"
                );
                return failed(OUTCOME_UNKNOWN, attempts);
            }
        }
        let mut attempt = sent.clone();
        let mut presented = None;
        if let Some(credential) = &credential {
            match outbound::header(host, credential, rejected.as_ref(), deadline_at) {
                Ok(header) => {
                    attempt
                        .headers
                        .push((header.field, header.value.as_str().to_owned()));
                    presented = header.access;
                }
                Err(code) => return failed(code, attempts),
            }
        }
        let now_ms = if request.streams() {
            blobs::now_ms(&mut *host.clock)
        } else {
            None
        };
        let bound = host.bounds.http_stream_body;
        let went = match streams(in_hand.as_ref(), &request, bound, now_ms) {
            Ok(mut streams) => {
                attempts += 1;
                send(host, id, &attempt, &mut streams).map(|answer| (answer, streams.sink))
            }
            Err(code) => Err(code),
        };
        for (_, value) in &mut attempt.headers {
            value.zeroize();
        }
        let (answer, sink) = match went {
            Ok(went) => went,
            Err(code) => return failed(code, attempts),
        };
        let into = in_hand.as_ref().zip(sink);
        let refresh = !resent
            && credential
                .as_ref()
                .is_some_and(OutboundCredential::refreshes)
            && matches!(&answer, Ok(Some(response)) if outbound::rejects_the_token(response));
        if refresh {
            // RFC 9110 section 15.5.2: the request was not applied.
            resent = true;
            rejected = presented;
            continue;
        }
        let again = match &answer {
            Err(TransportFailure::Network) => true,
            Ok(Some(response)) => transient(response.status, request.keyed),
            _ => false,
        };
        if !again || attempts - u8::from(resent) > retry.max {
            return finish(host, id, &request.method, (answer, attempts), into);
        }
        let next = match backoff {
            None => i64::from(retry.initial_ms),
            Some(prev) => match retry_next_backoff(
                prev,
                f64::from(retry.multiplier_milli) / 1000.0,
                i64::from(retry.max_ms),
            ) {
                Ok(next) => next,
                Err(_) => return finish(host, id, &request.method, (answer, attempts), into),
            },
        };
        backoff = Some(next);
        let mut wait = spread(host, next, policy.jitter_pct());
        if let Ok(Some(response)) = &answer {
            let now = host.clock.read().map(|reading| reading.utc_ms);
            if let Some(after) = retry_after(response, now) {
                if after > i64::from(retry.max_ms) {
                    sce_rust_runtime::sce_log_info!(
                        "{HTTP_EXCHANGE} {id}: Retry-After {after} ms is past retry_max_ms"
                    );
                    return finish(host, id, &request.method, (answer, attempts), into);
                }
                wait = wait.max(after);
            }
        }
        if let Some(at) = deadline_at {
            let ends = host
                .clock
                .read()
                .map(|reading| reading.monotonic_ms.saturating_add(wait));
            if ends.is_none_or(|ends| ends > at) {
                return finish(host, id, &request.method, (answer, attempts), into);
            }
        }
        host.clock.sleep(u64::try_from(wait).unwrap_or(0));
    }
}

/// The value of the key every attempt of `identity` carries, an operation the
/// host's log names `id`, made at `now_ms`; `None` when the key ring makes
/// none.
fn key_of<T: Transport>(
    host: &mut ReferenceHost<T>,
    identity: &OperationIdentity<'_>,
    id: &str,
    now_ms: u64,
) -> Option<String> {
    let ReferenceHost {
        keyring, random, ..
    } = host;
    match idempotency_key(keyring, identity, now_ms, random) {
        Ok(key) => Some(key),
        Err(why) => {
            sce_rust_runtime::sce_log_info!("{HTTP_EXCHANGE} {id}: no idempotency key, {why}");
            None
        }
    }
}

/// The wait `base` spread by up to `pct` percent either way, from a number
/// the host's random source draws (`retry_jittered`); `base` itself when the
/// source gives nothing.
fn spread<T: Transport>(host: &mut ReferenceHost<T>, base: i64, pct: u8) -> i64 {
    let mut drawn = [0u8; 8];
    if !host.random.fill(&mut drawn) {
        return base;
    }
    retry_jittered(base, i64::from(pct), i64::from_le_bytes(drawn) & i64::MAX).unwrap_or(base)
}

/// The operation's outcome after its last attempt, the `attempts`th, answered
/// `answer`, its body streamed `into` an upload where the request asked for a
/// blob and its method has one.
fn finish<T: Transport>(
    host: &mut ReferenceHost<T>,
    id: &str,
    method: &str,
    (answer, attempts): (Answer, u8),
    into: Option<(&InHand<'_>, Sink<'_>)>,
) -> Outcome {
    match answer {
        Ok(Some(mut response)) => {
            response.headers.retain(|(name, _)| {
                !FIELDS_LEFT_OUT
                    .iter()
                    .any(|left| name.eq_ignore_ascii_case(left))
            });
            match answered(method, response, &host.bounds) {
                Ok(mut fields) => {
                    fields["attempts"] = json!(attempts);
                    fields["body_blob"] = blobs::field(&BlobRef::default());
                    let Some((in_hand, sink)) = into else {
                        return record(fields);
                    };
                    blobs::now_ms(&mut *host.clock)
                        .ok_or(UNAVAILABLE)
                        .and_then(|now_ms| sink.finish(now_ms))
                        .and_then(|made| {
                            // The document reads the type of the bytes out of the
                            // headers, and writes it and a name into its reference.
                            let reference = BlobRef::in_transit(blobs::in_transit(&made), "", "");
                            fields["body_blob"] = blobs::field(&reference);
                            in_hand.keep(&made, blobs::result(fields))
                        })
                        .map_or_else(|code| failed(code, attempts), Outcome::Done)
                }
                Err(code) => failed(code, attempts),
            }
        }
        Ok(None) => {
            host.held.push(id.to_string());
            Outcome::Hold
        }
        Err(why) => failed(why.code(), attempts),
    }
}

/// The wait in milliseconds a response's `Retry-After` asks for (RFC 9110
/// section 10.2.3): its delay in seconds, or the time from `now_utc_ms` to its
/// HTTP-date, none below 0. `None` for a response without the field, or with
/// one that is neither, or a date when the clock gives no time.
fn retry_after(response: &HttpResponse, now_utc_ms: Option<i64>) -> Option<i64> {
    let (_, value) = response
        .headers
        .iter()
        .find(|(name, _)| name.eq_ignore_ascii_case("retry-after"))?;
    let value = value.trim();
    if !value.is_empty() && value.bytes().all(|byte| byte.is_ascii_digit()) {
        // A delay too long for the number is longer than any wait.
        return Some(
            value
                .parse::<i64>()
                .map_or(i64::MAX, |seconds| seconds.saturating_mul(1000)),
        );
    }
    let now = now_utc_ms?;
    let at = http_date_ms(value, now)?;
    Some(at.saturating_sub(now).max(0))
}

/// The three-letter names of the months, as an HTTP-date spells them.
const MONTHS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

/// The milliseconds since 1970 of an HTTP-date (RFC 9110 section 5.6.7) in any
/// of its three forms: `Sun, 06 Nov 1994 08:49:37 GMT`, the obsolete
/// `Sunday, 06-Nov-94 08:49:37 GMT`, whose year of two digits is the latest
/// with those digits no more than 50 years after `now_utc_ms`, and the
/// obsolete `Sun Nov  6 08:49:37 1994`. `None` for a text that is none.
fn http_date_ms(text: &str, now_utc_ms: i64) -> Option<i64> {
    let (day, month, year, clock) = if let Some((_, rest)) = text.split_once(", ") {
        match rest.split(' ').collect::<Vec<_>>().as_slice() {
            [day, month, year, clock, "GMT"] if year.len() == 4 => (
                day.parse::<u32>().ok()?,
                *month,
                year.parse::<i64>().ok()?,
                *clock,
            ),
            [date, clock, "GMT"] => {
                let mut parts = date.split('-');
                let (Some(day), Some(month), Some(year), None) =
                    (parts.next(), parts.next(), parts.next(), parts.next())
                else {
                    return None;
                };
                if year.len() != 2 {
                    return None;
                }
                let two = year.parse::<i64>().ok()?;
                let now_year = year_of_day(now_utc_ms.div_euclid(86_400_000));
                let mut full = now_year - now_year.rem_euclid(100) + two;
                if full > now_year + 50 {
                    full -= 100;
                }
                (day.parse::<u32>().ok()?, month, full, *clock)
            }
            _ => return None,
        }
    } else {
        match text.split_whitespace().collect::<Vec<_>>().as_slice() {
            [_, month, day, clock, year] if year.len() == 4 => (
                day.parse::<u32>().ok()?,
                *month,
                year.parse::<i64>().ok()?,
                *clock,
            ),
            _ => return None,
        }
    };
    let month = MONTHS.iter().position(|name| *name == month)?;
    let mut parts = clock.split(':');
    let (Some(hour), Some(minute), Some(second), None) =
        (parts.next(), parts.next(), parts.next(), parts.next())
    else {
        return None;
    };
    let (hour, minute, second) = (
        hour.parse::<i64>().ok()?,
        minute.parse::<i64>().ok()?,
        second.parse::<i64>().ok()?,
    );
    if !(1..=31).contains(&day) || hour > 23 || minute > 59 || second > 60 {
        return None;
    }
    let days = day_of(year, u32::try_from(month).ok()? + 1, day);
    Some((days * 86_400 + hour * 3_600 + minute * 60 + second) * 1_000)
}

/// The days since 1970-01-01 of a date of the proleptic Gregorian calendar
/// (H. Hinnant, "chrono-Compatible Low-Level Date Algorithms").
fn day_of(year: i64, month: u32, day: u32) -> i64 {
    let year = if month <= 2 { year - 1 } else { year };
    let era = year.div_euclid(400);
    let of_era = year - era * 400;
    let month = i64::from(month);
    let of_year =
        (153 * (if month > 2 { month - 3 } else { month + 9 }) + 2) / 5 + i64::from(day) - 1;
    let of_era_days = of_era * 365 + of_era / 4 - of_era / 100 + of_year;
    era * 146_097 + of_era_days - 719_468
}

/// The year of the day `days` after 1970-01-01, the inverse of [`day_of`]'s.
fn year_of_day(days: i64) -> i64 {
    let shifted = days + 719_468;
    let era = shifted.div_euclid(146_097);
    let of_era = shifted - era * 146_097;
    let year_of_era = (of_era - of_era / 1_460 + of_era / 36_524 - of_era / 146_096) / 365;
    let of_year = of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_index = (5 * of_year + 2) / 153;
    let year = year_of_era + era * 400;
    if month_index >= 10 {
        year + 1
    } else {
        year
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// RFC 9110 section 5.6.7's example, 784111777 seconds after 1970, in its
    /// three forms.
    const EXAMPLE_MS: i64 = 784_111_777_000;

    /// 2026-01-01T00:00:00Z.
    const IN_2026_MS: i64 = 1_767_225_600_000;

    fn answered_with(value: &str) -> HttpResponse {
        HttpResponse {
            status: 503,
            headers: vec![("Retry-After".to_string(), value.to_string())],
            body: Vec::new(),
        }
    }

    /// Red if a form were not read, or a day or a year were counted off by one.
    #[test]
    fn an_http_date_is_read_in_each_of_its_three_forms() {
        for text in [
            "Sun, 06 Nov 1994 08:49:37 GMT",
            "Sunday, 06-Nov-94 08:49:37 GMT",
            "Sun Nov  6 08:49:37 1994",
        ] {
            assert_eq!(http_date_ms(text, IN_2026_MS), Some(EXAMPLE_MS), "{text}");
        }
        assert_eq!(
            http_date_ms("Thu, 01 Jan 1970 00:00:00 GMT", IN_2026_MS),
            Some(0)
        );
        assert_eq!(
            http_date_ms("Thursday, 01-Jan-26 00:00:00 GMT", IN_2026_MS),
            Some(IN_2026_MS),
            "a year of two digits no more than 50 years ahead is this century's"
        );
        assert_eq!(year_of_day(IN_2026_MS / 86_400_000), 2026);
        assert_eq!(year_of_day(IN_2026_MS / 86_400_000 - 1), 2025);
        for text in [
            "Sun, 06 Nov 1994 08:49:37 UTC",
            "Sun, 06 Foo 1994 08:49:37 GMT",
            "Sun, 32 Nov 1994 08:49:37 GMT",
            "Sun, 06 Nov 1994 24:00:00 GMT",
            "tomorrow",
        ] {
            assert_eq!(http_date_ms(text, IN_2026_MS), None, "{text}");
        }
    }

    /// A delay in seconds is that many thousand milliseconds, a date the time
    /// to it, a date already past no wait. Red if the delay were read as
    /// milliseconds.
    #[test]
    fn a_retry_after_is_a_delay_or_a_date() {
        assert_eq!(retry_after(&answered_with("120"), None), Some(120_000));
        assert_eq!(
            retry_after(
                &answered_with("Thu, 01 Jan 2026 00:00:05 GMT"),
                Some(IN_2026_MS)
            ),
            Some(5_000)
        );
        assert_eq!(
            retry_after(
                &answered_with("Thu, 01 Jan 1970 00:00:00 GMT"),
                Some(IN_2026_MS)
            ),
            Some(0)
        );
        assert_eq!(
            retry_after(&answered_with("99999999999999999999"), None),
            Some(i64::MAX)
        );
        assert_eq!(retry_after(&answered_with("soon"), Some(IN_2026_MS)), None);
        let without = HttpResponse {
            status: 503,
            headers: Vec::new(),
            body: Vec::new(),
        };
        assert_eq!(retry_after(&without, Some(IN_2026_MS)), None);
    }

    /// Red if a status the ADR names were left out, or `409` repeated without a
    /// key, or a `500` repeated.
    #[test]
    fn the_transient_statuses_are_those_expected_to_pass() {
        for status in [408, 429, 502, 503, 504] {
            assert!(transient(status, false), "{status}");
        }
        assert!(transient(409, true));
        assert!(!transient(409, false));
        for status in [200, 400, 401, 404, 422, 500] {
            assert!(!transient(status, true), "{status}");
        }
    }

    /// The kept bytes read back as the request they keep, a body that is a blob
    /// and a response that is to be one among it. Red if a member were dropped, or
    /// the bytes of a request without them changed.
    #[test]
    fn a_kept_request_reads_back_as_itself() {
        let request = Request {
            method: "POST".to_string(),
            url: "https://api.example.com/orders".to_string(),
            headers: "Content-Type: application/json".to_string(),
            body: Body::Text("{\"n\":1}".to_string()),
            keyed: true,
            credential: "orders".to_string(),
            response_to_blob: false,
        };
        assert_eq!(
            request.kept(),
            br#"["POST","https://api.example.com/orders","Content-Type: application/json","{\"n\":1}",true,"orders"]"#,
            "what a store holds of a request that names no blob is what it always was"
        );
        assert_eq!(Request::of_kept(&request.kept()), Some(request.clone()));
        let streamed = Request {
            body: Body::Blob("ab".repeat(32)),
            response_to_blob: true,
            ..request
        };
        assert_eq!(Request::of_kept(&streamed.kept()), Some(streamed));
        assert_eq!(Request::of_kept(b"not json"), None);
        assert_eq!(Request::of_kept(br#"["GET","",""]"#), None);
    }
}
