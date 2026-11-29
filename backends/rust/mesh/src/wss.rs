// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The WebSocket binding (SCE_MESH.md §mesh-18): the socket plumbing between
//! a WebSocket and the router core, and nothing else.
//!
//! A link — one connection to one peer — runs as a task. It hands the host
//! [`LinkEvent`]s: the peer became ready, arrived bytes, was lost, and each
//! envelope still queued when it was. The host feeds them to its
//! [`Endpoint`] with [`deliver`], on the thread that steps the engine, so
//! every decision stays in the core. The core's sends reach a link through
//! [`WssTransport`], which only queues bytes for that link's writer.
//!
//! The server accepts on any stream the host hands it — a TCP stream, or one
//! its TLS acceptor already wrapped — and the client dials a `ws://` or
//! `wss://` URL, with rustls for the latter, configured by [`crate::tls`]:
//! `ring`'s cryptography, believing the public certificate authorities. Both
//! ends are tokio-tungstenite, the Rust row of the implementations table
//! (§mesh-18.4).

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

use crate::endpoint::{Transport, TransportFailure};

/// The path a client opens, before its own machine name (§mesh-18.1).
pub const PATH_PREFIX: &str = "/sce-mesh/1/";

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
    writers: HashMap<String, (LinkId, mpsc::UnboundedSender<Vec<u8>>)>,
}

impl WssTransport {
    pub fn new() -> Self {
        Self::default()
    }

    fn open(&self, peer: &str) -> (LinkId, mpsc::UnboundedReceiver<Vec<u8>>) {
        let (tx, rx) = mpsc::unbounded_channel();
        let mut links = self
            .links
            .lock()
            .expect("the link table is never left mid-update");
        links.next_id += 1;
        let id = links.next_id;
        // A newer link to the same peer replaces the older one: the older
        // one's writer stops receiving, and it is about to close.
        links.writers.insert(peer.to_string(), (id, tx));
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
            .is_some_and(|(current, _)| *current == id)
        {
            links.writers.remove(peer);
        }
    }
}

impl Transport for WssTransport {
    fn transmit(&mut self, peer: &str, bytes: &[u8]) -> Result<(), TransportFailure> {
        let links = self
            .links
            .lock()
            .expect("the link table is never left mid-update");
        let Some((_, writer)) = links.writers.get(peer) else {
            return Err(TransportFailure {
                retryable: true,
                message: Some(alloc::format!("no link to {peer}")),
                queue_full: None,
            });
        };
        writer.send(bytes.to_vec()).map_err(|_| TransportFailure {
            retryable: true,
            message: Some(alloc::format!("the link to {peer} closed")),
            queue_full: None,
        })
    }

    /// The group's own link, which reaches every member and not one alone (docs/adr/0085, section
    /// 3.4). A link is read under the name the end that opened it gave it: the server a client
    /// dialled, or the client the path names (§mesh-18.1). So a member reads a link to this
    /// machine as its binding to this machine, never as the group, and only the link to the node
    /// that realises the group, which every member dialled by the group's name, is read as the
    /// group. That node forwards what it is given to every other member, and a message on the
    /// link is a bare envelope (§mesh-18.2) that names no member it could be forwarded to alone.
    fn transmit_to(
        &mut self,
        peer: &str,
        _member: &str,
        bytes: &[u8],
    ) -> Result<(), TransportFailure> {
        self.transmit(peer, bytes)
    }
}

/// Serve one connection the host accepted: read the client's name from the
/// upgrade path, answer 404 for a version this does not speak or a name
/// `is_bound` refuses (§mesh-18.1), and run the link until it ends.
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
/// What a link may then deliver is [`Endpoint::forbid_events_from`], and what the members' hosts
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
    let peer = peer.expect("an upgrade completes only after the callback named the peer");
    run(peer, ws, transport, events, keepalive).await;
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

/// The upgrade's verdict (§mesh-18.1): the client named in the path, when it
/// is one `admit` accepts with the token it sent, is written to `peer`;
/// anything else is 404, so that a name that is bound and one that is not
/// cannot be told apart by asking.
///
/// The callback's error is `ErrorResponse` because tungstenite's `Callback`
/// contract says so; its size is the library's, not this crate's to box.
#[allow(clippy::result_large_err)]
fn route_upgrade<'a>(
    admit: &'a impl Fn(&str, Option<&str>) -> bool,
    peer: &'a mut Option<String>,
) -> impl FnOnce(&Request, Response) -> Result<Response, ErrorResponse> + 'a {
    move |request: &Request, response: Response| {
        let token = request
            .headers()
            .get(http::header::AUTHORIZATION)
            .and_then(|value| value.to_str().ok())
            .and_then(|value| value.strip_prefix("Bearer "));
        match request.uri().path().strip_prefix(PATH_PREFIX) {
            Some(name) if is_path_segment(name) && admit(name, token) => {
                *peer = Some(name.to_string());
                Ok(response)
            }
            _ => Err(not_found()),
        }
    }
}

/// Dial the server machine `server` at `base` (a `ws://` or `wss://` URL,
/// before the binding's path) as `own`, and run the link until it ends. A
/// client reconnects by calling this again, on its own backoff (§mesh-18.3).
pub async fn connect(
    base: &str,
    own: &str,
    server: &str,
    transport: WssTransport,
    events: mpsc::UnboundedSender<LinkEvent>,
    keepalive: Duration,
) -> Result<(), WssError> {
    connect_authenticated(base, own, server, None, transport, events, keepalive).await
}

/// [`connect`] with the bearer token the server's host issued, sent as the `Authorization`
/// header of the upgrade ([`accept_authenticated`] reads it).
pub async fn connect_authenticated(
    base: &str,
    own: &str,
    server: &str,
    token: Option<&str>,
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
    // The TLS a `wss://` dial runs on is named here, never left to the process's default; a
    // `ws://` dial passes it unused.
    let tls = crate::tls::client_config(&crate::tls::Roots::Public).map_err(|error| {
        WssError::Handshake(tokio_tungstenite::tungstenite::Error::Tls(error.into()))
    })?;
    let (ws, _) = tokio_tungstenite::connect_async_tls_with_config(
        request,
        None,
        false,
        Some(tokio_tungstenite::Connector::Rustls(tls)),
    )
    .await
    .map_err(WssError::Handshake)?;
    run(server.to_string(), ws, transport, events, keepalive).await;
    Ok(())
}

fn not_found() -> ErrorResponse {
    let mut response = http::Response::new(Some("no such Mesh binding".to_string()));
    *response.status_mut() = http::StatusCode::NOT_FOUND;
    response
}

/// One ready link, until it closes, fails, or stops answering pings.
async fn run<S>(
    peer: String,
    ws: WebSocketStream<S>,
    transport: WssTransport,
    events: mpsc::UnboundedSender<LinkEvent>,
    keepalive: Duration,
) where
    S: AsyncRead + AsyncWrite + Unpin,
{
    let (id, mut outgoing) = transport.open(&peer);
    let (mut sink, mut stream) = ws.split();
    let _ = events.send(LinkEvent::Ready(peer.clone()));

    let mut ticker = tokio::time::interval(keepalive);
    ticker.reset();
    let mut awaiting_pong: Option<Instant> = None;
    let reason = loop {
        tokio::select! {
            bytes = outgoing.recv() => {
                let Some(bytes) = bytes else {
                    break "the link was replaced by a newer one".to_string();
                };
                if let Err(error) = sink.send(Message::Binary(bytes.clone().into())).await {
                    let _ = events.send(LinkEvent::Unsent(peer.clone(), bytes));
                    break alloc::format!("write failed: {error}");
                }
            }
            message = stream.next() => match message {
                Some(Ok(Message::Binary(bytes))) => {
                    let _ = events.send(LinkEvent::Received(peer.clone(), bytes.to_vec()));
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
    while let Ok(bytes) = outgoing.try_recv() {
        let _ = events.send(LinkEvent::Unsent(peer.clone(), bytes));
    }
    let _ = events.send(LinkEvent::Lost(peer, reason));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::endpoint::{Endpoint, Environment};
    use crate::inbound::Delivery;
    use crate::router::{PeerConfig, Responders, Router};
    use sce_rust_runtime::HostSendRequest;
    use tokio::net::TcpListener;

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
        let mut router = Router::new(machine, 8, 50).unwrap();
        router.add_peer(
            peer,
            PeerConfig {
                transport: "wss",
                buffer: Some(crate::outbound::OutboundBuffer {
                    max_pending: 8,
                    max_age_ms: 0,
                }),
                retry: None,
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

    /// docs/adr/0085, section 3.4: an answer to one member of a group leaves on the group's link,
    /// the one every member reads as the group, and never on a link to the member, which the
    /// member reads as its binding to this machine. Red if it is written to the member's link.
    #[test]
    fn an_answer_to_one_member_leaves_on_the_groups_link_and_never_on_the_members() {
        let mut transport = WssTransport::new();
        let (_, mut member) = transport.open("bob");
        let failure = transport
            .transmit_to("people", "bob", b"answer")
            .expect_err("no link to the group");
        assert!(failure.retryable);
        assert!(
            member.try_recv().is_err(),
            "nothing went to the member's link"
        );

        let (_, mut group) = transport.open("people");
        transport
            .transmit_to("people", "bob", b"answer")
            .expect("the group's link takes it");
        assert_eq!(group.try_recv().ok(), Some(b"answer".to_vec()));
        assert!(
            member.try_recv().is_err(),
            "nothing went to the member's link"
        );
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

    /// A `wss://` dial runs TLS on the bindings' own cryptography and believes the public
    /// certificate authorities: a server presenting a certificate none of them issued is refused in
    /// the TLS handshake, as the dial's error and not a panic of the library.
    #[tokio::test]
    async fn a_wss_dial_refuses_a_certificate_no_public_authority_issued() {
        let issued =
            rcgen::generate_simple_self_signed(alloc::vec!["127.0.0.1".to_string()]).unwrap();
        let tls = crate::tls::server_config(
            alloc::vec![issued.cert.der().to_vec()],
            issued.key_pair.serialize_der(),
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
