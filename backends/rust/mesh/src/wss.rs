// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The WebSocket binding (SCE_MESH.md §mesh-18): the socket plumbing between
//! a WebSocket and the router core, and nothing else.
//!
//! A link — one connection to one peer — runs as a task. It hands the host
//! [`LinkEvent`]s: the peer became ready, arrived bytes, was lost, and each
//! envelope still queued when it was. The host feeds them to its
//! [`Endpoint`](crate::endpoint::Endpoint) with [`deliver`], on the thread that steps the engine, so
//! every decision stays in the core. The core's sends reach a link through
//! [`WssTransport`], which only queues bytes for that link's writer.
//!
//! The server accepts on any stream the host hands it — a TCP stream, or one
//! its TLS acceptor already wrapped — and the client dials a `ws://` or
//! `wss://` URL, with rustls for the latter, on the configuration the host
//! made with [`crate::tls::client_config`]: the provider and the authorities it
//! chose. Both ends are tokio-tungstenite, the Rust row of the implementations
//! table (§mesh-18.4).

use alloc::string::{String, ToString};
use alloc::sync::Arc;
use alloc::vec::Vec;
use std::collections::HashMap;
use std::sync::Mutex;
use std::time::Duration;

use futures_util::{SinkExt, StreamExt};
use tokio::io::{AsyncRead, AsyncWrite};
use tokio::sync::mpsc;
use tokio::time::Instant;
use tokio_tungstenite::tungstenite::handshake::server::{ErrorResponse, Request, Response};
use tokio_tungstenite::tungstenite::http;
use tokio_tungstenite::tungstenite::protocol::frame::coding::CloseCode;
use tokio_tungstenite::tungstenite::protocol::{CloseFrame, WebSocketConfig};
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::WebSocketStream;

use crate::endpoint::{Sending, Transport, TransportFailure};
use crate::frame::{self, LinkVersion};
use crate::outbound::Attempts;

/// The path segment before the version and the client's name (§mesh-18.1).
pub const PATH_ROOT: &str = "/sce-mesh/";

/// The path a client opens, before its own machine name (§mesh-18.1): version `framed` of the
/// binding (`sce:std/mesh/link_version`), each message a link frame (§mesh-18.2). A server
/// accepts it and `/sce-mesh/1/`, version `bare`, whose messages are envelopes as they are.
pub const PATH_PREFIX: &str = "/sce-mesh/2/";

/// The keepalive interval when the deployment sets none (§mesh-18.3).
pub const DEFAULT_KEEPALIVE: Duration = Duration::from_secs(30);

pub use crate::link::{deliver, is_path_segment, LinkEvent};

/// Why a link could not be opened.
#[derive(Debug)]
pub enum WssError {
    /// A machine name is not a path segment as it stands (§mesh-18.1).
    NotAPathSegment(String),
    /// The token is not a value an HTTP header can carry.
    BadToken,
    /// The WebSocket handshake failed.
    Handshake(tokio_tungstenite::tungstenite::Error),
}

type LinkId = u64;

/// The core's side of every link: bytes queued for the peer they name.
#[derive(Clone, Default)]
pub struct WssTransport {
    links: Arc<Mutex<Links>>,
}

#[derive(Default)]
struct Links {
    next_id: LinkId,
    writers: HashMap<String, Writer>,
}

/// One open link's writer: its id, the version of the binding it speaks, and what queues for it.
struct Writer {
    id: LinkId,
    version: LinkVersion,
    queue: mpsc::UnboundedSender<Outgoing>,
}

/// A message queued for a link: what goes on the wire, and the envelope the host is told back
/// when the link closes before writing it, with the attempts made to send it before this one
/// (SCE_MESH.md section 16.7 row 3). An answer to one member of a causal group is told back as
/// nothing: it is never sent again nor raised, since the member's next vector asks again
/// (docs/adr/0085, section 3.4).
struct Outgoing {
    message: Vec<u8>,
    unsent: Option<Vec<u8>>,
    attempts: Attempts,
}

/// What the host is told of a queued message when the link to `peer` closed before writing it:
/// its envelope `unsent`, with the `attempts` it was queued with, or nothing for an answer to
/// one member.
fn told_back(peer: &str, unsent: Option<Vec<u8>>, attempts: Attempts) -> Option<LinkEvent> {
    unsent.map(|envelope| LinkEvent::Unsent(peer.to_string(), envelope, attempts))
}

impl WssTransport {
    pub fn new() -> Self {
        Self::default()
    }

    fn open(
        &self,
        peer: &str,
        version: LinkVersion,
    ) -> (LinkId, mpsc::UnboundedReceiver<Outgoing>) {
        let (queue, rx) = mpsc::unbounded_channel();
        let mut links = self
            .links
            .lock()
            .expect("the link table is never left mid-update");
        links.next_id += 1;
        let id = links.next_id;
        // A newer link to the same peer replaces the older one: the older
        // one's writer stops receiving, and it is about to close.
        links
            .writers
            .insert(peer.to_string(), Writer { id, version, queue });
        (id, rx)
    }

    fn close(&self, peer: &str, id: LinkId) {
        let mut links = self
            .links
            .lock()
            .expect("the link table is never left mid-update");
        if links
            .writers
            .get(peer)
            .is_some_and(|writer| writer.id == id)
        {
            links.writers.remove(peer);
        }
    }

    /// Queue `envelope` for the link to `peer`, written as that link's version writes it
    /// (§mesh-18.2): under `bare` as it is, under `framed` in a link frame for `member` alone or,
    /// when it is `None`, for every other member of the group the node at the other end
    /// realises. A link of `bare` has no place for a member, and is refused one. `attempts` are
    /// the attempts made to send it before this one, told back with it when the link closes
    /// before writing it.
    fn queue(
        &self,
        peer: &str,
        member: Option<&str>,
        envelope: &[u8],
        attempts: Attempts,
    ) -> Result<(), TransportFailure> {
        let links = self
            .links
            .lock()
            .expect("the link table is never left mid-update");
        let Some(writer) = links.writers.get(peer) else {
            return Err(TransportFailure {
                retryable: true,
                message: Some(alloc::format!("no link to {peer}")),
                queue_full: None,
            });
        };
        let message = match (writer.version, member) {
            (LinkVersion::Bare, None) => envelope.to_vec(),
            (LinkVersion::Bare, Some(_)) => {
                return Err(TransportFailure {
                    retryable: false,
                    message: Some(alloc::format!(
                        "the link to {peer} speaks version {} of the binding, whose messages \
                         name no member",
                        LinkVersion::Bare.to_underlying()
                    )),
                    queue_full: None,
                })
            }
            (LinkVersion::Framed, member) => {
                frame::frame(envelope, member).map_err(|_| TransportFailure {
                    retryable: false,
                    message: Some(alloc::format!(
                        "the envelope to {peer} is larger than a link frame holds"
                    )),
                    queue_full: None,
                })?
            }
        };
        let outgoing = Outgoing {
            message,
            unsent: member.is_none().then(|| envelope.to_vec()),
            attempts,
        };
        writer.queue.send(outgoing).map_err(|_| TransportFailure {
            retryable: true,
            message: Some(alloc::format!("the link to {peer} closed")),
            queue_full: None,
        })
    }
}

impl Transport for WssTransport {
    fn transmit(&mut self, peer: &str, bytes: &[u8]) -> Result<(), TransportFailure> {
        self.queue(peer, None, bytes, Attempts::default())
    }

    /// Queued with its attempts, which the link tells back with it when it closes before writing
    /// it (§mesh-18.3), so that the endpoint counts on from them.
    fn transmit_attempt(
        &mut self,
        peer: &str,
        sending: Sending<'_>,
    ) -> Result<(), TransportFailure> {
        self.queue(peer, None, sending.bytes, sending.attempts)
    }

    /// The answer to a causal vector, to the one member `member` of the group `peer` is
    /// (docs/adr/0085, section 3.4): on the link to `peer`, the group's relay, which every member
    /// dialled by the group's name, in a link frame that names the member (§mesh-18.2). The relay
    /// forwards it over that member's link alone, and the member reads it under the group's name.
    fn transmit_to(
        &mut self,
        peer: &str,
        member: &str,
        bytes: &[u8],
    ) -> Result<(), TransportFailure> {
        self.queue(peer, Some(member), bytes, Attempts::default())
    }
}

/// Serve one connection the host accepted: read the version and the client's
/// name from the upgrade path, answer 404 for a version this does not speak
/// (`bare` and `framed` it does) or a name `is_bound` refuses (§mesh-18.1),
/// and run the link until it ends.
pub async fn accept<S>(
    stream: S,
    is_bound: impl Fn(&str) -> bool,
    transport: WssTransport,
    events: mpsc::UnboundedSender<LinkEvent>,
    keepalive: Duration,
) -> Result<(), WssError>
where
    S: AsyncRead + AsyncWrite + Unpin,
{
    accept_authenticated(
        stream,
        |name, _token| is_bound(name),
        transport,
        events,
        keepalive,
    )
    .await
}

/// [`accept`] for a host that knows who may be on the other end of a link: `admit` is given the
/// name the client wrote in the path and the bearer token it sent (the `Authorization` header,
/// without `Bearer `), and a link is run only when it says yes.
///
/// The name in the path is the client's own word, so a name table (`is_bound`) lets in anyone
/// who knows a machine's name. Who a link is belongs to the host that accepted it (the token it
/// issued after its own login, the certificate it verified), and `admit` is where it says so.
/// What a link may then deliver is [`Endpoint::forbid_events_from`](crate::endpoint::Endpoint::forbid_events_from), and what the members' hosts
/// hold to is `sce-rust-trust`.
pub async fn accept_authenticated<S>(
    stream: S,
    admit: impl Fn(&str, Option<&str>) -> bool,
    transport: WssTransport,
    events: mpsc::UnboundedSender<LinkEvent>,
    keepalive: Duration,
) -> Result<(), WssError>
where
    S: AsyncRead + AsyncWrite + Unpin,
{
    accept_authenticated_with(
        stream,
        admit,
        transport,
        events,
        keepalive,
        LinkConfig::default(),
    )
    .await
}

/// [`accept_authenticated`] with the sizes a link may use ([`LinkConfig`]): for a host that holds
/// many links at once and chooses what each costs it.
pub async fn accept_authenticated_with<S>(
    stream: S,
    admit: impl Fn(&str, Option<&str>) -> bool,
    transport: WssTransport,
    events: mpsc::UnboundedSender<LinkEvent>,
    keepalive: Duration,
    config: LinkConfig,
) -> Result<(), WssError>
where
    S: AsyncRead + AsyncWrite + Unpin,
{
    let mut peer = None;
    let ws = tokio_tungstenite::accept_hdr_async_with_config(
        stream,
        route_upgrade(&admit, &mut peer),
        Some(config.websocket()),
    )
    .await
    .map_err(WssError::Handshake)?;
    let (peer, version) =
        peer.expect("an upgrade completes only after the callback named the peer");
    run(peer, version, ws, transport, events, keepalive).await;
    Ok(())
}

/// What a link may use. A field left `None` is the WebSocket library's own default, which is made
/// for a connection or two and is large for a host that holds thousands: its read buffer is 128 KiB
/// and its write buffer 128 KiB, for each link, whatever the link carries. An envelope is at most
/// `max_message` bytes (a larger one closes the link), so a link needs no read buffer larger than
/// the envelopes it is sent.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct LinkConfig {
    /// The size the link reads in, in bytes.
    pub read_buffer: Option<usize>,
    /// The size the link's writes are gathered to before they go out, in bytes.
    pub write_buffer: Option<usize>,
    /// The largest message the link takes, in bytes.
    pub max_message: Option<usize>,
}

impl LinkConfig {
    fn websocket(&self) -> WebSocketConfig {
        let mut config = WebSocketConfig::default();
        if let Some(size) = self.read_buffer {
            config = config.read_buffer_size(size);
        }
        if let Some(size) = self.write_buffer {
            config = config.write_buffer_size(size);
        }
        if let Some(size) = self.max_message {
            config = config
                .max_message_size(Some(size))
                .max_frame_size(Some(size));
        }
        config
    }
}

/// The upgrade's verdict (§mesh-18.1): the client named in the path, with the
/// version of the binding the path names, when it is a version this speaks and
/// a client `admit` accepts with the token it sent, is written to `peer`;
/// anything else is 404, so that a name that is bound and one that is not
/// cannot be told apart by asking, and a client of a version this does not
/// speak is refused rather than misread.
///
/// The callback's error is `ErrorResponse` because tungstenite's `Callback`
/// contract says so; its size is the library's, not this crate's to box.
#[allow(clippy::result_large_err)]
fn route_upgrade<'a>(
    admit: &'a impl Fn(&str, Option<&str>) -> bool,
    peer: &'a mut Option<(String, LinkVersion)>,
) -> impl FnOnce(&Request, Response) -> Result<Response, ErrorResponse> + 'a {
    move |request: &Request, response: Response| {
        let token = request
            .headers()
            .get(http::header::AUTHORIZATION)
            .and_then(|value| value.to_str().ok())
            .and_then(|value| value.strip_prefix("Bearer "));
        let named = request
            .uri()
            .path()
            .strip_prefix(PATH_ROOT)
            .and_then(|rest| rest.split_once('/'))
            .and_then(|(version, name)| frame::version_of(version).map(|version| (version, name)));
        match named {
            Some((version, name)) if is_path_segment(name) && admit(name, token) => {
                *peer = Some((name.to_string(), version));
                Ok(response)
            }
            _ => Err(not_found()),
        }
    }
}

/// Dial the server machine `server` at `base` (a `ws://` or `wss://` URL,
/// before the binding's path) as `own`, and run the link until it ends. A
/// `wss://` dial runs TLS on `tls`, the configuration the host made with
/// [`crate::tls::client_config`] and keeps for every dial, so that a dial again
/// resumes the session of the last; a `ws://` dial passes it unused. A client
/// reconnects by calling this again, on its own backoff (§mesh-18.3).
pub async fn connect(
    base: &str,
    own: &str,
    server: &str,
    tls: Arc<crate::tls::ClientConfig>,
    transport: WssTransport,
    events: mpsc::UnboundedSender<LinkEvent>,
    keepalive: Duration,
) -> Result<(), WssError> {
    connect_authenticated(base, own, server, None, tls, transport, events, keepalive).await
}

/// [`connect`] with the bearer token the server's host issued, sent as the `Authorization`
/// header of the upgrade ([`accept_authenticated`] reads it).
// What a dial names (the server, the client's name, its token and TLS) and what its link runs
// with (the core's transport, the host's events, the keepalive) are each the caller's; a struct
// of them would be one more type a host fills for a call it makes in one place.
#[allow(clippy::too_many_arguments)]
pub async fn connect_authenticated(
    base: &str,
    own: &str,
    server: &str,
    token: Option<&str>,
    tls: Arc<crate::tls::ClientConfig>,
    transport: WssTransport,
    events: mpsc::UnboundedSender<LinkEvent>,
    keepalive: Duration,
) -> Result<(), WssError> {
    use tokio_tungstenite::tungstenite::client::IntoClientRequest;

    if !is_path_segment(own) {
        return Err(WssError::NotAPathSegment(own.to_string()));
    }
    let url = alloc::format!("{}{PATH_PREFIX}{own}", base.trim_end_matches('/'));
    let mut request = url.into_client_request().map_err(WssError::Handshake)?;
    if let Some(token) = token {
        let value = http::HeaderValue::from_str(&alloc::format!("Bearer {token}"))
            .map_err(|_| WssError::BadToken)?;
        request
            .headers_mut()
            .insert(http::header::AUTHORIZATION, value);
    }
    // The TLS a `wss://` dial runs on is the host's configuration, never left to the process's
    // default; a `ws://` dial passes it unused.
    let (ws, _) = tokio_tungstenite::connect_async_tls_with_config(
        request,
        None,
        false,
        Some(tokio_tungstenite::Connector::Rustls(tls)),
    )
    .await
    .map_err(WssError::Handshake)?;
    run(
        server.to_string(),
        LinkVersion::Framed,
        ws,
        transport,
        events,
        keepalive,
    )
    .await;
    Ok(())
}

fn not_found() -> ErrorResponse {
    let mut response = http::Response::new(Some("no such Mesh binding".to_string()));
    *response.status_mut() = http::StatusCode::NOT_FOUND;
    response
}

/// One ready link of `version`, until it closes, fails, or stops answering pings.
async fn run<S>(
    peer: String,
    version: LinkVersion,
    ws: WebSocketStream<S>,
    transport: WssTransport,
    events: mpsc::UnboundedSender<LinkEvent>,
    keepalive: Duration,
) where
    S: AsyncRead + AsyncWrite + Unpin,
{
    let (id, mut outgoing) = transport.open(&peer, version);
    let (mut sink, mut stream) = ws.split();
    let _ = events.send(LinkEvent::Ready(peer.clone()));

    let mut ticker = tokio::time::interval(keepalive);
    ticker.reset();
    let mut awaiting_pong: Option<Instant> = None;
    let reason = loop {
        tokio::select! {
            queued = outgoing.recv() => {
                let Some(Outgoing { message, unsent, attempts }) = queued else {
                    break "the link was replaced by a newer one".to_string();
                };
                if let Err(error) = sink.send(Message::Binary(message.into())).await {
                    if let Some(event) = told_back(&peer, unsent, attempts) {
                        let _ = events.send(event);
                    }
                    break alloc::format!("write failed: {error}");
                }
            }
            message = stream.next() => match message {
                Some(Ok(Message::Binary(bytes))) => {
                    let _ = events.send(frame::arrived(&peer, version, bytes.to_vec()));
                }
                // §mesh-18.2: text is not an envelope.
                Some(Ok(Message::Text(_))) => {
                    let _ = sink
                        .send(Message::Close(Some(CloseFrame {
                            code: CloseCode::Unsupported,
                            reason: "an envelope is a binary message".into(),
                        })))
                        .await;
                    break "the peer sent a text message".to_string();
                }
                Some(Ok(Message::Pong(_))) => awaiting_pong = None,
                // A ping is answered by the WebSocket layer itself.
                Some(Ok(Message::Ping(_) | Message::Frame(_))) => {}
                Some(Ok(Message::Close(_))) | None => break "the peer closed the link".to_string(),
                Some(Err(error)) => break alloc::format!("read failed: {error}"),
            },
            _ = ticker.tick() => {
                if awaiting_pong.is_some_and(|since| since.elapsed() >= keepalive) {
                    break "no pong within the keepalive interval".to_string();
                }
                if sink.send(Message::Ping(Vec::new().into())).await.is_err() {
                    break "a ping could not be written".to_string();
                }
                awaiting_pong.get_or_insert_with(Instant::now);
            }
        }
    };

    transport.close(&peer, id);
    outgoing.close();
    while let Ok(Outgoing {
        unsent, attempts, ..
    }) = outgoing.try_recv()
    {
        if let Some(event) = told_back(&peer, unsent, attempts) {
            let _ = events.send(event);
        }
    }
    let _ = events.send(LinkEvent::Lost(peer, reason));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::endpoint::{Endpoint, Environment};
    use crate::inbound::Delivery;
    use crate::outbound::RetryPolicy;
    use crate::router::{PeerConfig, Responders, Router};
    use sce_rust_runtime::HostSendRequest;
    use tokio::net::TcpListener;

    /// A client's TLS believing the public certificate authorities, on the default provider.
    fn public_tls() -> Arc<crate::tls::ClientConfig> {
        crate::tls::client_config(&crate::tls::Roots::Public, sce_rust_tls::default_provider())
            .unwrap()
    }

    /// A clock that counts, and ids that count.
    #[derive(Default)]
    struct Counting {
        now: i64,
        ids: u8,
    }

    impl Environment for Counting {
        fn now_ms(&mut self) -> i64 {
            self.now += 1;
            self.now
        }
        fn now_unix_ms(&mut self) -> u64 {
            self.now as u64
        }
        fn envelope_id(&mut self) -> [u8; 16] {
            self.ids += 1;
            [self.ids; 16]
        }
        fn jitter_draw(&mut self) -> i64 {
            0
        }
    }

    /// The events `endpoint` queued, which in these tests are all it queued.
    fn raised(
        endpoint: &mut Endpoint<WssTransport, Counting>,
    ) -> Vec<crate::endpoint::EngineEvent> {
        endpoint
            .take_calls()
            .into_iter()
            .map(|call| match call {
                crate::endpoint::EngineCall::Raise(event) => event,
                other => panic!("expected only events, got {other:?}"),
            })
            .collect()
    }

    fn endpoint(
        machine: &str,
        peer: &'static str,
        transport: WssTransport,
    ) -> Endpoint<WssTransport, Counting> {
        retrying(machine, peer, transport, None)
    }

    /// [`endpoint`], with the binding's retry policy `retry`.
    fn retrying(
        machine: &str,
        peer: &'static str,
        transport: WssTransport,
        retry: Option<RetryPolicy>,
    ) -> Endpoint<WssTransport, Counting> {
        let mut router = Router::new(machine, 8, 50).unwrap();
        router.add_peer(
            peer,
            PeerConfig {
                transport: "wss",
                buffer: Some(crate::outbound::OutboundBuffer {
                    max_pending: 8,
                    max_age_ms: 0,
                }),
                retry,
                stamp_sequence: false,
                delivery: Delivery {
                    dedup: true,
                    ordered: false,
                },
                // A generated peer table holds this as a `const`; a test
                // names its peer at run time, so the one-element set is leaked.
                responders: Responders::Named(Box::leak(Box::new([peer]))),
                deadline_ms: None,
                reply_events: &[],
                causal: None,
            },
        );
        Endpoint::new(router, transport, Counting::default())
    }

    fn send(event: &str) -> HostSendRequest {
        HostSendRequest {
            processor_type: crate::endpoint::MESH_PROCESSOR_TYPE.to_string(),
            event_name: event.to_string(),
            target: "#server".to_string(),
            send_id: "s-1".to_string(),
            event_data: r#"{"v":1}"#.to_string(),
            ..HostSendRequest::default()
        }
    }

    async fn next(events: &mut mpsc::UnboundedReceiver<LinkEvent>) -> LinkEvent {
        tokio::time::timeout(Duration::from_secs(5), events.recv())
            .await
            .expect("a link event within five seconds")
            .expect("the link task holds the channel open")
    }

    /// docs/adr/0085, section 3.4: an answer to one member of a group leaves on the link to the
    /// group's relay in a link frame that names the member, never on a link to the member, which
    /// the member reads as its binding to this machine; and it is never told back unsent. Red if
    /// the frame names no member (the relay would send the answer to the whole group), or the
    /// answer goes on the member's link.
    #[test]
    fn an_answer_to_one_member_leaves_for_the_relay_in_a_frame_naming_it() {
        let mut transport = WssTransport::new();
        let (_, mut member) = transport.open("bob", LinkVersion::Framed);
        let failure = transport
            .transmit_to("people", "bob", b"answer")
            .expect_err("no link to the group");
        assert!(failure.retryable);

        let (_, mut group) = transport.open("people", LinkVersion::Framed);
        transport
            .transmit_to("people", "bob", b"answer")
            .expect("the group's link takes it");
        let queued = group.try_recv().expect("queued for the relay");
        assert_eq!(
            frame::unframe(&queued.message),
            Ok(frame::Unframed {
                member: Some("bob"),
                envelope: b"answer",
            })
        );
        assert_eq!(queued.unsent, None, "an answer is not told back");
        assert!(
            member.try_recv().is_err(),
            "nothing went to the member's link"
        );

        transport.transmit("people", b"change").unwrap();
        let queued = group.try_recv().expect("queued for the relay");
        assert_eq!(
            frame::unframe(&queued.message),
            Ok(frame::Unframed {
                member: None,
                envelope: b"change",
            })
        );
        assert_eq!(queued.unsent, Some(b"change".to_vec()));
    }

    /// What the endpoint queued for `link` next, ticking it until a retry it waits out is made.
    fn next_queued(
        endpoint: &mut Endpoint<WssTransport, Counting>,
        link: &mut mpsc::UnboundedReceiver<Outgoing>,
    ) -> Outgoing {
        for _ in 0..1_000 {
            if let Ok(queued) = link.try_recv() {
                return queued;
            }
            endpoint.tick();
        }
        panic!("nothing was queued for the link");
    }

    /// SCE_MESH.md section 16.7 row 3 on links that close before writing what was queued
    /// (§mesh-18.3): each envelope is told back with the attempts the endpoint queued it with,
    /// the endpoint counts the failure on from them, and a send every link closes on is given up
    /// after the policy's last retry, three attempts made, and is not queued again. Red if a link
    /// tells an envelope back as one never tried: the send then goes again at the first backoff
    /// for as long as links close on it, and the row is never raised.
    #[test]
    fn a_send_every_link_closes_on_runs_out_of_its_retries() {
        let transport = WssTransport::new();
        let policy = RetryPolicy {
            max_retries: 2,
            initial_backoff_ms: 10,
            backoff_multiplier: 1.0,
            max_backoff_ms: 10,
            jitter_pct: 0,
        };
        let mut client = retrying("client", "server", transport.clone(), Some(policy));
        let (_, mut link) = transport.open("server", LinkVersion::Framed);
        deliver(&mut client, LinkEvent::Ready("server".to_string()));
        client.send(&send("go"));
        for attempt in 0..3_u32 {
            let Outgoing {
                unsent, attempts, ..
            } = next_queued(&mut client, &mut link);
            assert_eq!(attempts.made(), attempt, "the attempts made before it");
            let told = told_back("server", unsent, attempts).expect("the envelope is told back");
            deliver(&mut client, told);
        }
        for _ in 0..1_000 {
            client.tick();
        }
        assert!(
            link.try_recv().is_err(),
            "queued again after it was given up"
        );
        let events = raised(&mut client);
        let [event] = events.as_slice() else {
            panic!("expected one row, got {events:?}");
        };
        assert!(
            event
                .metadata
                .data
                .contains(r#""reason":"deliveryExhausted""#)
                && event.metadata.data.contains(r#""attempts":3"#),
            "{}",
            event.metadata.data
        );
    }

    /// §mesh-18.2: a link of version `bare` carries each envelope as it is and has no place for a
    /// member, so an answer to one member is refused on it rather than sent where a relay would
    /// forward it to every member. Red if the bare link is given the answer.
    #[test]
    fn a_link_of_version_one_carries_bare_envelopes_and_refuses_an_answer() {
        let mut transport = WssTransport::new();
        let (_, mut old) = transport.open("people", LinkVersion::Bare);
        let refused = transport
            .transmit_to("people", "bob", b"answer")
            .expect_err("no place for the member");
        assert!(!refused.retryable);
        assert!(old.try_recv().is_err(), "nothing was queued");
        transport.transmit("people", b"change").unwrap();
        assert_eq!(
            old.try_recv().map(|queued| queued.message).ok(),
            Some(b"change".to_vec())
        );
    }

    /// The link a client of this crate dials for `name`, to the relay of the group `people` at
    /// `base`, and the events it tells.
    fn dial_people(
        base: &str,
        name: &'static str,
    ) -> (WssTransport, mpsc::UnboundedReceiver<LinkEvent>) {
        let transport = WssTransport::new();
        let (tx, events) = mpsc::unbounded_channel();
        let dialing = transport.clone();
        let base = base.to_string();
        tokio::spawn(async move {
            let _ = connect(
                &base,
                name,
                "people",
                public_tls(),
                dialing,
                tx,
                DEFAULT_KEEPALIVE,
            )
            .await;
        });
        (transport, events)
    }

    /// docs/adr/0085, section 3.4, over real sockets: three members dial the group's relay, which
    /// forwards between them ([`crate::relay::GroupRelay`]). An answer one member sends another
    /// reaches that member's link alone, under the group's name, and a change for the group
    /// reaches every other member. Red if the client's frame names no member or the relay sends
    /// the answer to the group (carol would be sent it).
    #[tokio::test]
    async fn an_answer_reaches_one_member_through_the_relay() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = alloc::format!("ws://{}", listener.local_addr().unwrap());
        let relay = Arc::new(Mutex::new(crate::relay::GroupRelay::new()));
        let relay_transport = WssTransport::new();
        let (relay_tx, mut relay_events) = mpsc::unbounded_channel();
        tokio::spawn({
            let transport = relay_transport.clone();
            async move {
                while let Ok((stream, _)) = listener.accept().await {
                    let (transport, tx) = (transport.clone(), relay_tx.clone());
                    tokio::spawn(async move {
                        let _ = accept(
                            stream,
                            |name| ["alice", "bob", "carol"].contains(&name),
                            transport,
                            tx,
                            DEFAULT_KEEPALIVE,
                        )
                        .await;
                    });
                }
            }
        });
        tokio::spawn({
            let relay = Arc::clone(&relay);
            let mut transport = relay_transport;
            async move {
                while let Some(event) = relay_events.recv().await {
                    relay
                        .lock()
                        .expect("the relay is never left mid-update")
                        .take(event, &mut transport);
                }
            }
        });

        let (mut alice, mut alice_events) = dial_people(&base, "alice");
        let (_bob, mut bob_events) = dial_people(&base, "bob");
        let (mut carol, mut carol_events) = dial_people(&base, "carol");
        for events in [&mut alice_events, &mut bob_events, &mut carol_events] {
            assert_eq!(next(events).await, LinkEvent::Ready("people".to_string()));
        }
        let deadline = Instant::now() + Duration::from_secs(5);
        loop {
            let joined = relay
                .lock()
                .expect("the relay is never left mid-update")
                .members()
                .count();
            if joined == 3 {
                break;
            }
            assert!(Instant::now() < deadline, "the relay saw every member join");
            tokio::time::sleep(Duration::from_millis(10)).await;
        }

        alice.transmit_to("people", "bob", b"answer").unwrap();
        assert_eq!(
            next(&mut bob_events).await,
            LinkEvent::Received("people".to_string(), b"answer".to_vec())
        );
        assert!(
            tokio::time::timeout(Duration::from_millis(200), carol_events.recv())
                .await
                .is_err(),
            "carol was sent nothing"
        );

        carol.transmit("people", b"change").unwrap();
        for events in [&mut alice_events, &mut bob_events] {
            assert_eq!(
                next(events).await,
                LinkEvent::Received("people".to_string(), b"change".to_vec())
            );
        }
    }

    /// §mesh-18.1: a server serves a client of version `bare` as before, its messages envelopes
    /// as they are, and refuses at the upgrade a version it does not speak. Red if the server
    /// reads a bare envelope as a frame, or accepts a path of another version.
    #[tokio::test]
    async fn a_server_serves_version_one_as_it_was_and_refuses_a_version_it_does_not_speak() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let transport = WssTransport::new();
        let (server_tx, mut server_events) = mpsc::unbounded_channel();
        tokio::spawn({
            let transport = transport.clone();
            async move {
                while let Ok((stream, _)) = listener.accept().await {
                    let (transport, tx) = (transport.clone(), server_tx.clone());
                    tokio::spawn(async move {
                        let _ = accept(
                            stream,
                            |name| name == "client",
                            transport,
                            tx,
                            DEFAULT_KEEPALIVE,
                        )
                        .await;
                    });
                }
            }
        });

        let refused =
            tokio_tungstenite::connect_async(alloc::format!("ws://{address}/sce-mesh/3/client"))
                .await;
        let Err(tokio_tungstenite::tungstenite::Error::Http(response)) = refused else {
            panic!("expected an HTTP refusal of version 3");
        };
        assert_eq!(response.status(), http::StatusCode::NOT_FOUND);

        let (mut old, _) =
            tokio_tungstenite::connect_async(alloc::format!("ws://{address}/sce-mesh/1/client"))
                .await
                .expect("version 1 is served");
        assert_eq!(
            next(&mut server_events).await,
            LinkEvent::Ready("client".to_string())
        );
        old.send(Message::Binary(b"bare".to_vec().into()))
            .await
            .unwrap();
        assert_eq!(
            next(&mut server_events).await,
            LinkEvent::Received("client".to_string(), b"bare".to_vec())
        );
        let mut writer = transport.clone();
        writer.transmit("client", b"back").unwrap();
        let Some(Ok(Message::Binary(back))) = old.next().await else {
            panic!("the server's envelope, as it is");
        };
        assert_eq!(back.to_vec(), b"back".to_vec());
    }

    #[tokio::test]
    async fn a_send_crosses_a_real_socket_to_the_peers_engine() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = alloc::format!("ws://{}", listener.local_addr().unwrap());

        let server_transport = WssTransport::new();
        let (server_tx, mut server_events) = mpsc::unbounded_channel();
        let accepting = server_transport.clone();
        tokio::spawn(async move {
            let (stream, _) = listener.accept().await.unwrap();
            let _ = accept(
                stream,
                |name| name == "client",
                accepting,
                server_tx,
                DEFAULT_KEEPALIVE,
            )
            .await;
        });

        let client_transport = WssTransport::new();
        let (client_tx, mut client_events) = mpsc::unbounded_channel();
        let dialing = client_transport.clone();
        let dial_base = base.clone();
        tokio::spawn(async move {
            let _ = connect(
                &dial_base,
                "client",
                "server",
                public_tls(),
                dialing,
                client_tx,
                DEFAULT_KEEPALIVE,
            )
            .await;
        });

        let mut client = endpoint("client", "server", client_transport);
        let mut server = endpoint("server", "client", server_transport);
        assert_eq!(
            next(&mut client_events).await,
            LinkEvent::Ready("server".to_string())
        );
        assert_eq!(
            next(&mut server_events).await,
            LinkEvent::Ready("client".to_string())
        );
        deliver(&mut client, LinkEvent::Ready("server".to_string()));
        deliver(&mut server, LinkEvent::Ready("client".to_string()));

        client.send(&send("go"));
        let received = next(&mut server_events).await;
        assert!(matches!(&received, LinkEvent::Received(peer, _) if peer == "client"));
        deliver(&mut server, received);

        let events = raised(&mut server);
        let [event] = events.as_slice() else {
            panic!("expected one event, got {events:?}");
        };
        assert_eq!(event.name, "go");
        assert_eq!(event.metadata.data, r#"{"v":1}"#);
        assert_eq!(event.metadata.origin_address(), "mesh://client");
        assert_eq!(event.metadata.send_id, "s-1");
        assert!(client.take_host_errors().is_empty());
    }

    #[tokio::test]
    async fn a_name_the_server_has_no_binding_for_is_refused_at_the_upgrade() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = alloc::format!("ws://{}", listener.local_addr().unwrap());
        let (server_tx, _server_events) = mpsc::unbounded_channel();
        tokio::spawn(async move {
            let (stream, _) = listener.accept().await.unwrap();
            let _ = accept(
                stream,
                |name| name == "client",
                WssTransport::new(),
                server_tx,
                DEFAULT_KEEPALIVE,
            )
            .await;
        });
        let (client_tx, _client_events) = mpsc::unbounded_channel();
        let refused = connect(
            &base,
            "stranger",
            "server",
            public_tls(),
            WssTransport::new(),
            client_tx,
            DEFAULT_KEEPALIVE,
        )
        .await;
        let Err(WssError::Handshake(tokio_tungstenite::tungstenite::Error::Http(response))) =
            refused
        else {
            panic!("expected an HTTP refusal, got {refused:?}");
        };
        assert_eq!(response.status(), http::StatusCode::NOT_FOUND);
    }

    /// A client that knows a machine's name is not that machine: a host that authenticates its
    /// links is told the token the client sent, and a link without the right one is refused at the
    /// upgrade as a name nobody bound is.
    #[tokio::test]
    async fn a_link_is_run_only_for_the_token_the_host_admits() {
        for (token, admitted) in [
            (Some("secret"), true),
            (Some("guess"), false),
            (None, false),
        ] {
            let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
            let base = alloc::format!("ws://{}", listener.local_addr().unwrap());
            let (server_tx, mut server_events) = mpsc::unbounded_channel();
            tokio::spawn(async move {
                let (stream, _) = listener.accept().await.unwrap();
                let _ = accept_authenticated(
                    stream,
                    |name, token| name == "client" && token == Some("secret"),
                    WssTransport::new(),
                    server_tx,
                    DEFAULT_KEEPALIVE,
                )
                .await;
            });
            let (client_tx, _client_events) = mpsc::unbounded_channel();
            let dialing = async move {
                connect_authenticated(
                    &base,
                    "client",
                    "server",
                    token,
                    public_tls(),
                    WssTransport::new(),
                    client_tx,
                    DEFAULT_KEEPALIVE,
                )
                .await
            };
            if admitted {
                let link = tokio::spawn(dialing);
                assert_eq!(
                    next(&mut server_events).await,
                    LinkEvent::Ready("client".to_string())
                );
                link.abort();
            } else {
                let Err(WssError::Handshake(tokio_tungstenite::tungstenite::Error::Http(response))) =
                    dialing.await
                else {
                    panic!("expected an HTTP refusal for {token:?}");
                };
                assert_eq!(response.status(), http::StatusCode::NOT_FOUND);
            }
        }
    }

    #[tokio::test]
    async fn a_token_a_header_cannot_carry_is_refused_before_dialing() {
        let (tx, _events) = mpsc::unbounded_channel();
        let refused = connect_authenticated(
            "ws://127.0.0.1:1",
            "client",
            "server",
            Some("line\nbreak"),
            public_tls(),
            WssTransport::new(),
            tx,
            DEFAULT_KEEPALIVE,
        )
        .await;
        assert!(matches!(refused, Err(WssError::BadToken)), "{refused:?}");
    }

    #[tokio::test]
    async fn a_closed_link_ends_readiness_and_the_core_raises_row_one() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = alloc::format!("ws://{}", listener.local_addr().unwrap());
        let (server_tx, mut server_events) = mpsc::unbounded_channel();
        let server = tokio::spawn(async move {
            let (stream, _) = listener.accept().await.unwrap();
            let _ = accept(
                stream,
                |_| true,
                WssTransport::new(),
                server_tx,
                DEFAULT_KEEPALIVE,
            )
            .await;
        });
        let client_transport = WssTransport::new();
        let (client_tx, mut client_events) = mpsc::unbounded_channel();
        let dialing = client_transport.clone();
        tokio::spawn(async move {
            let _ = connect(
                &base,
                "client",
                "server",
                public_tls(),
                dialing,
                client_tx,
                DEFAULT_KEEPALIVE,
            )
            .await;
        });
        let mut client = endpoint("client", "server", client_transport);
        deliver(&mut client, next(&mut client_events).await);
        assert_eq!(
            next(&mut server_events).await,
            LinkEvent::Ready("client".to_string())
        );

        // The server side goes away; its socket closes with it.
        server.abort();
        let lost = next(&mut client_events).await;
        assert!(
            matches!(&lost, LinkEvent::Lost(peer, _) if peer == "server"),
            "{lost:?}"
        );
        deliver(&mut client, lost);

        let events = raised(&mut client);
        let [event] = events.as_slice() else {
            panic!("expected one row, got {events:?}");
        };
        assert_eq!(event.name, "error.communication");
        assert_eq!(
            event.metadata.data,
            r#"{"errorName":"communication","reason":"transportUnavailable","target":"server","transport":"wss"}"#
        );
    }

    /// A `wss://` dial runs TLS on the configuration the host passed, here believing the public
    /// certificate authorities: a server presenting a certificate none of them issued is refused in
    /// the TLS handshake, as the dial's error and not a panic of the library.
    #[tokio::test]
    async fn a_wss_dial_refuses_a_certificate_no_public_authority_issued() {
        let issued =
            rcgen::generate_simple_self_signed(alloc::vec!["127.0.0.1".to_string()]).unwrap();
        let tls = crate::tls::server_config(
            alloc::vec![issued.cert.der().to_vec()],
            issued.key_pair.serialize_der(),
            sce_rust_tls::default_provider(),
        )
        .unwrap();
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = alloc::format!("wss://{}", listener.local_addr().unwrap());
        tokio::spawn(async move {
            let (stream, _) = listener.accept().await.unwrap();
            let _ = tokio_rustls::TlsAcceptor::from(tls).accept(stream).await;
        });
        let (client_tx, _client_events) = mpsc::unbounded_channel();
        let refused = connect(
            &base,
            "client",
            "server",
            public_tls(),
            WssTransport::new(),
            client_tx,
            DEFAULT_KEEPALIVE,
        )
        .await;
        let Err(WssError::Handshake(tokio_tungstenite::tungstenite::Error::Io(error))) = refused
        else {
            panic!("expected the TLS handshake to fail, got {refused:?}");
        };
        let why = error
            .get_ref()
            .and_then(|inner| inner.downcast_ref::<rustls::Error>());
        assert_eq!(
            why,
            Some(&rustls::Error::InvalidCertificate(
                rustls::CertificateError::UnknownIssuer
            )),
            "{error}"
        );
    }

    #[test]
    fn a_machine_name_is_a_path_segment_as_it_stands() {
        for good in ["client", "hmi_2", "a.b", "x-y", "t~"] {
            assert!(is_path_segment(good), "{good}");
        }
        for bad in ["", "a/b", "a b", "é", "a%2F", "a?b"] {
            assert!(!is_path_segment(bad), "{bad}");
        }
    }
}
