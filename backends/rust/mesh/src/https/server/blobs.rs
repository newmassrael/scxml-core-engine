// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The server's half of the blob routes (docs/adr/0153, D6 and D7; SCE_MESH.md section 22.10): a
//! client uploads, downloads and lets go of the blobs it holds.
//!
//! A request is let in by the rule an exchange is (`let_in`), and an instance's is made under an
//! incarnation it is a member under now, which an upload is judged by again before its bytes become
//! a blob. Every answer to a request that was let in is signed, whatever it says.
//!
//! The contract of the store is synchronous and a transfer lasts as long as its client takes, so
//! each runs its side of the store on a thread of its own, joined to the connection by a channel of
//! one piece: a slow client holds up its thread and nothing else. There are at most `blob_streams`
//! of them for a binding, and each ends when its `blob_timeout_ms` has passed, whether or not its
//! client reads.

use alloc::sync::Arc;
use core::fmt;
use core::pin::Pin;
use core::task::{ready, Context, Poll};
use std::collections::HashMap;
use std::sync::Mutex;
use std::time::Duration;

use bytes::Bytes;
use http_body_util::{BodyExt, Full};
use hyper::body::{Body, Frame, Incoming, SizeHint};
use hyper::header::{HeaderName, HeaderValue, CONTENT_LENGTH};
use hyper::{HeaderMap, Method, Request, Response, StatusCode};
use sce_rust_crypto::blobs::{BlobError, Blobs, Declared, HandleKey, Leases, Reference};
use sce_rust_metrics::{BlobOutcome, BlobTransfer, Counter, Metrics, ServerShed};
use sce_rust_session_store::blob::{Holder, HolderKind};
use sce_rust_session_store::{ActorName, BlobStore, MembershipStore};
use tokio::sync::{mpsc, oneshot, OwnedSemaphorePermit, Semaphore};
use tokio::time::Instant;

use super::{header_field, let_in, request_target, stale, Barred, Claim, Entered, Shared, Signing};
use crate::frame;
use crate::https::blobs::{
    blob_tag, content_range, content_range_outside, part_of, route_of, write_answer, BlobMethod,
    Part, ANSWER_TYPE, BYTES_TYPE, CONTENT_RANGE_HEADER, RANGE_HEADER, REPR_DIGEST_HEADER,
};
use crate::https::freshness::FRESH_HEADER;
use crate::https::front::{unix_millis, Came, Counted};
use crate::https::principal::PersonProof;
use crate::https::rate::{retry_seconds, Limiter, Verdict};
use crate::https::signature::{
    content_digest, digest_field, sha256_of_field, BlobAsk, CONTENT_DIGEST_HEADER,
};
use crate::https::{incarnation_of, is_path_segment, ETAG_HEADER, IF_MATCH_HEADER, PATH_ROOT};
use crate::peers::{instance_of, ClientBlobs, ClientUploads, EdgeRates, Machine, PeerLink};

/// Why a lock of this module cannot be poisoned.
const HELD: &str = "nothing that holds it panics";

/// What the clients of a server may ask of its machine's blobs, by the peer whose binding says so: a
/// client the machine lists, or the open machine an instance is of.
pub(super) struct Kept(HashMap<&'static str, Arc<Binding>>);

/// What one binding declares under `blobs:`, and what its clients spend of it.
struct Binding {
    blobs: Blobs<Arc<dyn BlobStore>>,
    terms: ClientBlobs,
    /// A place for each transfer served at once.
    streams: Arc<Semaphore>,
    /// The limiter of the uploads of one client, where the deployment left it on.
    new_blobs: Option<Mutex<Limiter<String>>>,
    /// Held while the room of a client is read and an upload is counted into it, so that two of its
    /// uploads do not both take the last of it.
    staging: Mutex<()>,
}

impl Kept {
    pub(super) fn new(store: &Arc<dyn BlobStore>, handles: &HandleKey, machine: &Machine) -> Self {
        let open = machine.open_peers.iter().map(|open| &open.peer);
        Self(
            machine
                .peers
                .iter()
                .chain(open)
                .filter_map(|peer| match &peer.link {
                    PeerLink::HttpsAccept {
                        blobs: Some(terms),
                        rate,
                        ..
                    } => Some((
                        peer.name,
                        Arc::new(Binding::new(Arc::clone(store), handles, *terms, rate)),
                    )),
                    _ => None,
                })
                .collect(),
        )
    }

    fn of(&self, name: &str) -> Option<&Arc<Binding>> {
        self.0
            .get(instance_of(name).map_or(name, |(machine, _)| machine))
    }
}

impl Binding {
    fn new(
        store: Arc<dyn BlobStore>,
        handles: &HandleKey,
        terms: ClientBlobs,
        rate: &EdgeRates,
    ) -> Self {
        let leases = Leases {
            upload_ms: u64::from(terms.blob_timeout_ms),
            grant_ms: terms.grant_ms,
        };
        let limited = terms.uploads.and_then(|uploads| uploads.new_blobs);
        Self {
            blobs: Blobs::new(store, handles.clone(), leases),
            terms,
            streams: Arc::new(Semaphore::new(terms.blob_streams as usize)),
            new_blobs: limited.map(|rate_of| Mutex::new(Limiter::new(rate_of, rate.max_tracked))),
            staging: Mutex::new(()),
        }
    }
}

/// A request of a blob route, as its method and its path say it.
pub(super) struct Route {
    binding: Arc<Binding>,
    name: String,
    wanted: Wanted,
}

enum Wanted {
    Upload(ClientUploads),
    Download { handle: String },
    Release { handle: String },
}

impl Wanted {
    fn method(&self) -> BlobMethod {
        match self {
            Wanted::Upload(_) => BlobMethod::Upload,
            Wanted::Download { .. } => BlobMethod::Download,
            Wanted::Release { .. } => BlobMethod::Release,
        }
    }

    fn transfer(&self) -> BlobTransfer {
        match self {
            Wanted::Upload(_) => BlobTransfer::Upload,
            Wanted::Download { .. } => BlobTransfer::Download,
            Wanted::Release { .. } => BlobTransfer::Release,
        }
    }
}

/// Whose blobs `path` names, and which of them where it names one: `None` of any other path, and
/// of a client the server binds to no blobs.
fn named<'a>(
    shared: &'a Shared,
    path: &'a str,
) -> Option<(&'a Arc<Binding>, &'a str, Option<&'a str>)> {
    let kept = shared.blobs.get()?;
    let (version, path) = path
        .strip_prefix(shared.settings.base_path.as_str())?
        .strip_prefix(PATH_ROOT)?
        .split_once('/')?;
    frame::version_of(version)?;
    let (name, handle) = route_of(path)?;
    // An instance of an open machine may be called `blobs`; the machine's own name is then bound to
    // nobody, so the path is that instance's.
    if !(is_path_segment(name) || instance_of(name).is_some()) || !(shared.is_bound)(name) {
        return None;
    }
    Some((kept.of(name)?, name, handle))
}

/// The blob route `request` asks for. `None` for any other request, which is an exchange's to
/// answer: one of another method is told [`taken_at`] its path, and an upload to a machine that takes
/// none finds nothing there.
pub(super) fn route(shared: &Shared, request: &Request<Incoming>) -> Option<Route> {
    let (binding, name, handle) = named(shared, request.uri().path())?;
    let method = request.method();
    let wanted = match handle.map(str::to_string) {
        None if method == Method::POST => Wanted::Upload(binding.terms.uploads?),
        Some(handle) if method == Method::GET => Wanted::Download { handle },
        Some(handle) if method == Method::DELETE => Wanted::Release { handle },
        _ => return None,
    };
    Some(Route {
        binding: Arc::clone(binding),
        name: name.to_string(),
        wanted,
    })
}

/// The methods the blob route at `path` takes, when one is there.
pub(super) fn taken_at(shared: &Shared, path: &str) -> Option<&'static str> {
    let (binding, _, handle) = named(shared, path)?;
    match handle {
        Some(_) => Some("GET, DELETE"),
        None => binding.terms.uploads.map(|_| "POST"),
    }
}

/// What an answer of the server carries: all of it, or the bytes of a blob as they are read.
pub(crate) enum Carried {
    Whole(Full<Bytes>),
    Stream(Handed),
}

/// An answer that ended before the length it said: a chunk of the blob did not pass its check, the
/// store failed, or the transfer took longer than it may.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct EndedShort;

impl fmt::Display for EndedShort {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("the blob was not read to its end")
    }
}

impl core::error::Error for EndedShort {}

/// The bytes of a download, as the thread that reads them hands them on.
pub(crate) struct Handed {
    pieces: mpsc::Receiver<Result<Bytes, BlobOutcome>>,
    left: u64,
    /// What the transfer came to once no byte is left.
    whole: BlobOutcome,
    counting: Counting,
}

impl Body for Carried {
    type Data = Bytes;
    type Error = EndedShort;

    fn poll_frame(
        self: Pin<&mut Self>,
        cx: &mut Context<'_>,
    ) -> Poll<Option<Result<Frame<Bytes>, EndedShort>>> {
        let handed = match self.get_mut() {
            Carried::Whole(whole) => {
                return Pin::new(whole)
                    .poll_frame(cx)
                    .map(|frame| frame.map(|frame| frame.map_err(|never| match never {})))
            }
            Carried::Stream(handed) => handed,
        };
        if handed.left == 0 {
            return Poll::Ready(None);
        }
        Poll::Ready(Some(match ready!(handed.pieces.poll_recv(cx)) {
            Some(Ok(bytes)) => {
                handed.left = handed.left.saturating_sub(bytes.len() as u64);
                if handed.left == 0 {
                    handed.counting.came_to = handed.whole;
                }
                Ok(Frame::data(bytes))
            }
            Some(Err(outcome)) => {
                handed.counting.came_to = outcome;
                Err(EndedShort)
            }
            None => Err(EndedShort),
        }))
    }

    fn is_end_stream(&self) -> bool {
        match self {
            Carried::Whole(whole) => whole.is_end_stream(),
            Carried::Stream(handed) => handed.left == 0,
        }
    }

    fn size_hint(&self) -> SizeHint {
        match self {
            Carried::Whole(whole) => whole.size_hint(),
            Carried::Stream(handed) => SizeHint::with_exact(handed.left),
        }
    }
}

/// Counts a transfer once, when it is over (docs/adr/0109, D16): as cut short until it is known to
/// have come to something else, since a client that goes ends it wherever it stands.
struct Counting {
    metrics: Arc<dyn Metrics>,
    transfer: BlobTransfer,
    came_to: BlobOutcome,
}

impl Drop for Counting {
    fn drop(&mut self) {
        self.metrics.count(
            Counter::BlobTransfers {
                transfer: self.transfer,
                outcome: self.came_to,
            },
            1,
        );
    }
}

/// The HTTP status of an answer to a transfer that came to `outcome`.
fn status_code(outcome: BlobOutcome) -> StatusCode {
    match outcome {
        BlobOutcome::Ok => StatusCode::OK,
        BlobOutcome::PartialContent => StatusCode::PARTIAL_CONTENT,
        // Nobody reads the answer to a request whose connection went.
        BlobOutcome::BadRequest | BlobOutcome::Cut => StatusCode::BAD_REQUEST,
        BlobOutcome::Unauthorized => StatusCode::UNAUTHORIZED,
        BlobOutcome::NotFound => StatusCode::NOT_FOUND,
        BlobOutcome::RequestTimeout => StatusCode::REQUEST_TIMEOUT,
        BlobOutcome::LengthRequired => StatusCode::LENGTH_REQUIRED,
        BlobOutcome::PreconditionFailed => StatusCode::PRECONDITION_FAILED,
        BlobOutcome::PayloadTooLarge => StatusCode::PAYLOAD_TOO_LARGE,
        BlobOutcome::RangeNotSatisfiable => StatusCode::RANGE_NOT_SATISFIABLE,
        BlobOutcome::TooManyRequests => StatusCode::TOO_MANY_REQUESTS,
        BlobOutcome::ServiceUnavailable => StatusCode::SERVICE_UNAVAILABLE,
        BlobOutcome::InsufficientStorage => StatusCode::INSUFFICIENT_STORAGE,
        // Found before the first byte left, so there is an answer to say it in.
        BlobOutcome::Corrupt => StatusCode::INTERNAL_SERVER_ERROR,
    }
}

/// Why a transfer that was let in was not made.
enum Unmade {
    /// What the request says is not read, or its bytes are not those it declared.
    Malformed,
    /// It says no length.
    NoLength,
    /// It is longer than the machine takes.
    TooLong,
    /// The instance stands under the incarnation no more.
    Fenced,
    /// The range begins past the end of a blob of so many bytes.
    Outside { size: u64 },
    /// The client uploads faster than it may.
    Limited(Duration),
    /// The client holds as much as it may.
    NoRoom,
    /// As many transfers as the binding serves at once are in flight, or no thread could be had.
    Busy,
    /// Its bytes did not come in their time.
    TooSlow,
    /// The connection ended before the bytes did.
    Gone,
    /// The holder has no such blob.
    Unknown,
    /// A chunk of the blob does not pass its check.
    Corrupt,
    /// A store did not answer.
    NoStore,
}

impl From<BlobError> for Unmade {
    fn from(error: BlobError) -> Self {
        match error {
            BlobError::Unknown => Unmade::Unknown,
            BlobError::Corrupt => Unmade::Corrupt,
            BlobError::PastBound { .. } => Unmade::TooLong,
            BlobError::NotDeclared => Unmade::Malformed,
            // No chunk of it came for as long as the upload's lease.
            BlobError::Ended => Unmade::TooSlow,
            BlobError::Store(_) => Unmade::NoStore,
        }
    }
}

/// An answer before it is signed.
struct Said {
    outcome: BlobOutcome,
    fields: Vec<(String, String)>,
    body: Bytes,
}

impl Said {
    fn bare(outcome: BlobOutcome) -> Self {
        Said {
            outcome,
            fields: Vec::new(),
            body: Bytes::new(),
        }
    }

    fn with(mut self, name: &str, value: String) -> Self {
        self.fields.push((name.to_string(), value));
        self
    }
}

/// Load shed for `reason`, which may be asked for again after `wait`.
fn shed(shared: &Shared, reason: ServerShed, outcome: BlobOutcome, wait: Duration) -> Said {
    shared.front.shed(reason);
    Said::bare(outcome).with("Retry-After", retry_seconds(wait).to_string())
}

fn refusal(shared: &Shared, unmade: Unmade) -> Said {
    let wait = shared.settings.retry_after;
    let unavailable = |reason| shed(shared, reason, BlobOutcome::ServiceUnavailable, wait);
    match unmade {
        Unmade::Malformed => Said::bare(BlobOutcome::BadRequest),
        Unmade::NoLength => Said::bare(BlobOutcome::LengthRequired),
        Unmade::TooLong => Said::bare(BlobOutcome::PayloadTooLarge),
        Unmade::Fenced => Said::bare(BlobOutcome::PreconditionFailed),
        Unmade::Outside { size } => Said::bare(BlobOutcome::RangeNotSatisfiable)
            .with(CONTENT_RANGE_HEADER, content_range_outside(size)),
        Unmade::Limited(wait) => shed(shared, ServerShed::Rate, BlobOutcome::TooManyRequests, wait),
        Unmade::NoRoom => Said::bare(BlobOutcome::InsufficientStorage),
        Unmade::Busy => unavailable(ServerShed::Concurrency),
        Unmade::TooSlow => Said::bare(BlobOutcome::RequestTimeout),
        Unmade::Gone => Said::bare(BlobOutcome::Cut),
        Unmade::Unknown => Said::bare(BlobOutcome::NotFound),
        Unmade::Corrupt => Said::bare(BlobOutcome::Corrupt),
        Unmade::NoStore => unavailable(ServerShed::Store),
    }
}

/// The request `headers` are of, as its signature covers it.
fn ask_of(method: BlobMethod, target_uri: String, headers: &HeaderMap) -> BlobAsk {
    BlobAsk {
        method,
        target_uri,
        headers: headers
            .keys()
            .filter_map(|name| {
                let value = header_field(headers, name.as_str())?;
                Some((name.as_str().to_string(), value))
            })
            .collect(),
    }
}

/// The head of an answer of `outcome` with `fields`, signed for the request `asked` under `sign:`.
fn head(
    shared: &Shared,
    outcome: BlobOutcome,
    mut fields: Vec<(String, String)>,
    asked: Option<&BlobAsk>,
) -> Response<()> {
    if let (Some(signer), Some(asked)) = (&shared.settings.signer, asked) {
        let status = status_code(outcome).as_u16();
        if let Some(signature) = signer.sign_blob_answer(status, &fields, asked) {
            fields.extend(signature);
        }
    }
    let mut response = Response::new(());
    *response.status_mut() = status_code(outcome);
    for (name, value) in fields {
        if let (Ok(name), Ok(value)) = (
            HeaderName::from_bytes(name.as_bytes()),
            HeaderValue::from_str(&value),
        ) {
            response.headers_mut().insert(name, value);
        }
    }
    // What a client holds is its own, and no cache between keeps it.
    response
        .headers_mut()
        .insert("Cache-Control", HeaderValue::from_static("no-store"));
    response
}

/// The whole answer `said`, signed for the request `asked` when it was let in.
fn whole(shared: &Shared, said: Said, asked: Option<&BlobAsk>) -> Response<Carried> {
    let mut fields = said.fields;
    if shared.settings.signer.is_some() && asked.is_some() {
        fields.push((
            CONTENT_DIGEST_HEADER.to_string(),
            content_digest(&said.body),
        ));
    }
    head(shared, said.outcome, fields, asked).map(|()| Carried::Whole(Full::new(said.body)))
}

/// Who a transfer is made for: the client, and where it is an instance of an open machine the
/// incarnation it stands under.
struct Party {
    name: String,
    member: Option<Member>,
}

struct Member {
    store: Arc<dyn MembershipStore>,
    incarnation: u64,
    /// Whether the machine's instances act for nobody but a person.
    person_required: bool,
}

impl Party {
    /// The client `name`, as `headers` say it stands.
    fn of(shared: &Shared, name: &str, headers: &HeaderMap) -> Result<Self, Unmade> {
        let member = match instance_of(name) {
            None => None,
            Some((machine, _)) => {
                let incarnation = header_field(headers, IF_MATCH_HEADER)
                    .and_then(|tag| incarnation_of(&tag))
                    .ok_or(Unmade::Malformed)?;
                let members = shared.members.get().ok_or(Unmade::NoStore)?;
                let login = shared
                    .principals
                    .get()
                    .and_then(|principals| principals.logins.get(machine));
                Some(Member {
                    store: Arc::clone(&members.store),
                    incarnation,
                    person_required: login
                        .is_some_and(|login| login.proof == PersonProof::Required),
                })
            }
        };
        Ok(Self {
            name: name.to_string(),
            member,
        })
    }

    fn holder(&self) -> Holder<'_> {
        Holder {
            kind: HolderKind::Client,
            id: &self.name,
        }
    }

    /// Whom it acts for at `now`, where it stands under its incarnation still (docs/adr/0113, D4;
    /// docs/adr/0116, D1). No exchange renews its lease meanwhile, so that it has not run out is
    /// read here too.
    fn stands(&self, now: u64) -> Result<Option<ActorName>, Unmade> {
        let Some(member) = &self.member else {
            return Ok(None);
        };
        let held = member
            .store
            .membership(&self.name)
            .map_err(|_| Unmade::NoStore)?
            .member
            .filter(|held| held.incarnation == member.incarnation && now < held.ends_ms())
            .ok_or(Unmade::Fenced)?;
        match held.delegation {
            Some(delegation) => Ok(instance_of(&self.name).map(|(_, instance)| ActorName {
                instance: instance.to_string(),
                person: delegation.person,
            })),
            None if member.person_required => Err(Unmade::Fenced),
            None => Ok(None),
        }
    }
}

/// What a transfer in flight holds of the server, for as long as its thread runs.
struct Places {
    _stream: OwnedSemaphorePermit,
    _counted: Counted,
}

/// Answer `request`, which asks for `route` and reached the server as `came` says.
pub(super) async fn transfer(
    shared: Arc<Shared>,
    route: Route,
    request: Request<Incoming>,
    came: Came,
) -> Response<Carried> {
    let mut counting = Counting {
        metrics: Arc::clone(shared.front.metrics()),
        transfer: route.wanted.transfer(),
        came_to: BlobOutcome::Cut,
    };
    let (asked, counted) = match enter(&shared, &route, &request, came).await {
        Ok(entered) => entered,
        Err((said, asked)) => {
            counting.came_to = said.outcome;
            return whole(&shared, said, asked.as_ref());
        }
    };
    // docs/adr/0117, D4: every answer gives the present value of the freshness step, which the
    // client's next request signs.
    let fresh = shared
        .present_value(&route.name)
        .map(|fresh| (FRESH_HEADER.to_string(), fresh));
    let made = match make(&shared, route, request, counted).await {
        Ok(made) => made,
        Err(unmade) => Made::Said(refusal(&shared, unmade)),
    };
    match made {
        Made::Said(mut said) => {
            counting.came_to = said.outcome;
            said.fields.extend(fresh);
            whole(&shared, said, asked.as_ref())
        }
        Made::Opened(opened) => {
            let Opened {
                reference,
                part,
                pieces,
            } = opened;
            let mut fields = alloc::vec![
                ("Content-Type".to_string(), BYTES_TYPE.to_string()),
                (
                    REPR_DIGEST_HEADER.to_string(),
                    digest_field(&reference.sha256)
                ),
                (ETAG_HEADER.to_string(), blob_tag(&reference.sha256)),
                ("Accept-Ranges".to_string(), "bytes".to_string()),
            ];
            let (outcome, left) = match part {
                None => (BlobOutcome::Ok, reference.size),
                Some((offset, length)) => {
                    fields.push((
                        CONTENT_RANGE_HEADER.to_string(),
                        content_range(offset, length, reference.size),
                    ));
                    (BlobOutcome::PartialContent, length)
                }
            };
            fields.extend(fresh);
            if left == 0 {
                counting.came_to = outcome;
            }
            head(&shared, outcome, fields, asked.as_ref()).map(|()| {
                Carried::Stream(Handed {
                    pieces,
                    left,
                    whole: outcome,
                    counting,
                })
            })
        }
    }
}

/// A request that was not let in: its answer, and the request it is signed for where the client was
/// proved all the same.
type NotLetIn = (Said, Option<BlobAsk>);

/// Let `request` in as an exchange of its client is, or answer it. What it is as a signature covers
/// it, where its target names a URI, and its place among the requests in flight.
async fn enter(
    shared: &Arc<Shared>,
    route: &Route,
    request: &Request<Incoming>,
    came: Came,
) -> Result<(Option<BlobAsk>, Counted), NotLetIn> {
    let settings = &shared.settings;
    let refused = |reason, outcome, wait| (shed(shared, reason, outcome, wait), None);
    let unavailable = |reason| {
        refused(
            reason,
            BlobOutcome::ServiceUnavailable,
            settings.retry_after,
        )
    };
    let limited = |wait| refused(ServerShed::Rate, BlobOutcome::TooManyRequests, wait);
    if shared.front.is_stopping() {
        return Err(unavailable(ServerShed::Stopping));
    }
    let address = shared.front.address(came.remote, request.headers());
    if let Verdict::Refused { wait } = shared.edge(|edge, now| edge.exchange(address, now)) {
        return Err(limited(wait));
    }
    let Some(counted) = shared.front.enter() else {
        return Err(unavailable(ServerShed::Concurrency));
    };
    let asked = request_target(request, came.scheme)
        .map(|target| ask_of(route.wanted.method(), target, request.headers()));
    let claim = Claim {
        name: route.name.clone(),
        headers: request.headers().clone(),
        certificate: came.certificate,
        signing: Signing::Blob(asked.clone()),
        max_skew: settings.max_skew,
    };
    let unproved = || {
        let refused = shared.unauthorized().response;
        let scheme = refused
            .headers()
            .get("WWW-Authenticate")
            .and_then(|scheme| scheme.to_str().ok())
            .unwrap_or_default();
        let said =
            Said::bare(BlobOutcome::Unauthorized).with("WWW-Authenticate", scheme.to_string());
        (said, None)
    };
    match let_in(shared, claim, address).await {
        // A name is taken by the first exchange made in it, and a transfer takes none.
        Ok(Entered { new: true, .. }) => Err(unproved()),
        Ok(Entered { new: false, .. }) => Ok((asked, counted)),
        Err(Barred::Limited(wait)) => Err(limited(wait)),
        Err(Barred::NoStore) => Err(unavailable(ServerShed::Store)),
        Err(Barred::Unproved) => Err(unproved()),
        Err(Barred::Stale(present)) => {
            let refused = stale(settings, &present, None).response;
            let fields = refused
                .headers()
                .iter()
                .filter_map(|(name, value)| {
                    Some((name.as_str().to_string(), value.to_str().ok()?.to_string()))
                })
                .collect();
            let said = Said {
                fields,
                ..Said::bare(BlobOutcome::Unauthorized)
            };
            Err((said, asked))
        }
    }
}

/// What a transfer that was let in came to, or began.
enum Made {
    Said(Said),
    Opened(Opened),
}

/// A download whose bytes are on their way.
struct Opened {
    reference: Reference,
    /// The offset and the length of what is handed on, where that was asked for.
    part: Option<(u64, u64)>,
    pieces: mpsc::Receiver<Result<Bytes, BlobOutcome>>,
}

async fn make(
    shared: &Arc<Shared>,
    route: Route,
    request: Request<Incoming>,
    counted: Counted,
) -> Result<Made, Unmade> {
    let Route {
        binding,
        name,
        wanted,
    } = route;
    let party = Party::of(shared, &name, request.headers())?;
    let places = |counted| {
        Arc::clone(&binding.streams)
            .try_acquire_owned()
            .map(|stream| Places {
                _stream: stream,
                _counted: counted,
            })
            .map_err(|_| Unmade::Busy)
    };
    let until = Instant::now() + Duration::from_millis(u64::from(binding.terms.blob_timeout_ms));
    match wanted {
        Wanted::Upload(terms) => {
            let declared = declared_by(request.headers(), terms)?;
            if let Some(limiter) = &binding.new_blobs {
                let spent =
                    shared.edge(|_, now| limiter.lock().expect(HELD).spend(&party.name, now));
                if let Verdict::Refused { wait } = spent {
                    return Err(Unmade::Limited(wait));
                }
            }
            let upload = Uploading {
                _places: places(counted)?,
                binding: Arc::clone(&binding),
                party,
                terms,
                declared,
            };
            let reference = take_in(upload, request.into_body(), until).await?;
            let said = Said {
                body: Bytes::from(write_answer(&reference)),
                ..Said::bare(BlobOutcome::Ok)
            };
            Ok(Made::Said(
                said.with("Content-Type", ANSWER_TYPE.to_string()),
            ))
        }
        Wanted::Download { handle } => {
            let download = Downloading {
                _places: places(counted)?,
                binding: Arc::clone(&binding),
                party,
                handle,
                range: header_field(request.headers(), RANGE_HEADER),
                until,
            };
            hand_on(download).await.map(Made::Opened)
        }
        Wanted::Release { handle } => tokio::task::spawn_blocking(move || {
            let _counted = counted;
            party.stands(unix_millis())?;
            binding.blobs.release(party.holder(), &handle)?;
            Ok(Made::Said(Said::bare(BlobOutcome::Ok)))
        })
        .await
        .unwrap_or(Err(Unmade::NoStore)),
    }
}

/// An upload's size and digest, as its request says them.
#[derive(Clone, Copy)]
struct Claimed {
    size: u64,
    sha256: [u8; 32],
}

fn declared_by(headers: &HeaderMap, terms: ClientUploads) -> Result<Claimed, Unmade> {
    let length = headers.get(CONTENT_LENGTH).ok_or(Unmade::NoLength)?;
    let size = length
        .to_str()
        .ok()
        .and_then(|length| length.trim().parse::<u64>().ok())
        .ok_or(Unmade::Malformed)?;
    if size > u64::from(terms.bound) {
        return Err(Unmade::TooLong);
    }
    let sha256 = header_field(headers, CONTENT_DIGEST_HEADER)
        .and_then(|digest| sha256_of_field(&digest))
        .ok_or(Unmade::Malformed)?;
    Ok(Claimed { size, sha256 })
}

/// An upload on its way to the store.
struct Uploading {
    binding: Arc<Binding>,
    party: Party,
    terms: ClientUploads,
    declared: Claimed,
    _places: Places,
}

/// What the connection hands the thread that keeps an upload.
enum Piece {
    Bytes(Bytes),
    /// The body came to its end: what was handed on is all of it.
    End,
}

/// Take the bytes of `body` in, all of them before `until`, and answer the client's reference.
async fn take_in(
    upload: Uploading,
    mut body: Incoming,
    until: Instant,
) -> Result<Reference, Unmade> {
    let (begun, began) = oneshot::channel();
    let (done, kept) = oneshot::channel();
    let (pieces, mut came) = mpsc::channel(1);
    on_its_own_thread(move || {
        let _ = done.send(upload.keep(begun, &mut came));
    })?;
    // No byte is read of a body there is no room for. What the thread said before it began is what
    // it came to.
    if began.await.is_ok() {
        let reading = async {
            while let Some(frame) = body.frame().await {
                let Ok(bytes) = frame.map_err(|_| Unmade::Gone)?.into_data() else {
                    continue;
                };
                if pieces.send(Piece::Bytes(bytes)).await.is_err() {
                    // The thread ended, and says why.
                    return Ok::<(), Unmade>(());
                }
            }
            let _ = pieces.send(Piece::End).await;
            Ok(())
        };
        tokio::time::timeout_at(until, reading)
            .await
            .map_err(|_| Unmade::TooSlow)??;
    }
    kept.await.unwrap_or(Err(Unmade::NoStore))
}

impl Uploading {
    /// Keep what `came` brings, having said by `begun` that there is room for it.
    fn keep(
        self,
        begun: oneshot::Sender<()>,
        came: &mut mpsc::Receiver<Piece>,
    ) -> Result<Reference, Unmade> {
        let holder = self.party.holder();
        self.party.stands(unix_millis())?;
        let mut upload = {
            let _staging = self.binding.staging.lock().expect(HELD);
            self.has_room()?;
            self.binding
                .blobs
                .upload(holder, self.declared.size, unix_millis())?
        };
        let _ = begun.send(());
        loop {
            match came.blocking_recv() {
                Some(Piece::Bytes(bytes)) => upload.write(&bytes, unix_millis())?,
                Some(Piece::End) => break,
                None => return Err(Unmade::Gone),
            }
        }
        // docs/adr/0116, D1: the bytes may have taken long to come, so whom they are kept for is
        // read now that they are all here.
        let now = unix_millis();
        let by = self.party.stands(now)?;
        let declared = Declared {
            size: Some(self.declared.size),
            sha256: Some(self.declared.sha256),
        };
        Ok(upload.finish(declared, by.as_ref().map(ActorName::actor), now)?)
    }

    /// Whether the client may hold what it uploads beside what it holds (docs/adr/0153, D7). What it
    /// holds already it may upload again: the answer that named it may have been lost.
    fn has_room(&self) -> Result<(), Unmade> {
        let (holder, now) = (self.party.holder(), unix_millis());
        let blobs = &self.binding.blobs;
        let handle = blobs.handle(holder, &self.declared.sha256);
        let (more, bytes) = match blobs.reference(holder, &handle, now) {
            Ok(_) | Err(BlobError::Corrupt) => (0, 0),
            Err(BlobError::Unknown) => (1, self.declared.size),
            Err(error) => return Err(error.into()),
        };
        let used = blobs.usage(holder, now)?;
        let blobs_after = used.blobs.saturating_add(used.uploads).saturating_add(more);
        let bytes_after = used.bytes.saturating_add(used.staged).saturating_add(bytes);
        if blobs_after > u64::from(self.terms.client_blobs)
            || bytes_after > self.terms.client_blob_bytes
        {
            return Err(Unmade::NoRoom);
        }
        Ok(())
    }
}

/// A download on its way from the store.
struct Downloading {
    binding: Arc<Binding>,
    party: Party,
    handle: String,
    range: Option<String>,
    until: Instant,
    _places: Places,
}

/// Open what `download` asks for, and have its bytes handed on as its client takes them.
async fn hand_on(download: Downloading) -> Result<Opened, Unmade> {
    let (opened, head) = oneshot::channel();
    let (pieces, handed) = mpsc::channel(1);
    let runtime = tokio::runtime::Handle::current();
    on_its_own_thread(move || download.read(&runtime, opened, &pieces))?;
    let (reference, part) = head.await.unwrap_or(Err(Unmade::NoStore))?;
    Ok(Opened {
        reference,
        part,
        pieces: handed,
    })
}

/// What the thread of a download says before its first byte: the blob, and the part it reads.
type Head = Result<(Reference, Option<(u64, u64)>), Unmade>;

impl Downloading {
    fn read(
        self,
        runtime: &tokio::runtime::Handle,
        opened: oneshot::Sender<Head>,
        pieces: &mpsc::Sender<Result<Bytes, BlobOutcome>>,
    ) {
        let now = unix_millis();
        let opening = self.party.stands(now).and_then(|_| {
            let reader = self
                .binding
                .blobs
                .open(self.party.holder(), &self.handle, now)?;
            let reference = reader.reference().clone();
            let outside = Unmade::Outside {
                size: reference.size,
            };
            match part_of(self.range.as_deref(), reference.size) {
                Part::Whole => Ok((reader, (reference, None))),
                Part::Outside => Err(outside),
                Part::Of { offset, length } => {
                    let reader = reader.range(offset, length).ok_or(outside)?;
                    Ok((reader, (reference, Some((offset, length)))))
                }
            }
        });
        let mut reader = match opening {
            Ok((reader, head)) => {
                if opened.send(Ok(head)).is_err() {
                    return;
                }
                reader
            }
            Err(unmade) => {
                let _ = opened.send(Err(unmade));
                return;
            }
        };
        // A client that reads nothing holds the thread no longer than the transfer may take.
        let hand = |piece| {
            // The bound is made on the runtime, whose clock it reads.
            let sent = runtime
                .block_on(async { tokio::time::timeout_at(self.until, pieces.send(piece)).await });
            matches!(sent, Ok(Ok(())))
        };
        loop {
            match reader.next_chunk() {
                Ok(Some(bytes)) => {
                    if !hand(Ok(Bytes::from(bytes))) {
                        return;
                    }
                }
                Ok(None) => break,
                Err(BlobError::Corrupt) => {
                    hand(Err(BlobOutcome::Corrupt));
                    return;
                }
                // The download ends short, and its client asks for the rest.
                Err(
                    BlobError::Unknown
                    | BlobError::PastBound { .. }
                    | BlobError::NotDeclared
                    | BlobError::Ended
                    | BlobError::Store(_),
                ) => return,
            }
        }
        // The transfer is in flight until its client has taken the last piece, which a server that
        // stops waits for.
        let _ =
            runtime.block_on(async { tokio::time::timeout_at(self.until, pieces.closed()).await });
    }
}

/// Run `work` on a thread of its own: it waits on a client, which a thread of the runtime's blocking
/// pool is not to, since what every exchange asks of the store runs there.
fn on_its_own_thread(work: impl FnOnce() + Send + 'static) -> Result<(), Unmade> {
    std::thread::Builder::new()
        .name("sce-blob".to_string())
        .spawn(work)
        .map(|_| ())
        .map_err(|_| Unmade::Busy)
}
