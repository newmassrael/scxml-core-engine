// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The door of `http_api` (SCE_MESH.md §mesh-23; docs/adr/0238, "Decided while building step 8"):
//! the server by which a system that is no machine asks a machine, over HTTP, in the machine's own
//! protocol.
//!
//! The door knows syntax and nothing of the protocol. It reads a request into the record the
//! machine's document takes (`sce:std/http/http_request.scxml`): the segments of the path and the
//! parameters of the query with their percent-encoding read, the entity tags of the conditional
//! headers, the media type, and the body as the values of its JSON text
//! ([`sce_rust_runtime::json_nodes`]). It hands the machine one envelope of the peer the binding
//! names, a request whose id the door drew, and writes the answer the machine gives it
//! (`sce:std/http/http_answer.scxml`) back as the response. What a request is worth and what it is
//! answered are the document's.
//!
//! What no document can judge the door refuses by itself, with an empty body and before the machine
//! is told: a request without a token it takes, one outside the path the machine is served at, one
//! whose target or header is no text or passes what the machine's record holds, a body too large or
//! too slow, a rate passed, a server that is stopping. Three refusals come after: of a request no
//! session of the machine can take, of one the machine gave no answer to, and of one whose answer no
//! message can say.
//!
//! **A client is answered only what is kept.** The answer leaves the machine by its transport
//! ([`Answers`]), and an endpoint that checkpoints hands its transport nothing before the write
//! that holds the run is durable (SCE_MESH.md section 10.11). So the door waits for the answer
//! alone, and needs no word of the store to vouch for it; the host's word
//! ([`ApiHost::deliver`]) only tells it early that no answer will come. An answer whose client has
//! gone is dropped: no other request waits for it, and the client learns the outcome by asking
//! again.
//!
//! What the door shares with the `https` server, the accepting of connections and their bounds, the
//! edge's limiters, the reading of a body and the stop, is one front (`https::front`).

use alloc::format;
use alloc::string::{String, ToString};
use alloc::sync::Arc;
use alloc::vec::Vec;
use std::collections::HashMap;
use std::sync::{Mutex, MutexGuard};
use std::time::Duration;

use bytes::Bytes;
use http_body_util::Full;
use hyper::body::Incoming;
use hyper::header::{
    HeaderMap, HeaderName, HeaderValue, CONTENT_LENGTH, CONTENT_TYPE, ETAG, IF_MATCH,
    IF_NONE_MATCH, LOCATION, RETRY_AFTER, WWW_AUTHENTICATE,
};
use hyper::{Method, Request, Response, StatusCode, Uri};
use sce_forge_runtime::codec::SceCursor;
use sce_rust_crypto::equal::same_secret;
use sce_rust_metrics::{
    AnsweredBy, AuthenticatorKind, Counter, Metrics, RequestStatus, ServerShed,
};
use sce_rust_runtime::json::{self, Value};
use sce_rust_runtime::json_nodes::{self, Node, Unread, READ_COMPLETE, READ_NONE};
use sha2::{Digest, Sha256};
use tokio::net::TcpListener;
use tokio::sync::oneshot;

use crate::endpoint::{Transport, TransportFailure};
use crate::generated::envelope::Envelope;
use crate::generated::pattern_kind::PatternKind;
use crate::generated::payload_codec::PayloadCodec;
use crate::generated::rpc_status::RpcStatus;
use crate::health::Health;
use crate::https::front::{self, credential, declares_more, unix_millis, whole_body};
use crate::https::front::{Behind, Bounds, Came, Front, NoBody};
use crate::https::rate::{retry_seconds, Cidr, Verdict};
use crate::https::server::{Durability, ServerSettings};
use crate::https::{draw, BEARER_SCHEME};
use crate::peers::{EdgeRates, HttpRequestBounds, Machine, PeerLink};
use crate::router::{payload_text, within};
use crate::rpc::{uuid_v4, uuid_v7};

/// The event a machine takes a request as.
pub const REQUEST_EVENT: &str = "service.request.http";

/// The event a machine answers one by.
pub const ANSWER_EVENT: &str = "service.response.http";

/// Why a lock of the door cannot be poisoned.
const HELD: &str = "the requests that wait are never left mid-update";

/// What a door is served by: deploy.yaml's keys of the binding (SCE_MESH.md §mesh-23.2), and the
/// server's own bounds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DoorSettings {
    /// The client, by the name the machine's document answers it under: the binding's target
    /// without its `#`.
    pub peer: String,
    /// deploy.yaml's `path`: where the machine's API begins, `/` or `/` followed by segments,
    /// without a trailing `/`.
    pub path: String,
    /// deploy.yaml's `max_body_bytes`: the largest request body taken in.
    pub max_body_bytes: usize,
    /// deploy.yaml's `answer_ms`: how long a request waits for the machine's answer.
    pub answer_within: Duration,
    /// How much of a request the machine's record holds.
    pub request: HttpRequestBounds,
    /// deploy.yaml's `rate:`: the limiters of the address and of its failed authentications.
    pub rates: EdgeRates,
    /// deploy.yaml's `trusted_proxies`.
    pub trusted_proxies: Vec<Cidr>,
    /// The most requests in flight at once; one more is answered `503`.
    pub max_requests: usize,
    /// What a `503` asks the client to wait (`Retry-After`, in whole seconds).
    pub retry_after: Duration,
    /// The longest a TLS handshake may take; the connection is closed past it.
    pub handshake_timeout: Duration,
    /// The longest a request's head may take to arrive; the connection is closed past it.
    pub header_timeout: Duration,
    /// The longest a request's whole body may take to arrive; the request is answered `408`.
    pub body_timeout: Duration,
    /// The most connections open at once; one more is closed at accept.
    pub max_connections: usize,
    /// The most connections open at once from one address, a trusted proxy's not counted; one more
    /// is closed at accept.
    pub max_connections_per_address: usize,
}

impl DoorSettings {
    /// A door to the machine that answers `peer` at `path` and holds of a request what `request`
    /// says, by the defaults of deploy.yaml and the bounds an `https` server keeps of its own.
    pub fn new(peer: &str, path: &str, request: HttpRequestBounds) -> Self {
        let own = ServerSettings::default();
        DoorSettings {
            peer: peer.to_string(),
            path: path.to_string(),
            max_body_bytes: own.max_body_bytes,
            answer_within: Duration::from_secs(10),
            request,
            rates: own.rates,
            trusted_proxies: own.trusted_proxies,
            max_requests: own.max_exchanges,
            retry_after: own.retry_after,
            handshake_timeout: own.handshake_timeout,
            header_timeout: own.header_timeout,
            body_timeout: own.body_timeout,
            max_connections: own.max_connections,
            max_connections_per_address: own.max_connections_per_address,
        }
    }

    /// What `machine` serves by this binding on `listen` ([`PeerLink::HttpApi`]); `None` when it
    /// serves none there. The build leaves one binding to an address.
    pub fn on(machine: &Machine, listen: &str) -> Option<DoorSettings> {
        machine.peers.iter().find_map(|peer| match peer.link {
            PeerLink::HttpApi {
                listen: at,
                path,
                max_body_bytes,
                answer_ms,
                rate,
                trusted_proxies,
                request,
            } if at == listen => Some(DoorSettings {
                max_body_bytes: usize::try_from(max_body_bytes).unwrap_or(usize::MAX),
                answer_within: Duration::from_millis(u64::from(answer_ms)),
                rates: rate,
                // The build checked every block.
                trusted_proxies: trusted_proxies
                    .iter()
                    .filter_map(|block| Cidr::parse(block))
                    .collect(),
                ..DoorSettings::new(peer.name, path, request)
            }),
            _ => None,
        })
    }

    /// What the door's front holds its connections and requests to.
    fn front(&self) -> Bounds {
        Bounds {
            handshake_timeout: self.handshake_timeout,
            header_timeout: self.header_timeout,
            max_connections: self.max_connections,
            max_connections_per_address: self.max_connections_per_address,
            max_exchanges: self.max_requests,
            rates: self.rates,
            trusted_proxies: self.trusted_proxies.clone(),
        }
    }
}

/// The tokens a request is taken with (`Authorization: Bearer <token>`): any one of them, so that
/// an old one and a new one stand together while the client is changed over. They are the
/// endpoint's and name nobody. Each is kept as its SHA-256 alone.
#[derive(Clone)]
pub struct Tokens {
    digests: Vec<[u8; 32]>,
}

impl Tokens {
    /// `tokens`; `None` when there is none, or when one is no text a header can carry as a token:
    /// empty, or holding a space or anything but printed ASCII, which no request could ever match.
    pub fn new<'a>(tokens: impl IntoIterator<Item = &'a str>) -> Option<Tokens> {
        let digests = tokens
            .into_iter()
            .map(|token| {
                let carried = !token.is_empty() && token.bytes().all(|b| b.is_ascii_graphic());
                carried.then(|| Sha256::digest(token.as_bytes()).into())
            })
            .collect::<Option<Vec<[u8; 32]>>>()?;
        (!digests.is_empty()).then_some(Tokens { digests })
    }

    /// Whether `token` is one of them. Every one is compared, each in constant time, so how long it
    /// takes tells nothing of which it was or how near a guess came.
    fn takes(&self, token: &str) -> bool {
        let given = Sha256::digest(token.as_bytes());
        self.digests
            .iter()
            .fold(false, |taken, held| same_secret(held, &given) | taken)
    }
}

impl core::fmt::Debug for Tokens {
    /// How many there are. A digest of a token somebody chose can be guessed at, and a log that
    /// prints one hands it out.
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "Tokens({})", self.digests.len())
    }
}

/// What the door tells its host of a request that failed on the server's side, and nobody else.
/// None holds a text of the client's.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Failed {
    /// The machine answered this status, a `5xx`: its document could not do what it was asked, a
    /// bound of the deployment reached among the reasons (`507`).
    Answered { status: u16 },
    /// The machine gave an answer no HTTP message can say, for this reason: the client was
    /// answered `500`. The machine is told too, as of any send that failed
    /// (`error.communication`).
    Unsayable { reason: String },
    /// No session of the machine can take the request, now or when it comes again, for this reason:
    /// what the store holds of the session cannot be read, or the request has none of the key the
    /// deployment tells the sessions apart by. The client was answered `500`, and the machine knows
    /// nothing of the request.
    Refused { reason: String },
}

/// What the door asks of its host: the pool of the machine behind it.
pub trait ApiHost: Send + Sync + 'static {
    /// Hand the machine `request`, the envelope of one request of the door's peer, run what it
    /// leaves due, and say what became of it. Nothing is answered on this word: a
    /// [`Durability::NotDurable`] ends the wait for an answer that cannot come any more, and any
    /// other leaves the door waiting for it.
    ///
    /// Called on a thread of tokio's blocking pool, for many requests at once.
    fn deliver(&self, request: Vec<u8>) -> Durability;

    /// A request failed on the server's side, as `failed` says. The host writes it where whoever
    /// runs the server looks.
    fn failed(&self, failed: Failed);
}

/// What was said to a request: the response of the machine, or how the request failed.
type Said = Result<Answer, Failed>;

/// The requests that wait for their answer, by the id the door drew for each.
type Asked = HashMap<[u8; 16], oneshot::Sender<Said>>;

/// The table of the requests that wait.
#[derive(Default)]
struct Waiting {
    asked: Mutex<Asked>,
}

impl Waiting {
    fn lock(&self) -> MutexGuard<'_, Asked> {
        self.asked.lock().expect(HELD)
    }

    /// Wait for the answer to `request`, for as long as the waiter lives.
    fn wait(self: &Arc<Self>, request: [u8; 16]) -> (Waiter, oneshot::Receiver<Said>) {
        let (sender, answered) = oneshot::channel();
        self.lock().insert(request, sender);
        let waiter = Waiter {
            waiting: Arc::clone(self),
            request,
        };
        (waiter, answered)
    }
}

/// A request that waits, until it is dropped: answered, given up, or its connection closed.
struct Waiter {
    waiting: Arc<Waiting>,
    request: [u8; 16],
}

impl Drop for Waiter {
    fn drop(&mut self) {
        self.waiting.lock().remove(&self.request);
    }
}

/// The transport the machine's answers leave by: what the machine's endpoint, or its pool, is
/// built on for the door's peer ([`Door::transport`]).
#[derive(Clone)]
pub struct Answers {
    waiting: Arc<Waiting>,
}

/// A send the door's peer cannot be given, now or later.
fn not_sent(message: String) -> TransportFailure {
    TransportFailure {
        retryable: false,
        message: Some(message),
        queue_full: None,
    }
}

impl Transport for Answers {
    fn transmit(&mut self, peer: &str, bytes: &[u8]) -> Result<(), TransportFailure> {
        let envelope = Envelope::decode(&mut SceCursor::new(bytes))
            .map_err(|_| not_sent(format!("what was sent '{peer}' is no envelope")))?;
        let request: [u8; 16] = envelope
            .invoke_id
            .filter(|_| envelope.pattern == PatternKind::RpcReply)
            .ok_or_else(|| {
                not_sent(format!(
                    "'{peer}' is a client of http_api, which is sent the answer to its request and \
                     nothing else"
                ))
            })?
            .into();
        // One whose client has gone is dropped: nobody waits for it.
        let Some(waiter) = self.waiting.lock().remove(&request) else {
            return Ok(());
        };
        let (said, sent) = match envelope.rpc_status {
            None | Some(RpcStatus::Ok) => {
                let answer = payload_text(&envelope)
                    .map_err(|codec| format!("its data is written in {codec}"))
                    .and_then(|data| Answer::read(&data));
                match answer {
                    Ok(answer) => (Ok(answer), Ok(())),
                    Err(reason) => {
                        let failure =
                            not_sent(format!("no HTTP response is this answer: {reason}"));
                        (Err(Failed::Unsayable { reason }), Err(failure))
                    }
                }
            }
            // docs/adr/0248, D5: the pool's word in a session's place, given only for a request
            // that would be refused each time. A machine's own answer is never one.
            Some(status) => {
                let reason = envelope
                    .rpc_error_message
                    .map_or_else(|| format!("{status:?}"), |reason| reason.to_string());
                (Err(Failed::Refused { reason }), Ok(()))
            }
        };
        let _ = waiter.send(said);
        sent
    }

    fn transmit_to(
        &mut self,
        peer: &str,
        member: &str,
        _bytes: &[u8],
    ) -> Result<(), TransportFailure> {
        Err(not_sent(format!(
            "'{peer}' is a client of http_api and no group, so '{member}' is no member of it"
        )))
    }
}

/// The answer of a machine, as the response it is.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Answer {
    status: StatusCode,
    headers: Vec<(HeaderName, HeaderValue)>,
    /// The JSON text of its body; `None` for an answer without one.
    body: Option<String>,
}

impl Answer {
    /// The response `data` says, the data of an event of the record
    /// `sce:std/http/http_answer.scxml`; why it says none otherwise.
    fn read(data: &str) -> Result<Answer, String> {
        let value = json::parse(data).map_err(|why| format!("its data is no JSON: {why}"))?;
        let field = |name: &str| {
            value
                .member(name)
                .ok_or_else(|| format!("its data has no '{name}'"))
        };
        let status = match field("status")? {
            Value::Number(code) => code.parse::<u16>().ok(),
            _ => None,
        };
        let status = status
            .filter(|code| (200..=599).contains(code))
            .and_then(|code| StatusCode::from_u16(code).ok())
            .ok_or_else(|| "its status is none of 200 to 599".to_string())?;
        let mut headers = Vec::new();
        for (name, header) in [
            ("entity_tag", ETAG),
            ("location", LOCATION),
            ("media_type", CONTENT_TYPE),
        ] {
            let text = match field(name)? {
                Value::Null => continue,
                Value::Text(text) => text.as_str(),
                _ => "",
            };
            let said = !text.is_empty()
                && text.trim() == text
                && (name != "entity_tag" || tag_length(text) == Some(text.len()));
            let value = said
                .then(|| HeaderValue::from_str(text).ok())
                .flatten()
                .ok_or_else(|| format!("its {name} is no value of the header {header}"))?;
            headers.push((header, value));
        }
        let body = json_nodes::from_data(field("body")?)
            .and_then(|nodes| json_nodes::write(&nodes))
            .map_err(|why| format!("its body is no JSON: {why}"))?;
        if body.is_some() {
            // RFC 9110 sections 15.3.5, 15.3.6 and 15.4.5.
            if matches!(
                status,
                StatusCode::NO_CONTENT | StatusCode::RESET_CONTENT | StatusCode::NOT_MODIFIED
            ) {
                return Err(format!("a response of {} has no body", status.as_u16()));
            }
            if !headers.iter().any(|(name, _)| name == CONTENT_TYPE) {
                return Err("its body has no media type".to_string());
            }
        }
        Ok(Answer {
            status,
            headers,
            body,
        })
    }

    /// The response, to a request that is a `HEAD` where `head` says so, whose response says how
    /// long the body is and holds none (RFC 9110 section 9.3.2).
    fn response(self, head: bool) -> Response<Full<Bytes>> {
        let body = self.body.unwrap_or_default();
        let length = body.len();
        let mut response = Response::new(Full::new(if head {
            Bytes::new()
        } else {
            Bytes::from(body)
        }));
        *response.status_mut() = self.status;
        let headers = response.headers_mut();
        for (name, value) in self.headers {
            headers.insert(name, value);
        }
        if head && length > 0 {
            headers.insert(CONTENT_LENGTH, HeaderValue::from(length));
        }
        response
    }
}

/// A request the door refuses by itself: its status, and what a header says beside it. Its body is
/// empty.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Refusal {
    status: StatusCode,
    beside: Beside,
}

/// What a refusal says beside its status.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Beside {
    Nothing,
    /// The scheme a request proves itself by (RFC 9110 section 15.5.2).
    Challenge,
    /// How long the client waits before it asks again.
    RetryAfter(Duration),
}

impl From<StatusCode> for Refusal {
    fn from(status: StatusCode) -> Self {
        Refusal {
            status,
            beside: Beside::Nothing,
        }
    }
}

impl Refusal {
    fn response(self) -> Response<Full<Bytes>> {
        let mut response = Response::new(Full::new(Bytes::new()));
        *response.status_mut() = self.status;
        let headers = response.headers_mut();
        match self.beside {
            Beside::Nothing => {}
            Beside::Challenge => {
                headers.insert(WWW_AUTHENTICATE, HeaderValue::from_static(BEARER_SCHEME));
            }
            Beside::RetryAfter(wait) => {
                headers.insert(RETRY_AFTER, HeaderValue::from(retry_seconds(wait)));
            }
        }
        response
    }
}

struct Shared {
    settings: DoorSettings,
    tokens: Tokens,
    host: Arc<dyn ApiHost>,
    front: Arc<Front>,
    waiting: Arc<Waiting>,
}

/// The door of one machine at one address. See the module documentation.
#[derive(Clone)]
pub struct Door {
    shared: Arc<Shared>,
}

impl Door {
    /// A door with `settings` that takes a request with one of `tokens` and hands it to `host`.
    pub fn new(settings: DoorSettings, tokens: Tokens, host: impl ApiHost) -> Self {
        Self::observed(settings, tokens, host, sce_rust_metrics::none())
    }

    /// [`Self::new`], reporting to `metrics` each request it answered, by who gave the answer and
    /// its status, each it shed by why, and each it answered `401` (docs/adr/0109, D16).
    pub fn observed(
        settings: DoorSettings,
        tokens: Tokens,
        host: impl ApiHost,
        metrics: Arc<dyn Metrics>,
    ) -> Self {
        let front = Arc::new(Front::new(settings.front(), metrics));
        Door {
            shared: Arc::new(Shared {
                settings,
                tokens,
                host: Arc::new(host),
                front,
                waiting: Arc::default(),
            }),
        }
    }

    /// The transport the machine's answers to this door leave by. The client holds no link that
    /// comes and goes: an answer goes back on the exchange its request came in on, so the host tells
    /// its pool once, before the door serves, that the peer is ready (`Pool::peer_ready`).
    pub fn transport(&self) -> Answers {
        Answers {
            waiting: Arc::clone(&self.shared.waiting),
        }
    }

    /// What the door says of itself (docs/adr/0109, D16): it accepts until [`Self::stop`] is
    /// called, and is stopping while a request it took in before is still in flight. It reads no
    /// store of its own.
    pub fn health(&self) -> Health {
        let stopping = self.shared.front.is_stopping();
        Health {
            accepting: !stopping,
            stopping: stopping && self.shared.front.in_flight() > 0,
            store_reachable: true,
        }
    }

    /// Accept on `listener` until it fails, or until the door is stopped ([`Self::stop`]), which
    /// answers an error of kind `Interrupted`, with TLS from `tls`
    /// ([`server_tls`](crate::https::server::server_tls)), or none, for a loopback test.
    pub async fn serve(
        &self,
        listener: TcpListener,
        tls: Option<Arc<rustls::ServerConfig>>,
    ) -> std::io::Error {
        front::serve(self.clone(), listener, tls).await
    }

    /// Stop the door in order (docs/adr/0109, D10): accept no connection more and answer every new
    /// request `503` with `Retry-After`; then wait, at most `within`, for the requests in flight,
    /// each of which still gets the answer the machine gives it. Answers whether they all did. The
    /// host stops its pool after this.
    pub async fn stop(&self, within: Duration) -> bool {
        self.shared.front.stop(within).await
    }
}

impl Behind for Door {
    type Body = Full<Bytes>;

    fn front(&self) -> &Arc<Front> {
        &self.shared.front
    }

    async fn answer(self, request: Request<Incoming>, came: Came) -> Response<Full<Bytes>> {
        let head = request.method() == Method::HEAD;
        let (answered_by, response) = match self.shared.ask(request, came).await {
            Ok(Ok(answer)) => {
                if answer.status.is_server_error() {
                    self.shared.host.failed(Failed::Answered {
                        status: answer.status.as_u16(),
                    });
                }
                (AnsweredBy::Machine, answer.response(head))
            }
            Ok(Err(failed)) => {
                self.shared.host.failed(failed);
                let refusal = Refusal::from(StatusCode::INTERNAL_SERVER_ERROR);
                (AnsweredBy::Server, refusal.response())
            }
            Err(refusal) => (AnsweredBy::Server, refusal.response()),
        };
        self.shared.front.metrics().count(
            Counter::ServerRequests {
                answered_by,
                status: RequestStatus::of(response.status().as_u16()),
            },
            1,
        );
        response
    }
}

impl Shared {
    /// Load shed for `reason`: a `503`, reported as a shed of it.
    fn shed(&self, reason: ServerShed) -> Refusal {
        self.front.shed(reason);
        Refusal {
            status: StatusCode::SERVICE_UNAVAILABLE,
            beside: Beside::RetryAfter(self.settings.retry_after),
        }
    }

    /// What a limiter of the edge answered: a `429` where it refused, reported as a shed.
    fn within_rate(&self, verdict: Verdict) -> Result<(), Refusal> {
        match verdict {
            Verdict::Admitted => Ok(()),
            Verdict::Refused { wait } => {
                self.front.shed(ServerShed::Rate);
                Err(Refusal {
                    status: StatusCode::TOO_MANY_REQUESTS,
                    beside: Beside::RetryAfter(wait),
                })
            }
        }
    }

    /// Ask the machine `request`, and wait for what it says; or the door's own refusal, in the order
    /// SCE_MESH.md §mesh-23.4 gives. A request without a token learns only whether the path is
    /// one the door serves: nothing of the bounds of the record behind it.
    async fn ask(&self, request: Request<Incoming>, came: Came) -> Result<Said, Refusal> {
        let front = &self.front;
        let settings = &self.settings;
        if front.is_stopping() {
            return Err(self.shed(ServerShed::Stopping));
        }
        let (parts, body) = request.into_parts();
        let address = front.address(came.remote, &parts.headers);
        self.within_rate(front.edge(|edge, now| edge.exchange(address, now)))?;
        let segments = below(&settings.path, parts.uri.path()).ok_or(StatusCode::NOT_FOUND)?;
        let _counted = front
            .enter()
            .ok_or_else(|| self.shed(ServerShed::Concurrency))?;
        // docs/adr/0109, D2: while the failed authentications of the address are past their rate,
        // no token is compared, so a guess costs the guesser the rate. A comparison waits for
        // nothing, so no more are made past the rate than the runtime has threads.
        self.within_rate(front.edge(|edge, now| edge.may_authenticate(None, address, now)))?;
        let taken =
            credential(&parts.headers, BEARER_SCHEME).is_some_and(|token| self.tokens.takes(token));
        if !taken {
            front.edge(|edge, now| edge.failed(None, address, now));
            front.metrics().count(
                Counter::AuthenticationFailures {
                    authenticator: AuthenticatorKind::Bearer,
                },
                1,
            );
            return Err(Refusal {
                status: StatusCode::UNAUTHORIZED,
                beside: Beside::Challenge,
            });
        }
        let head = Head::read(
            &segments,
            &parts.method,
            &parts.uri,
            &parts.headers,
            &settings.request,
        )?;
        if declares_more(&parts.headers, settings.max_body_bytes) {
            return Err(StatusCode::PAYLOAD_TOO_LARGE.into());
        }
        let body = whole_body(body, settings.max_body_bytes, settings.body_timeout)
            .await
            .map_err(|why| match why {
                NoBody::TooSlow => StatusCode::REQUEST_TIMEOUT,
                NoBody::TooLarge => StatusCode::PAYLOAD_TOO_LARGE,
                NoBody::Broken => StatusCode::BAD_REQUEST,
            })?;
        let (envelope_id, id) = drawn().ok_or_else(|| self.shed(ServerShed::RandomSource))?;
        let (_waiter, mut answered) = self.waiting.wait(id);
        let until = tokio::time::Instant::now() + settings.answer_within;
        // A body is read into its values, and the machine run, on the blocking pool rather than on
        // the runtime's workers.
        let mut handed = tokio::task::spawn_blocking({
            let host = Arc::clone(&self.host);
            let peer = settings.peer.clone();
            let bounds = settings.request;
            move || {
                let data = head.data(unix_millis(), &body, &bounds);
                envelope(&peer, envelope_id, id, &data).map(|request| host.deliver(request))
            }
        });
        let mut running = true;
        loop {
            tokio::select! {
                // An answer that is there is the outcome, whatever else is known by now.
                biased;
                said = &mut answered => {
                    // Its sender is in the table until it is used, or until the waiter is dropped.
                    return said.map_err(|_| self.shed(ServerShed::Unanswered));
                }
                became = &mut handed, if running => match became {
                    Ok(Some(Durability::Now | Durability::After(_))) => running = false,
                    // A host that panicked has left nobody to say what it kept.
                    Ok(Some(Durability::NotDurable | Durability::Fenced { .. })) | Err(_) => {
                        return Err(self.shed(ServerShed::Durability));
                    }
                    Ok(None) => return Err(StatusCode::PAYLOAD_TOO_LARGE.into()),
                },
                _ = tokio::time::sleep_until(until) => {
                    return Err(self.shed(ServerShed::Unanswered));
                }
            }
        }
    }
}

/// The ids of a request: its envelope's, which orders by when it was drawn, and its own, which the
/// machine reads as `_event.invokeid` and which tells nothing. `None` when the operating system's
/// random source could not be read.
fn drawn() -> Option<([u8; 16], [u8; 16])> {
    let mut random = [[0u8; 16]; 2];
    for bytes in &mut random {
        draw(bytes).ok()?;
    }
    let [envelope, request] = random;
    Some((uuid_v7(unix_millis(), envelope), uuid_v4(request)))
}

/// The envelope of the request `request` of `peer`, whose data is `data`; `None` when no envelope
/// holds that much.
fn envelope(peer: &str, id: [u8; 16], request: [u8; 16], data: &str) -> Option<Vec<u8>> {
    let envelope = Envelope {
        id: (&id).into(),
        source: within(peer).ok()?,
        event_type: within(REQUEST_EVENT).ok()?,
        pattern: PatternKind::RpcRequest,
        datacontenttype: PayloadCodec::Json,
        data: within(data.as_bytes()).ok()?,
        invoke_id: Some((&request).into()),
        ..Envelope::new()
    };
    Some(envelope.encode_to_vec())
}

/// What a request says before its body, as the record holds it.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Head {
    method: String,
    path: Vec<String>,
    query: Vec<(String, String)>,
    if_match: Vec<String>,
    if_none_match: Vec<String>,
    media_type: Option<String>,
}

impl Head {
    /// The head of a request whose path below the binding's own is `segments`; the status it is
    /// refused by where the record has no room for a part of it, or a part is no text: `501` for a
    /// method, `414` for the target, `431` for a header, and `400` for what is no text or no value
    /// of its header.
    fn read(
        segments: &[&str],
        method: &Method,
        uri: &Uri,
        headers: &HeaderMap,
        bounds: &HttpRequestBounds,
    ) -> Result<Head, StatusCode> {
        if method.as_str().len() > bounds.method as usize {
            return Err(StatusCode::NOT_IMPLEMENTED);
        }
        if segments.len() > bounds.segments as usize {
            return Err(StatusCode::URI_TOO_LONG);
        }
        let mut path = Vec::with_capacity(segments.len());
        for segment in segments {
            path.push(part(segment, false, bounds.segment)?);
        }
        let mut query = Vec::new();
        let given = uri.query().unwrap_or_default().split('&');
        for parameter in given.filter(|parameter| !parameter.is_empty()) {
            if query.len() >= bounds.parameters as usize {
                return Err(StatusCode::URI_TOO_LONG);
            }
            let (name, value) = parameter.split_once('=').unwrap_or((parameter, ""));
            query.push((
                part(name, true, bounds.parameter_name)?,
                part(value, true, bounds.parameter)?,
            ));
        }
        Ok(Head {
            method: method.as_str().to_string(),
            path,
            query,
            if_match: tags(headers, &IF_MATCH, bounds)?,
            if_none_match: tags(headers, &IF_NONE_MATCH, bounds)?,
            media_type: media_type(headers, bounds.media_type)?,
        })
    }

    /// The data of the event the machine takes the request as (SCE_MESH.md §mesh-23.1), taken in at
    /// `at` with `body`.
    fn data(self, at: u64, body: &[u8], bounds: &HttpRequestBounds) -> String {
        let (body_read, nodes) = body_of(body, bounds);
        let texts = |texts: Vec<String>| Value::Array(texts.into_iter().map(Value::Text).collect());
        let query = self.query.into_iter().map(|(name, value)| {
            Value::Object(alloc::vec![
                ("name".to_string(), Value::Text(name)),
                ("value".to_string(), Value::Text(value)),
            ])
        });
        let members = [
            ("method", Value::Text(self.method)),
            ("path", texts(self.path)),
            ("query", Value::Array(query.collect())),
            ("if_match", texts(self.if_match)),
            ("if_none_match", texts(self.if_none_match)),
            (
                "media_type",
                self.media_type.map_or(Value::Null, Value::Text),
            ),
            ("at", Value::Number(at.to_string())),
            ("body_read", Value::Text(body_read.to_string())),
            ("body", json_nodes::to_data(nodes)),
        ];
        json::write(&Value::Object(
            members
                .into_iter()
                .map(|(name, value)| (name.to_string(), value))
                .collect(),
        ))
    }
}

/// The text `raw` of a target stands for, of at most `most` bytes.
fn part(raw: &str, form: bool, most: u32) -> Result<String, StatusCode> {
    let text = decoded(raw, form).ok_or(StatusCode::BAD_REQUEST)?;
    if text.len() > most as usize {
        return Err(StatusCode::URI_TOO_LONG);
    }
    Ok(text)
}

/// The values of the JSON text `body` holds, and how its reading ended, by the name
/// `sce:std/json/json_read.scxml` gives it. What a body that has none is answered is the document's.
fn body_of(body: &[u8], bounds: &HttpRequestBounds) -> (&'static str, Vec<Node>) {
    if body.is_empty() {
        return (READ_NONE, Vec::new());
    }
    let room = json_nodes::Bounds {
        nodes: bounds.body_nodes as usize,
        name: bounds.body_name as usize,
        text: bounds.body_text as usize,
    };
    let read = core::str::from_utf8(body)
        .map_err(|_| Unread::Malformed)
        .and_then(|text| json_nodes::read(text, &room));
    match read {
        Ok(nodes) => (READ_COMPLETE, nodes),
        Err(why) => (why.name(), Vec::new()),
    }
}

/// The segments of `path` below `base`, each as it is written; `None` for a path that is not under
/// it. Two spellings of one path are one (RFC 3986 section 6.2.2.2), so the segments of `base` are
/// compared with their percent-encoding read.
fn below<'a>(base: &str, path: &'a str) -> Option<Vec<&'a str>> {
    let given = path.strip_prefix('/')?;
    if base == "/" {
        // The shortest path a request can write is the base itself.
        return Some(if given.is_empty() {
            Vec::new()
        } else {
            given.split('/').collect()
        });
    }
    let mut segments = given.split('/');
    for wanted in base.strip_prefix('/')?.split('/') {
        if decoded(segments.next()?, false)? != wanted {
            return None;
        }
    }
    Some(segments.collect())
}

/// `raw` with each `%` and the two digits after it read as the byte they name (RFC 3986 section
/// 2.1), and each `+` as a space where `form` says that the text is a form's, as a query is.
/// `None` when a `%` has no two digits after it, or the bytes are no text of SCE: UTF-8 without
/// U+0000.
fn decoded(raw: &str, form: bool) -> Option<String> {
    let digit = |byte: u8| {
        char::from(byte)
            .to_digit(16)
            .and_then(|value| u8::try_from(value).ok())
    };
    let mut bytes = Vec::with_capacity(raw.len());
    let mut rest = raw.bytes();
    while let Some(byte) = rest.next() {
        bytes.push(match byte {
            b'%' => (digit(rest.next()?)? << 4) | digit(rest.next()?)?,
            b'+' if form => b' ',
            other => other,
        });
    }
    String::from_utf8(bytes)
        .ok()
        .filter(|text| !text.contains('\0'))
}

/// The entity tags of the conditional header `name`, as they stand in it, or the one text `*`; the
/// empty list where the request has no such header. A header that is neither is `400`: a
/// precondition nobody could read must not be taken for none.
fn tags(
    headers: &HeaderMap,
    name: &HeaderName,
    bounds: &HttpRequestBounds,
) -> Result<Vec<String>, StatusCode> {
    let mut given: Vec<&str> = Vec::new();
    let mut present = false;
    for line in headers.get_all(name) {
        present = true;
        let line = core::str::from_utf8(line.as_bytes()).map_err(|_| StatusCode::BAD_REQUEST)?;
        given.extend(tags_of(line).ok_or(StatusCode::BAD_REQUEST)?);
    }
    if (present && given.is_empty()) || (given.len() > 1 && given.contains(&"*")) {
        return Err(StatusCode::BAD_REQUEST);
    }
    let room = given.len() <= bounds.tags as usize
        && given.iter().all(|tag| tag.len() <= bounds.tag as usize);
    if !room {
        return Err(StatusCode::REQUEST_HEADER_FIELDS_TOO_LARGE);
    }
    Ok(given.into_iter().map(str::to_string).collect())
}

/// The members of `line`, a list of entity tags or `*` (RFC 9110 sections 5.6.1 and 13.1.1);
/// `None` when it is no such list.
fn tags_of(line: &str) -> Option<Vec<&str>> {
    let mut found = Vec::new();
    let mut rest = line;
    loop {
        rest = rest.trim_start_matches([' ', '\t', ',']);
        if rest.is_empty() {
            return Some(found);
        }
        let length = if rest.starts_with('*') {
            1
        } else {
            tag_length(rest)?
        };
        let (tag, after) = rest.split_at(length);
        found.push(tag);
        rest = after.trim_start_matches([' ', '\t']);
        if !rest.is_empty() && !rest.starts_with(',') {
            return None;
        }
    }
}

/// The bytes of the entity tag `text` begins with (RFC 9110 section 8.8.3): `W/` where it is weak,
/// and a text in quotation marks, which may hold a comma; `None` when it begins with none.
fn tag_length(text: &str) -> Option<usize> {
    let weak = if text.starts_with("W/") { 2 } else { 0 };
    let opaque = text[weak..].strip_prefix('"')?;
    let end = opaque.find('"')?;
    let written = opaque[..end].bytes().all(|b| b > b' ' && b != 0x7f);
    written.then_some(weak + end + 2)
}

/// The media type of the body a request says it has, in lower case and without its parameters.
fn media_type(headers: &HeaderMap, most: u32) -> Result<Option<String>, StatusCode> {
    let mut lines = headers.get_all(CONTENT_TYPE).iter();
    let Some(line) = lines.next() else {
        return Ok(None);
    };
    let given = line.to_str().map_err(|_| StatusCode::BAD_REQUEST)?;
    if lines.next().is_some() {
        return Err(StatusCode::BAD_REQUEST);
    }
    let name = given.split(';').next().unwrap_or_default().trim();
    if name.len() > most as usize {
        return Err(StatusCode::REQUEST_HEADER_FIELDS_TOO_LARGE);
    }
    Ok((!name.is_empty()).then(|| name.to_ascii_lowercase()))
}

#[cfg(test)]
mod tests {
    use super::*;

    use std::io::{Read, Write};
    use std::net::{SocketAddr, TcpStream};
    use std::sync::{Condvar, OnceLock};

    use sce_rust_metrics::{Gauge, Histogram};

    use crate::inbound::Delivery;
    use crate::peers::{EdgeRate, Instances, Peer};
    use crate::router::{PeerConfig, Responders};

    const ROOM: HttpRequestBounds = HttpRequestBounds {
        method: 7,
        segments: 3,
        segment: 12,
        parameters: 2,
        parameter_name: 10,
        parameter: 24,
        tags: 2,
        tag: 8,
        media_type: 24,
        body_nodes: 8,
        body_name: 8,
        body_text: 16,
    };

    /// The answer of a machine that says nothing but `status`.
    fn bare(status: u16) -> String {
        format!(
            r#"{{"status":{status},"entity_tag":null,"location":null,"media_type":null,"body":[]}}"#
        )
    }

    /// Two spellings of one path are one (RFC 3986 section 6.2.2.2), and a segment's own `/` ends
    /// none. Red if the base is compared as it is written, if a path beside it is taken for one
    /// below it, or if the shortest path of a machine at the root is one empty segment.
    #[test]
    fn a_path_is_read_below_the_base_in_any_spelling() {
        let v2 = |path| below("/scim/v2", path);
        assert_eq!(v2("/scim/v2/Users/a%2Fb"), Some(vec!["Users", "a%2Fb"]));
        assert_eq!(v2("/%73cim/v2/Users"), Some(vec!["Users"]));
        assert_eq!(v2("/scim/v2"), Some(vec![]));
        assert_eq!(v2("/scim/v2/"), Some(vec![""]));
        assert_eq!(v2("/scim/v2/Users/"), Some(vec!["Users", ""]));
        for beside in ["/scim/v20", "/scim", "/", "*", "", "/scim%2Fv2/Users"] {
            assert_eq!(v2(beside), None, "{beside}");
        }
        assert_eq!(below("/", "/"), Some(vec![]));
        assert_eq!(below("/", "/Users"), Some(vec!["Users"]));
    }

    /// Red if a percent-encoding is read twice or left standing, if a `+` of a path becomes a
    /// space, or if bytes that are no text of SCE reach the machine as one.
    #[test]
    fn a_text_of_the_target_is_read_once_and_only_where_it_is_one() {
        assert_eq!(decoded("a%2520b", false).as_deref(), Some("a%20b"));
        assert_eq!(decoded("a+b%2B", false).as_deref(), Some("a+b+"));
        assert_eq!(decoded("a+b%2B", true).as_deref(), Some("a b+"));
        assert_eq!(decoded("%ed%95%9C", false).as_deref(), Some("\u{d55c}"));
        for no_text in ["%", "%4", "%4g", "%+1", "%ff", "a%00b"] {
            assert_eq!(decoded(no_text, true), None, "{no_text}");
        }
    }

    /// RFC 9110 sections 5.6.1 and 8.8.3. Red if a comma within a tag ends it, or if a list that is
    /// none is read as the tags before its fault.
    #[test]
    fn an_entity_tag_is_read_as_it_stands() {
        assert_eq!(
            tags_of(r#" W/"7" ,, "a,b",W/"""#),
            Some(vec![r#"W/"7""#, r#""a,b""#, r#"W/"""#])
        );
        assert_eq!(tags_of("*"), Some(vec!["*"]));
        assert_eq!(tags_of(""), Some(vec![]));
        for none in [
            "7",
            r#""7"#,
            r#"w/"7""#,
            r#""7" "8""#,
            "**",
            r#""a b""#,
            "W/",
        ] {
            assert_eq!(tags_of(none), None, "{none}");
        }
    }

    /// The headers `lines` say.
    fn headers(lines: &[(HeaderName, &str)]) -> HeaderMap {
        let mut headers = HeaderMap::new();
        for (name, value) in lines {
            headers.append(
                name.clone(),
                HeaderValue::from_bytes(value.as_bytes()).expect("a value"),
            );
        }
        headers
    }

    /// The head of a `GET` of `target` at the root, with the headers `lines`.
    fn head_of(target: &str, lines: &[(HeaderName, &str)]) -> Result<Head, StatusCode> {
        let uri: Uri = target.parse().expect("a target");
        let segments = below("/", uri.path()).expect("a path at the root");
        Head::read(&segments, &Method::GET, &uri, &headers(lines), &ROOM)
    }

    /// The machine is told no value its record has no room for, and none cut to fit: each part
    /// is refused by the status of its own kind, and one that fills its room is taken. Red if a
    /// part past its bound is taken, or a precondition nobody could read is dropped, so that a
    /// request that asked for a condition is carried out without it.
    #[test]
    fn a_head_past_its_record_is_refused_by_the_part_at_fault() {
        let full = head_of(
            "/a/b/abcdefghij%6bl?abcdefghij=abcdefghijklmnopqrstuvwx&&b",
            &[
                (IF_MATCH, r#"W/"123", "a""#),
                (IF_NONE_MATCH, "*"),
                (CONTENT_TYPE, "Application/SCIM+json; charset=utf-8"),
            ],
        )
        .expect("a head that fills its record");
        assert_eq!(full.path, ["a", "b", "abcdefghijkl"]);
        assert_eq!(
            full.query,
            [
                (
                    "abcdefghij".to_string(),
                    "abcdefghijklmnopqrstuvwx".to_string()
                ),
                ("b".to_string(), String::new()),
            ]
        );
        assert_eq!(full.if_match, [r#"W/"123""#, r#""a""#]);
        assert_eq!(full.if_none_match, ["*"]);
        assert_eq!(full.media_type.as_deref(), Some("application/scim+json"));

        for target in [
            "/a/b/c/d",
            "/abcdefghijklm",
            "/?a=1&b=2&c=3",
            "/?abcdefghijk",
            "/?a=abcdefghijklmnopqrstuvwxy",
        ] {
            assert_eq!(
                head_of(target, &[]),
                Err(StatusCode::URI_TOO_LONG),
                "{target}"
            );
        }
        for target in ["/%zz", "/?a=%ff", "/?%00=a"] {
            assert_eq!(
                head_of(target, &[]),
                Err(StatusCode::BAD_REQUEST),
                "{target}"
            );
        }
        for (name, line) in [
            (IF_MATCH, r#""1","2","3""#),
            (IF_NONE_MATCH, r#""1234567""#),
            (CONTENT_TYPE, "application/abcdefghijklm"),
        ] {
            let refused = head_of("/", &[(name, line)]);
            assert_eq!(
                refused,
                Err(StatusCode::REQUEST_HEADER_FIELDS_TOO_LARGE),
                "{line}"
            );
        }
        for lines in [
            &[(IF_MATCH, "7")][..],
            &[(IF_MATCH, "")],
            &[(IF_NONE_MATCH, r#"*, "7""#)],
            &[(IF_MATCH, "\"\u{e9}\"x")],
            &[(CONTENT_TYPE, "a/b"), (CONTENT_TYPE, "a/c")],
            &[(CONTENT_TYPE, "a/\u{e9}")],
        ] {
            let refused = head_of("/", lines);
            assert_eq!(refused, Err(StatusCode::BAD_REQUEST), "{lines:?}");
        }
        let long = Method::from_bytes(b"PROPFIND").expect("a method");
        let refused = Head::read(&[], &long, &Uri::from_static("/"), &headers(&[]), &ROOM);
        assert_eq!(refused, Err(StatusCode::NOT_IMPLEMENTED));
    }

    /// The names and the forms are those the records of the library declare, an absent field
    /// written as `null` with its key (SCE_MESH.md section 23.1). Red if a field is renamed, left
    /// out where it is absent, or written in another form than the machine reads.
    #[test]
    fn a_request_is_the_record_the_library_names() {
        let head =
            head_of("/Users?filter=a+eq+%22b%22", &[(IF_MATCH, r#"W/"7""#)]).expect("a head");
        assert_eq!(
            head.data(1_700_000_000_123, br#"{"active":"False"}"#, &ROOM),
            concat!(
                r#"{"method":"GET","path":["Users"],"query":[{"name":"filter","value":"a eq \"b\""}],"#,
                r#""if_match":["W/\"7\""],"if_none_match":[],"media_type":null,"at":1700000000123,"#,
                r#""body_read":"complete","body":[{"path":[],"kind":"object","text":""},"#,
                r#"{"path":["active"],"kind":"text","text":"False"}]}"#
            )
        );
    }

    /// What a body that is no JSON the record holds is answered is the protocol's to say, so the
    /// machine is told how the reading ended. Red if the door refuses one by itself, or tells it as
    /// an empty body.
    #[test]
    fn a_body_that_has_no_values_is_told_by_why() {
        // Room for more values than a text may nest containers, so that one too deep is that alone.
        let room = HttpRequestBounds {
            body_nodes: 20,
            ..ROOM
        };
        let read = |body: &[u8]| {
            let (read, nodes) = body_of(body, &room);
            (read, nodes.len())
        };
        assert_eq!(read(b""), ("none", 0));
        assert_eq!(read(b"[1,2]"), ("complete", 3));
        assert_eq!(read(b"[1,2"), ("malformed", 0));
        assert_eq!(read(b"\"\xff\""), ("malformed", 0));
        let twenty_one = format!("[{}]", ["1"; 20].join(","));
        assert_eq!(read(twenty_one.as_bytes()), ("too_large", 0));
        assert_eq!(read(b"\"12345678901234567\""), ("too_large", 0));
        assert_eq!(read("[".repeat(17).as_bytes()), ("too_deep", 0));
    }

    /// Red if an answer no HTTP message can say is sent as another one: a status out of range, a
    /// tag that is none, a header line in a value, a body where the status has none or no type.
    #[test]
    fn an_answer_no_message_can_say_is_none() {
        let said = Answer::read(
            r#"{"status":201,"entity_tag":"W/\"1\"","location":"https://a.example/b","media_type":"a/b","body":[{"path":[],"kind":"object","text":""}]}"#,
        )
        .expect("an answer");
        assert_eq!(said.status, StatusCode::CREATED);
        assert_eq!(said.body.as_deref(), Some("{}"));
        assert_eq!(said.headers.len(), 3);
        assert_eq!(Answer::read(&bare(204)).expect("an answer").body, None);
        for (data, why) in [
            (bare(199), "status"),
            (bare(600), "status"),
            (bare(200).replace("200", "\"200\""), "status"),
            (bare(200).replacen("null", "\"7\"", 1), "entity_tag"),
            (
                bare(200).replace(r#""location":null"#, r#""location":"a\r\nb: c""#),
                "location",
            ),
            (
                bare(200).replace(r#""location":null"#, r#""location":"""#),
                "location",
            ),
            (
                bare(200).replace(r#""media_type":null"#, r#""media_type":1"#),
                "media_type",
            ),
            (bare(200).replace(r#""location":null,"#, ""), "location"),
            (bare(200).replace("[]", "{}"), "body"),
            (
                bare(200).replace("[]", r#"[{"path":["a"],"kind":"text","text":""}]"#),
                "body",
            ),
            (
                bare(200).replace("[]", r#"[{"path":[],"kind":"json_null","text":""}]"#),
                "media type",
            ),
            (
                bare(204).replace("[]", r#"[{"path":[],"kind":"json_null","text":""}]"#),
                "204",
            ),
            ("{".to_string(), "no JSON"),
        ] {
            let refused = Answer::read(&data).expect_err(&data);
            assert!(refused.contains(why), "{data}: {refused}");
        }
    }

    /// Red if one of two tokens is not taken, if a token no request can carry is held as one, or if
    /// a log that prints the tokens tells anything of them.
    #[test]
    fn each_of_the_tokens_is_taken_and_none_is_printed() {
        let tokens = Tokens::new(["old", "new"]).expect("two tokens");
        assert!(tokens.takes("old") && tokens.takes("new"));
        assert!(!tokens.takes("") && !tokens.takes("ol") && !tokens.takes("newer"));
        assert_eq!(format!("{tokens:?}"), "Tokens(2)");
        assert!(Tokens::new([]).is_none());
        for no_token in ["", "a b", "a\n", "\u{e9}"] {
            assert!(Tokens::new(["old", no_token]).is_none(), "{no_token:?}");
        }
    }

    const MACHINE: Machine = Machine {
        name: "provisioning",
        dedup_window: 8,
        gap_timeout_ms: 50,
        peers: &[Peer {
            name: "requester",
            config: PeerConfig {
                transport: "http_api",
                buffer: None,
                retry: None,
                stamp_sequence: false,
                delivery: Delivery {
                    dedup: false,
                    ordered: false,
                },
                responders: Responders::Named(&["requester"]),
                deadline_ms: None,
                reply_events: &[ANSWER_EVENT],
                causal: None,
            },
            link: PeerLink::HttpApi {
                listen: "0.0.0.0:8443",
                path: "/scim/v2",
                max_body_bytes: 4096,
                answer_ms: 2500,
                rate: EdgeRates::NONE,
                trusted_proxies: &["10.0.0.0/8"],
                request: ROOM,
            },
        }],
        open_peers: &[],
        instances: Instances::One,
        sessions: None,
    };

    /// Red if a key of the binding is left at the server's own default.
    #[test]
    fn a_door_is_what_its_binding_declares() {
        let door = DoorSettings::on(&MACHINE, "0.0.0.0:8443").expect("a door");
        assert_eq!(
            door,
            DoorSettings {
                max_body_bytes: 4096,
                answer_within: Duration::from_millis(2500),
                rates: EdgeRates::NONE,
                trusted_proxies: vec![Cidr::parse("10.0.0.0/8").expect("a block")],
                ..DoorSettings::new("requester", "/scim/v2", ROOM)
            }
        );
        assert_eq!(DoorSettings::on(&MACHINE, "0.0.0.0:443"), None);
    }

    /// What a door reported.
    #[derive(Default)]
    struct Reported(Mutex<Vec<Counter>>);

    impl Metrics for Reported {
        fn count(&self, counter: Counter, _: u64) {
            self.0.lock().expect("what was reported").push(counter);
        }

        fn adjust(&self, _: Gauge, _: i64) {}

        fn observe(&self, _: Histogram, _: f64) {}
    }

    /// A request as the machine took it: its id and its data.
    type Took = ([u8; 16], String);

    /// What the machine of a test does with a request.
    type Doing = Box<dyn Fn(&Behaving, Took) -> Durability + Send + Sync>;

    /// The machine behind a door of a test, which does as it is told.
    struct Behaving {
        doing: Doing,
        answers: OnceLock<Answers>,
        took: Mutex<Vec<Took>>,
        came: Condvar,
        failed: Mutex<Vec<Failed>>,
    }

    impl Behaving {
        fn new(doing: impl Fn(&Behaving, Took) -> Durability + Send + Sync + 'static) -> Arc<Self> {
            Arc::new(Behaving {
                doing: Box::new(doing),
                answers: OnceLock::new(),
                took: Mutex::default(),
                came: Condvar::new(),
                failed: Mutex::default(),
            })
        }

        /// Answer the request `id` with `data`.
        fn say(&self, id: [u8; 16], data: &str) -> Result<(), TransportFailure> {
            let mut answers = self.answers.get().expect("the door's transport").clone();
            answers.transmit("requester", &reply(id, data))
        }

        /// Wait until the machine took `count` requests, and answer with them.
        fn wait_for(&self, count: usize) -> Vec<Took> {
            let took = self.took.lock().expect("what was taken");
            let (took, waited) = self
                .came
                .wait_timeout_while(took, Duration::from_secs(30), |took| took.len() < count)
                .expect("what was taken");
            assert!(!waited.timed_out(), "{} of {count} came", took.len());
            took.clone()
        }
    }

    impl ApiHost for Arc<Behaving> {
        fn deliver(&self, request: Vec<u8>) -> Durability {
            let envelope = Envelope::decode(&mut SceCursor::new(&request)).expect("an envelope");
            assert_eq!(envelope.source.to_string(), "requester");
            assert_eq!(envelope.event_type.to_string(), REQUEST_EVENT);
            assert_eq!(envelope.pattern, PatternKind::RpcRequest);
            assert_eq!(
                <[u8; 16]>::from(envelope.id)[6] >> 4,
                7,
                "its envelope's id orders"
            );
            let id: [u8; 16] = envelope.invoke_id.expect("a request's id").into();
            assert_eq!(id[6] >> 4, 4, "its own id tells nothing");
            let took = (id, payload_text(&envelope).expect("JSON"));
            self.took.lock().expect("what was taken").push(took.clone());
            self.came.notify_all();
            (self.doing)(self, took)
        }

        fn failed(&self, failed: Failed) {
            self.failed.lock().expect("what failed").push(failed);
        }
    }

    /// The envelope of the machine's answer `data` to the request `id`.
    fn reply(id: [u8; 16], data: &str) -> Vec<u8> {
        Envelope {
            id: (&[9u8; 16]).into(),
            source: within("provisioning").expect("a name"),
            event_type: within(ANSWER_EVENT).expect("a name"),
            pattern: PatternKind::RpcReply,
            datacontenttype: PayloadCodec::Json,
            data: within(data.as_bytes()).expect("data"),
            invoke_id: Some((&id).into()),
            ..Envelope::new()
        }
        .encode_to_vec()
    }

    /// A door of a test on a loopback port.
    struct Open {
        runtime: tokio::runtime::Runtime,
        door: Door,
        address: SocketAddr,
        reported: Arc<Reported>,
    }

    /// The settings of a test's door: `/v2`, and every request answered within 30 s.
    fn settings() -> DoorSettings {
        DoorSettings {
            answer_within: Duration::from_secs(30),
            max_body_bytes: 64,
            ..DoorSettings::new("requester", "/v2", ROOM)
        }
    }

    /// A door with `settings` before `machine`, which takes the tokens `old` and `new`.
    fn open(settings: DoorSettings, machine: &Arc<Behaving>) -> Open {
        let reported = Arc::new(Reported::default());
        let door = Door::observed(
            settings,
            Tokens::new(["old", "new"]).expect("two tokens"),
            Arc::clone(machine),
            Arc::clone(&reported) as Arc<dyn Metrics>,
        );
        assert!(machine.answers.set(door.transport()).is_ok());
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .build()
            .expect("a runtime");
        let listener = runtime
            .block_on(TcpListener::bind("127.0.0.1:0"))
            .expect("a loopback port");
        let address = listener.local_addr().expect("its address");
        runtime.spawn({
            let door = door.clone();
            async move {
                let _ = door.serve(listener, None).await;
            }
        });
        Open {
            runtime,
            door,
            address,
            reported,
        }
    }

    /// A connection to `address` that waits at most 30 s for what it reads.
    fn connected(address: SocketAddr) -> TcpStream {
        let stream = TcpStream::connect(address).expect("a connection");
        stream
            .set_read_timeout(Some(Duration::from_secs(30)))
            .expect("a bound on the wait");
        stream
    }

    /// The whole response to `request`, over a connection of its own.
    fn asked(address: SocketAddr, request: &str) -> String {
        let mut stream = connected(address);
        stream.write_all(request.as_bytes()).expect("the request");
        let mut response = String::new();
        stream.read_to_string(&mut response).expect("the response");
        response
    }

    /// A request of `line` with a token, the headers `headers` (each with its line's end) and
    /// `body`, whose connection closes after it.
    fn request(line: &str, headers: &str, body: &str) -> String {
        format!(
            "{line} HTTP/1.1\r\nHost: a.example\r\nConnection: close\r\nAuthorization: Bearer new\r\n\
             Content-Length: {}\r\n{headers}\r\n{body}",
            body.len()
        )
    }

    /// The status of `response`.
    fn status(response: &str) -> u16 {
        let line = response.split("\r\n").next().unwrap_or_default();
        let code = line.split(' ').nth(1).unwrap_or_default();
        code.parse()
            .unwrap_or_else(|_| panic!("no status: {response:?}"))
    }

    /// The value of the header `name` of `response`.
    fn header<'a>(response: &'a str, name: &str) -> Option<&'a str> {
        let head = response.split("\r\n\r\n").next()?;
        head.split("\r\n").skip(1).find_map(|line| {
            let (given, value) = line.split_once(':')?;
            given.eq_ignore_ascii_case(name).then(|| value.trim())
        })
    }

    impl Open {
        /// What the door reported, sheds and failed authentications beside its answers.
        fn reported(&self) -> Vec<Counter> {
            core::mem::take(&mut *self.reported.0.lock().expect("what was reported"))
        }
    }

    /// The report of an answer of `status` given by `answered_by`.
    fn answered(answered_by: AnsweredBy, status: u16) -> Counter {
        Counter::ServerRequests {
            answered_by,
            status: RequestStatus::of(status),
        }
    }

    /// SCE_MESH.md section 23.1: the client is answered what the machine said, by the id of its
    /// own request. Red if a field of the answer is lost, or the machine is told another request
    /// than the client made.
    #[test]
    fn a_client_is_answered_what_the_machine_says() {
        let machine = Behaving::new(|machine, (id, _)| {
            let said = machine.say(
                id,
                r#"{"status":201,"entity_tag":"W/\"1\"","location":"https://a.example/v2/Users/7","media_type":"application/scim+json","body":[{"path":[],"kind":"object","text":""},{"path":["id"],"kind":"text","text":"7"}]}"#,
            );
            assert_eq!(said, Ok(()));
            Durability::Now
        });
        let open = open(settings(), &machine);
        let response = asked(
            open.address,
            &request("POST /v2/Users", "Content-Type: a/b\r\n", r#"{"a":1}"#),
        );
        assert_eq!(status(&response), 201);
        assert_eq!(header(&response, "etag"), Some(r#"W/"1""#));
        let location = header(&response, "location");
        assert_eq!(location, Some("https://a.example/v2/Users/7"));
        let media_type = header(&response, "content-type");
        assert_eq!(media_type, Some("application/scim+json"));
        assert!(response.ends_with("\r\n\r\n{\"id\":\"7\"}"), "{response}");
        assert_eq!(open.reported(), [answered(AnsweredBy::Machine, 201)]);
        let took = machine.wait_for(1);
        assert!(
            took[0]
                .1
                .starts_with(r#"{"method":"POST","path":["Users"],"query":[],"#),
            "{took:?}"
        );
    }

    /// RFC 9110 section 9.3.2: a `HEAD` is answered how long the body is, and no body. Red if the
    /// body is sent, which a client reads as the start of its next response.
    #[test]
    fn a_head_is_answered_how_long_the_body_is() {
        let machine = Behaving::new(|machine, (id, _)| {
            let answer = bare(200)
                .replace("[]", r#"[{"path":[],"kind":"text","text":"long"}]"#)
                .replace(r#""media_type":null"#, r#""media_type":"a/b""#);
            assert_eq!(machine.say(id, &answer), Ok(()));
            Durability::Now
        });
        let open = open(settings(), &machine);
        let response = asked(open.address, &request("HEAD /v2", "", ""));
        assert_eq!(status(&response), 200);
        assert_eq!(header(&response, "content-length"), Some("6"));
        assert!(response.ends_with("\r\n\r\n"), "{response}");
    }

    /// SCE_MESH.md section 23.4: the refusals no document can judge, each with an empty body and
    /// before the machine is told. A request without a token learns nothing of what the machine's
    /// record holds. Red if one of them reaches the machine, or is told by another status.
    #[test]
    fn what_no_document_can_judge_is_refused_before_the_machine_is_told() {
        let machine = Behaving::new(|_, took| panic!("the machine was told {took:?}"));
        let open = open(
            DoorSettings {
                body_timeout: Duration::from_millis(50),
                ..settings()
            },
            &machine,
        );
        let ask = |line: &str| request(line, "", "");
        let without =
            |line: &str, token: &str| ask(line).replace("Authorization: Bearer new\r\n", token);
        for (request, refused) in [
            (without("GET /v2/%zz", ""), 401),
            (without("GET /v2/a", "Authorization: Bearer newer\r\n"), 401),
            (without("GET /v2/a", "Authorization: Basic new\r\n"), 401),
            (without("GET /v3/a", ""), 404),
            (ask("GET /v3/a"), 404),
            (ask("OPTIONS *"), 404),
            (ask("GET /v2/%zz"), 400),
            (request("GET /v2/a", "If-Match: 7\r\n", ""), 400),
            (ask("GET /v2/a/b/c/d"), 414),
            (ask("PROPFIND /v2/a"), 501),
            (request("GET /v2/a", "If-Match: \"1234567\"\r\n", ""), 431),
            (
                ask("PUT /v2/a").replace("Content-Length: 0", "Content-Length: 65"),
                413,
            ),
            (
                ask("PUT /v2/a").replace("Content-Length: 0", "Transfer-Encoding: chunked")
                    + "41\r\n"
                    + &"1".repeat(65)
                    + "\r\n",
                413,
            ),
            (
                ask("PUT /v2/a").replace("Content-Length: 0", "Content-Length: 5"),
                408,
            ),
        ] {
            let response = asked(open.address, &request);
            assert_eq!(status(&response), refused, "{request}");
            assert_eq!(header(&response, "content-length"), Some("0"), "{request}");
            let challenge = (refused == 401).then_some("Bearer");
            assert_eq!(
                header(&response, "www-authenticate"),
                challenge,
                "{request}"
            );
            let mut expected = vec![answered(AnsweredBy::Server, refused)];
            if refused == 401 {
                let authenticator = AuthenticatorKind::Bearer;
                expected.insert(0, Counter::AuthenticationFailures { authenticator });
            }
            assert_eq!(open.reported(), expected, "{request}");
        }
        assert!(machine.failed.lock().expect("what failed").is_empty());
    }

    /// One request each `interval_ms`.
    fn one_each(interval_ms: u64) -> Option<EdgeRate> {
        Some(EdgeRate {
            interval_ms,
            burst: 1,
        })
    }

    /// docs/adr/0109, D2: past the rate of its address a client is told to wait, and past the
    /// rate of failed authentications even a good token is not looked at. Red if a guesser may
    /// guess on, or a `429` says no wait.
    #[test]
    fn a_rate_that_is_passed_is_told_with_the_wait() {
        let answer = |machine: &Behaving, (id, _): Took| {
            assert_eq!(machine.say(id, &bare(204)), Ok(()));
            Durability::Now
        };
        let limited = |rates: EdgeRates| {
            open(
                DoorSettings {
                    rates,
                    ..settings()
                },
                &Behaving::new(answer),
            )
        };

        let addressed = limited(EdgeRates {
            address: one_each(3_600_000),
            ..EdgeRates::NONE
        });
        let good = request("GET /v2/a", "", "");
        assert_eq!(status(&asked(addressed.address, &good)), 204);
        let refused = asked(addressed.address, &good);
        assert_eq!(status(&refused), 429);
        let wait: u64 = header(&refused, "retry-after")
            .and_then(|wait| wait.parse().ok())
            .expect("a wait in seconds");
        assert!((3_000..=3_600).contains(&wait), "{wait}");
        assert_eq!(
            addressed.reported(),
            [
                answered(AnsweredBy::Machine, 204),
                Counter::ServerSheds {
                    reason: ServerShed::Rate
                },
                answered(AnsweredBy::Server, 429),
            ]
        );

        let guessed = limited(EdgeRates {
            failed_auth: one_each(3_600_000),
            ..EdgeRates::NONE
        });
        assert_eq!(status(&asked(guessed.address, &good)), 204);
        let bad = good.replace("Bearer new", "Bearer guess");
        assert_eq!(status(&asked(guessed.address, &bad)), 401);
        assert_eq!(status(&asked(guessed.address, &good)), 429);
    }

    /// Each request is given its own answer, however the machine orders them, and one past
    /// `max_requests` is shed while they wait. Red if an answer goes to the request that came
    /// last, or a third request waits with the two.
    #[test]
    fn requests_that_wait_together_are_each_given_their_own_answer() {
        let machine = Behaving::new(|_, _| Durability::Now);
        let open = open(
            DoorSettings {
                max_requests: 2,
                ..settings()
            },
            &machine,
        );
        let address = open.address;
        let clients: Vec<_> = ["a", "b"]
            .into_iter()
            .map(|name| {
                std::thread::spawn(move || {
                    let line = format!("GET /v2/{name}");
                    (name, asked(address, &request(&line, "", "")))
                })
            })
            .collect();
        let took = machine.wait_for(2);
        let shed = asked(address, &request("GET /v2/c", "", ""));
        assert_eq!(status(&shed), 503);
        assert_eq!(header(&shed, "retry-after"), Some("1"));
        for (id, data) in took.iter().rev() {
            let name = if data.contains(r#""path":["a"]"#) {
                "a"
            } else {
                "b"
            };
            let answer =
                bare(200).replace(r#""location":null"#, &format!(r#""location":"/{name}""#));
            assert_eq!(machine.say(*id, &answer), Ok(()));
            // It was answered: a second answer has nobody to go to.
            assert_eq!(machine.say(*id, &bare(500)), Ok(()));
        }
        for client in clients {
            let (name, response) = client.join().expect("a client");
            assert_eq!(status(&response), 200);
            let own = format!("/{name}");
            assert_eq!(header(&response, "location"), Some(own.as_str()));
        }
        assert!(open.reported().contains(&Counter::ServerSheds {
            reason: ServerShed::Concurrency
        }));
    }

    /// A `503` says that the outcome is not known, and why the door waits no longer is told apart:
    /// a request that was not kept ends the wait at once, and one the machine said nothing to ends
    /// at `answer_ms`. Red if a client waits out `answer_ms` for an answer that cannot come, or is
    /// told anything but `503`.
    #[test]
    fn a_request_without_an_answer_is_503() {
        for (within, became, reason) in [
            (30_000, Some(Durability::NotDurable), ServerShed::Durability),
            (
                30_000,
                Some(Durability::Fenced { current: 2 }),
                ServerShed::Durability,
            ),
            // A machine that panicked.
            (30_000, None, ServerShed::Durability),
            (50, Some(Durability::Now), ServerShed::Unanswered),
            (50, Some(Durability::After(1)), ServerShed::Unanswered),
        ] {
            let machine = Behaving::new(move |_, _| became.expect("the machine lives"));
            let open = open(
                DoorSettings {
                    answer_within: Duration::from_millis(within),
                    ..settings()
                },
                &machine,
            );
            let started = std::time::Instant::now();
            let response = asked(open.address, &request("GET /v2/a", "", ""));
            assert_eq!(status(&response), 503, "{became:?}");
            assert_eq!(header(&response, "retry-after"), Some("1"));
            assert!(started.elapsed() < Duration::from_secs(20), "{became:?}");
            assert_eq!(
                open.reported(),
                [
                    Counter::ServerSheds { reason },
                    answered(AnsweredBy::Server, 503)
                ]
            );
            let (id, _) = machine.wait_for(1)[0].clone();
            assert_eq!(machine.say(id, &bare(200)), Ok(()), "nobody waits for it");
        }
    }

    /// Whoever runs the server is told of a request that failed on its side, and the machine of an
    /// answer that was not sent. Red if a bound the deployment reached is known to the client
    /// alone, or an answer no message can say is sent as another.
    #[test]
    fn a_failure_of_the_servers_side_is_told_to_its_host() {
        let machine = Behaving::new(|machine, (id, data)| {
            let code = if data.contains("full") { 507 } else { 99 };
            assert_eq!(machine.say(id, &bare(code)).is_ok(), code == 507);
            Durability::Now
        });
        let open = open(settings(), &machine);
        let full = asked(open.address, &request("POST /v2/full", "", ""));
        assert_eq!(status(&full), 507);
        let unsayable = asked(open.address, &request("GET /v2/a", "", ""));
        assert_eq!(status(&unsayable), 500);
        assert_eq!(header(&unsayable, "content-length"), Some("0"));
        assert_eq!(
            *machine.failed.lock().expect("what failed"),
            [
                Failed::Answered { status: 507 },
                Failed::Unsayable {
                    reason: "its status is none of 200 to 599".to_string()
                },
            ]
        );
        assert_eq!(
            open.reported(),
            [
                answered(AnsweredBy::Machine, 507),
                answered(AnsweredBy::Server, 500)
            ]
        );
    }

    /// docs/adr/0248, D5: the pool answers a request no session can take, now or later, in the
    /// session's place, with a status and no data. Red if that is read as an answer of the machine's
    /// that says no response, so that whoever runs the server reads of a missing JSON text in place
    /// of the pool's reason, or if the pool is told that its answer went nowhere.
    #[test]
    fn a_request_no_session_can_take_is_500_and_the_host_reads_why() {
        let machine = Behaving::new(|machine, (id, _)| {
            let mut answers = machine.answers.get().expect("the door's transport").clone();
            let refused = Envelope {
                id: (&[9u8; 16]).into(),
                source: within("provisioning").expect("a name"),
                event_type: within(ANSWER_EVENT).expect("a name"),
                pattern: PatternKind::RpcReply,
                datacontenttype: PayloadCodec::None,
                invoke_id: Some((&id).into()),
                rpc_status: Some(RpcStatus::InternalError),
                rpc_error_message: Some(within("the checkpoint cannot be read").expect("words")),
                ..Envelope::new()
            };
            assert_eq!(
                answers.transmit("requester", &refused.encode_to_vec()),
                Ok(())
            );
            Durability::Now
        });
        let open = open(settings(), &machine);
        let response = asked(open.address, &request("GET /v2/a", "", ""));
        assert_eq!(status(&response), 500);
        assert_eq!(header(&response, "content-length"), Some("0"));
        assert_eq!(
            *machine.failed.lock().expect("what failed"),
            [Failed::Refused {
                reason: "the checkpoint cannot be read".to_string()
            }]
        );
        assert_eq!(open.reported(), [answered(AnsweredBy::Server, 500)]);
    }

    /// The client is no peer to send to: it is given the answer to its request. Red if the
    /// machine is not told that a send to it went nowhere.
    #[test]
    fn a_client_is_sent_nothing_but_its_answer() {
        let mut answers = Answers {
            waiting: Arc::default(),
        };
        let said = |envelope: Envelope<'_>| envelope.encode_to_vec();
        let told = Envelope {
            id: (&[9u8; 16]).into(),
            source: within("provisioning").expect("a name"),
            event_type: within("note").expect("a name"),
            pattern: PatternKind::FireForget,
            ..Envelope::new()
        };
        for bytes in [said(told), vec![0xff]] {
            let failure = answers
                .transmit("requester", &bytes)
                .expect_err("a refusal");
            assert!(!failure.retryable && failure.queue_full.is_none());
            assert!(failure.message.expect("why").contains("requester"));
        }
        assert!(answers.transmit_to("requester", "a", &[]).is_err());
        assert_eq!(
            answers.transmit("requester", &reply([1; 16], &bare(200))),
            Ok(())
        );
    }

    /// Read from `stream` to the end of a response without a body.
    fn bodiless(stream: &mut TcpStream) -> String {
        let mut response = Vec::new();
        let mut byte = [0u8; 1];
        while !response.ends_with(b"\r\n\r\n") {
            stream.read_exact(&mut byte).expect("a response");
            response.extend(byte);
        }
        String::from_utf8(response).expect("text")
    }

    /// docs/adr/0109, D10: a stop ends what comes and not what is there. Red if a door that stops
    /// takes a request in, or gives one it took up.
    #[test]
    fn a_door_that_stops_answers_what_it_took_in() {
        let machine = Behaving::new(|machine, (id, data)| {
            if data.contains("quick") {
                assert_eq!(machine.say(id, &bare(204)), Ok(()));
            }
            Durability::Now
        });
        let open = open(settings(), &machine);
        assert!(open.door.health().ready());
        let quick = request("GET /v2/quick", "", "").replace("Connection: close\r\n", "");
        let mut kept = connected(open.address);
        kept.write_all(quick.as_bytes()).expect("a request");
        assert_eq!(status(&bodiless(&mut kept)), 204);

        let address = open.address;
        let slow = std::thread::spawn(move || asked(address, &request("GET /v2/slow", "", "")));
        let (id, _) = machine.wait_for(2)[1].clone();
        assert!(!open.runtime.block_on(open.door.stop(Duration::ZERO)));
        let health = open.door.health();
        assert!(!health.accepting && health.stopping);

        kept.write_all(quick.as_bytes()).expect("a request");
        let refused = bodiless(&mut kept);
        assert_eq!(status(&refused), 503);
        assert_eq!(header(&refused, "retry-after"), Some("1"));

        assert_eq!(machine.say(id, &bare(204)), Ok(()));
        assert_eq!(status(&slow.join().expect("a client")), 204);
        assert!(open
            .runtime
            .block_on(open.door.stop(Duration::from_secs(30))));
        assert!(open.door.health().stopped());
        assert_eq!(machine.wait_for(2).len(), 2, "nothing more was taken in");
    }
}
