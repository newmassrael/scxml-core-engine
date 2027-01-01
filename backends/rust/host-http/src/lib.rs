// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! The network transport of the standard host features' HTTP operation
//! (docs/SCE_HOST_FEATURES.md, section 5) for a server: one exchange over
//! HTTP/1.1, plain or over rustls with the operating system's certificate
//! verifier, judged first by a [`DestinationPolicy`] (docs/adr/0109, D4).
//!
//! * **Where it connects.** The policy admits the target's scheme, host and
//!   port, resolves the name once, and answers the addresses it admitted; the
//!   transport connects to one of those and to nothing else, so a name that
//!   rebinds between the check and the connect is never resolved again. The
//!   `Host` header and the TLS server name are the URL's host, so the server
//!   and its certificate are those of the name. Each request is judged anew.
//! * **What it follows.** Nothing: a `3xx` is answered as it came, with its
//!   `location`.
//! * **Through a proxy.** None is read from the environment. A proxy the
//!   deployment configures ([`NetworkSettings::proxy`]) is reached as itself:
//!   its own address is not judged, the target still is, and every exchange is
//!   tunnelled with `CONNECT` to the address the policy admitted, for `http` as
//!   for `https`, so the proxy never resolves the name. The proxy's credentials
//!   travel in the `CONNECT` alone and never reach the target.
//! * **How long it waits.** A connection, a TLS handshake, the response's head
//!   and the whole exchange each have a bound ([`Timeouts`]); one that passes
//!   fails `network`.
//! * **What it streams.** A body a host streams
//!   ([`Transport::exchange_streaming`]) is never held whole: a request's is sent
//!   a piece at a time under the `content-length` of the whole, read from its
//!   source as the connection takes them, and a response's is handed on a piece
//!   at a time, as it is read, to where the host keeps it, which holds it to its
//!   bound. Either that ends before its end ends the exchange and its connection.
//! * **How much it reads.** A body past [`NetworkSettings::max_response_bytes`]
//!   or a head past [`NetworkSettings::max_header_bytes`] fails
//!   `response_too_large`, and nothing of it is kept. Each is a named bound
//!   the host serves at, `http_response_body` and `http_response_head`
//!   ([`NetworkSettings::bounded_by`]; docs/adr/0150, D1).
//! * **What it writes.** The request's own header lines, and `host` and
//!   `content-length`, which it writes itself. A request that names one of the
//!   fields that frame or route the message ([`TRANSPORT_FIELDS`]) is not sent
//!   and fails `network`.
//!
//! The response's fields are given sorted by name: hyper keeps them in a map.
//! The transport runs its own tokio runtime and blocks the calling thread on
//! it, so it is called from a thread that is not one of a tokio runtime's.

use std::convert::Infallible;
use std::pin::Pin;
use std::sync::Arc;
use std::task::{Context, Poll};
use std::time::Duration;

use bytes::Bytes;
use http_body_util::{BodyExt, Full, LengthLimitError, Limited};
use hyper::body::{Body, Frame, SizeHint};
use hyper::client::conn::http1;
use hyper::header::HOST;
use hyper::{Method, Request, Uri};
use hyper_util::rt::TokioIo;
use rustls::pki_types::{CertificateDer, ServerName};
use rustls::ClientConfig;
use sce_rust_host_features::destination::{Destination, DestinationPolicy, Scheme};
use sce_rust_host_features::{
    Answer, BodyEnded, HttpRequest, HttpResponse, NamedBounds, RequestBody, ResponseBody,
    Transport, TransportFailure,
};
/// The default provider, for a host that has no reason to choose another.
#[cfg(feature = "default-provider")]
pub use sce_rust_tls::default_provider;
/// The cryptography the transport's TLS runs on, which the host passes.
pub use sce_rust_tls::CryptoProvider;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio::sync::{mpsc, Notify};

/// The fields that frame or route a message, which the transport writes or
/// leaves out itself and a request may not name (compared in lower case).
pub const TRANSPORT_FIELDS: [&str; 7] = [
    "host",
    "content-length",
    "transfer-encoding",
    "connection",
    "upgrade",
    "expect",
    "te",
];

/// The smallest head buffer hyper reads a response's head in.
const HEAD_BUFFER_FLOOR: usize = 8192;

/// A request as hyper sends it.
type Outgoing = Request<Sending>;

/// The body of a request as hyper sends it: the request's own, or the pieces a
/// [`Pump`] brings of one that is streamed, of which `left` bytes are to come.
enum Sending {
    Whole(Full<Bytes>),
    Streamed {
        left: u64,
        pieces: mpsc::Receiver<Bytes>,
    },
}

impl Body for Sending {
    type Data = Bytes;
    type Error = Infallible;

    fn poll_frame(
        self: Pin<&mut Self>,
        cx: &mut Context<'_>,
    ) -> Poll<Option<Result<Frame<Bytes>, Infallible>>> {
        match self.get_mut() {
            Sending::Whole(whole) => Pin::new(whole).poll_frame(cx),
            // Pieces that end before the length the head said have hyper end the
            // connection rather than the message.
            Sending::Streamed { left, pieces } => pieces.poll_recv(cx).map(|piece| {
                piece.map(|piece| {
                    *left = left.saturating_sub(piece.len() as u64);
                    Ok(Frame::data(piece))
                })
            }),
        }
    }

    fn is_end_stream(&self) -> bool {
        match self {
            Sending::Whole(whole) => whole.is_end_stream(),
            Sending::Streamed { left, .. } => *left == 0,
        }
    }

    fn size_hint(&self) -> SizeHint {
        match self {
            Sending::Whole(whole) => whole.size_hint(),
            Sending::Streamed { left, .. } => SizeHint::with_exact(*left),
        }
    }
}

/// What brings the pieces of a streamed body to the connection that sends them,
/// one at a time: the next is read once the connection took the one before.
struct Pump<'b> {
    pieces: mpsc::Sender<Bytes>,
    body: &'b mut dyn RequestBody,
}

impl Pump<'_> {
    async fn run(self) -> Result<(), BodyEnded> {
        while let Some(piece) = self.body.next_piece()? {
            if self.pieces.send(Bytes::from(piece)).await.is_err() {
                // The connection wants no more of it: the server answered before it
                // read the whole, or the connection ended, which the answer tells.
                break;
            }
        }
        Ok(())
    }
}

/// How long each part of an exchange may take.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Timeouts {
    /// Opening a TCP connection to one address.
    pub connect: Duration,
    /// The TLS handshake of an `https` exchange.
    pub tls: Duration,
    /// From the last byte of the request being handed to the connection to the
    /// response's head being read.
    pub header: Duration,
    /// The whole exchange from its first connection to the end of the body.
    /// The policy resolves a name before it, on the resolver's own bound.
    pub total: Duration,
}

impl Default for Timeouts {
    fn default() -> Self {
        Self {
            connect: Duration::from_secs(10),
            tls: Duration::from_secs(10),
            header: Duration::from_secs(30),
            total: Duration::from_secs(60),
        }
    }
}

/// What a transport is built with besides its policy.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NetworkSettings {
    pub timeouts: Timeouts,
    /// The most bytes of a response's body read: the named bound
    /// `http_response_body`, the bound of the result record's `body`.
    pub max_response_bytes: usize,
    /// The most bytes of a response's head read: the named bound
    /// `http_response_head`. hyper reads a head in a buffer of at least 8192
    /// bytes, so a smaller bound reads as 8192.
    pub max_header_bytes: usize,
    /// Authorities (each a DER certificate) believed beside those the
    /// operating system believes: a deployment's private authority. Refused on
    /// Android, where the platform's store is the only one the verifier reads.
    pub extra_authorities: Vec<Vec<u8>>,
    /// The proxy every exchange is tunnelled through; `None` to connect
    /// directly.
    pub proxy: Option<Proxy>,
}

impl NetworkSettings {
    /// The settings of a transport that reads a response to the named bounds
    /// `bounds` its host serves at (docs/adr/0150, D1): a body to
    /// `http_response_body` and a head to `http_response_head`, the numbers
    /// the build of the machine gave them; every other setting its default.
    pub fn bounded_by(bounds: &NamedBounds) -> Self {
        Self {
            timeouts: Timeouts::default(),
            max_response_bytes: bounds.http_response_body,
            max_header_bytes: bounds.http_response_head,
            extra_authorities: Vec::new(),
            proxy: None,
        }
    }
}

impl Default for NetworkSettings {
    /// The settings at the library's numbers ([`NamedBounds::LIBRARY`]).
    fn default() -> Self {
        Self::bounded_by(&NamedBounds::LIBRARY)
    }
}

/// An HTTP proxy every exchange is tunnelled through with `CONNECT`
/// (docs/adr/0109, D4). It is the deployment's, reached as itself: the policy
/// judges the target and not the proxy.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Proxy {
    /// The proxy's host: a name, or an address literal without brackets.
    pub host: String,
    pub port: u16,
    /// The value of `Proxy-Authorization` each `CONNECT` carries
    /// (`Basic dXNlcjpwYXNz`), sent to the proxy and to nothing else.
    pub authorization: Option<String>,
}

/// The most bytes of a proxy's answer to `CONNECT` read.
const TUNNEL_ANSWER_MOST: usize = 8192;

/// Why a transport could not be built.
#[derive(Debug)]
pub enum NetworkTransportError {
    /// The TLS configuration was refused: an authority that does not parse,
    /// or a verifier the platform could not give.
    Tls(rustls::Error),
    /// The transport's runtime could not be started.
    Runtime(std::io::Error),
}

/// The network transport of section 5, built with the policy every exchange
/// is judged by; there is no transport without one.
pub struct NetworkTransport {
    policy: DestinationPolicy,
    settings: NetworkSettings,
    tls: Arc<ClientConfig>,
    /// There until the transport is dropped, which lets go of it without waiting for it.
    runtime: Option<tokio::runtime::Runtime>,
}

/// A transport may be dropped by a task of its host's runtime, as the last holder of what a server
/// serves is, and there a runtime dropped as it is panics, since its drop waits for its threads.
/// Nothing of this one is left to wait for: an exchange runs under a borrow of the transport.
impl Drop for NetworkTransport {
    fn drop(&mut self) {
        if let Some(runtime) = self.runtime.take() {
            runtime.shutdown_background();
        }
    }
}

impl NetworkTransport {
    /// A transport that reaches what `policy` admits, on `settings`, whose TLS runs on `provider`:
    /// the host's choice (docs/adr/0079, the amendments of 2026-12-18), or `default_provider`.
    pub fn new(
        policy: DestinationPolicy,
        settings: NetworkSettings,
        provider: Arc<CryptoProvider>,
    ) -> Result<Self, NetworkTransportError> {
        let tls = client_tls(&settings.extra_authorities, provider)
            .map_err(NetworkTransportError::Tls)?;
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .map_err(NetworkTransportError::Runtime)?;
        Ok(Self {
            policy,
            settings,
            tls,
            runtime: Some(runtime),
        })
    }

    /// The destination the policy admits for `request`, and the request as it
    /// is sent there; nothing is opened yet.
    fn judge(
        &self,
        request: &HttpRequest,
        body: Sending,
    ) -> Result<(Destination, Outgoing), TransportFailure> {
        // The operation accepted the URL as an absolute http or https one with
        // a host; one hyper cannot read (a character outside ASCII) is not sent.
        let uri: Uri = request.url.parse().map_err(|_| TransportFailure::Network)?;
        if request
            .headers
            .iter()
            .any(|(name, _)| TRANSPORT_FIELDS.contains(&name.to_ascii_lowercase().as_str()))
        {
            return Err(TransportFailure::Network);
        }
        let scheme = uri.scheme_str().ok_or(TransportFailure::Network)?;
        let host = uri.host().ok_or(TransportFailure::Network)?;
        let port = match uri.port_u16() {
            Some(port) => port,
            None => Scheme::parse(scheme)
                .ok_or(TransportFailure::DestinationRefused)?
                .default_port(),
        };
        let destination = self
            .policy
            .admit(scheme, host, port)
            .map_err(|why| why.failure())?;
        // `Host` names the URL's host, with the port only when the URL wrote one.
        let host_field = match uri.port() {
            Some(written) => format!("{host}:{}", written.as_str()),
            None => host.to_string(),
        };
        let outgoing = outgoing(request, &uri, &host_field, body)?;
        Ok((destination, outgoing))
    }

    /// Carry `outgoing` to `destination`: connect, shake hands, send, read.
    async fn carry(
        &self,
        destination: Destination,
        outgoing: Outgoing,
        pump: Option<Pump<'_>>,
        into: Option<&mut dyn ResponseBody>,
    ) -> Result<HttpResponse, TransportFailure> {
        let tcp = match &self.settings.proxy {
            None => self.connect(&destination).await?,
            Some(proxy) => self.tunnel_through(proxy, &destination).await?,
        };
        match destination.scheme {
            Scheme::Http => self.exchange_on(tcp, outgoing, pump, into).await,
            Scheme::Https => {
                let name = ServerName::try_from(destination.host.clone())
                    .map_err(|_| TransportFailure::Network)?;
                let connector = tokio_rustls::TlsConnector::from(Arc::clone(&self.tls));
                let stream =
                    tokio::time::timeout(self.settings.timeouts.tls, connector.connect(name, tcp))
                        .await
                        .map_err(|_| TransportFailure::Network)?
                        .map_err(|_| TransportFailure::Network)?;
                self.exchange_on(stream, outgoing, pump, into).await
            }
        }
    }

    /// A connection to the first of the admitted addresses that answers, and
    /// to no other address.
    async fn connect(&self, destination: &Destination) -> Result<TcpStream, TransportFailure> {
        for address in &destination.addresses {
            let attempt =
                tokio::time::timeout(self.settings.timeouts.connect, TcpStream::connect(*address))
                    .await;
            if let Ok(Ok(tcp)) = attempt {
                let _ = tcp.set_nodelay(true);
                return Ok(tcp);
            }
        }
        Err(TransportFailure::Network)
    }

    /// A tunnel through `proxy` to the first of the admitted addresses it
    /// opens one to. The `CONNECT` names the address, never the host, so the
    /// proxy reaches what the policy checked.
    async fn tunnel_through(
        &self,
        proxy: &Proxy,
        destination: &Destination,
    ) -> Result<TcpStream, TransportFailure> {
        for address in &destination.addresses {
            let attempt = tokio::time::timeout(self.settings.timeouts.connect, async {
                let mut tcp = TcpStream::connect((proxy.host.as_str(), proxy.port)).await?;
                let opened = tunnel(
                    &mut tcp,
                    &address.to_string(),
                    proxy.authorization.as_deref(),
                )
                .await?;
                Ok::<_, std::io::Error>((tcp, opened))
            })
            .await;
            if let Ok(Ok((tcp, true))) = attempt {
                let _ = tcp.set_nodelay(true);
                return Ok(tcp);
            }
        }
        Err(TransportFailure::Network)
    }

    /// Send `outgoing` on `io`, its body brought by `pump` where it is streamed, and
    /// read the whole response, within the bounds or `into` what holds it to its
    /// own.
    ///
    /// The response is read while the body is still sent: a server may answer
    /// before it has read a body it does not want.
    async fn exchange_on<S>(
        &self,
        io: S,
        outgoing: Outgoing,
        pump: Option<Pump<'_>>,
        into: Option<&mut dyn ResponseBody>,
    ) -> Result<HttpResponse, TransportFailure>
    where
        S: AsyncRead + AsyncWrite + Unpin + Send + 'static,
    {
        let (mut sender, connection) = http1::Builder::new()
            .max_buf_size(self.settings.max_header_bytes.max(HEAD_BUFFER_FLOOR))
            .handshake(TokioIo::new(io))
            .await
            .map_err(|_| TransportFailure::Network)?;
        // The connection is driven beside the exchange and dropped with it.
        let _driver = Driver(tokio::spawn(async move {
            let _ = connection.await;
        }));
        sender
            .ready()
            .await
            .map_err(|_| TransportFailure::Network)?;
        let sent = Notify::new();
        let pumping = async {
            let pumped = match pump {
                Some(pump) => pump.run().await,
                None => Ok(()),
            };
            sent.notify_one();
            pumped
        };
        let answering = async {
            let late = async {
                sent.notified().await;
                tokio::time::sleep(self.settings.timeouts.header).await;
            };
            let response = tokio::select! {
                response = sender.send_request(outgoing) => response.map_err(|why| {
                    if why.is_parse_too_large() {
                        TransportFailure::ResponseTooLarge
                    } else {
                        TransportFailure::Network
                    }
                })?,
                () = late => return Err(TransportFailure::Network),
            };
            self.read(response, into).await
        };
        tokio::pin!(pumping, answering);
        let mut pumped = false;
        loop {
            tokio::select! {
                ended = &mut pumping, if !pumped => {
                    ended.map_err(|BodyEnded| TransportFailure::Network)?;
                    pumped = true;
                }
                answer = &mut answering => return answer,
            }
        }
    }

    /// The response as it is answered, its body read whole within the bound of the
    /// settings, or handed on piece by piece `into` what holds it to another.
    async fn read(
        &self,
        response: hyper::Response<hyper::body::Incoming>,
        into: Option<&mut dyn ResponseBody>,
    ) -> Result<HttpResponse, TransportFailure> {
        let status = response.status().as_u16();
        let mut headers: Vec<(String, String)> = response
            .headers()
            .iter()
            .map(|(name, value)| {
                (
                    name.as_str().to_string(),
                    String::from_utf8_lossy(value.as_bytes()).into_owned(),
                )
            })
            .collect();
        // Stable, so the values of one name keep the order received.
        headers.sort_by(|a, b| a.0.cmp(&b.0));
        let mut body = response.into_body();
        let body = if let Some(into) = into {
            while let Some(frame) = body.frame().await {
                let frame = frame.map_err(|_| TransportFailure::Network)?;
                if let Some(piece) = frame.data_ref() {
                    into.take(piece)
                        .map_err(|BodyEnded| TransportFailure::Network)?;
                }
            }
            Vec::new()
        } else {
            Limited::new(body, self.settings.max_response_bytes)
                .collect()
                .await
                .map_err(|why| {
                    if why.downcast_ref::<LengthLimitError>().is_some() {
                        TransportFailure::ResponseTooLarge
                    } else {
                        TransportFailure::Network
                    }
                })?
                .to_bytes()
                .to_vec()
        };
        Ok(HttpResponse {
            status,
            headers,
            body,
        })
    }
}

/// The task that drives a connection, ended when the exchange that opened it
/// ends, whether it completed, failed or passed its bound.
struct Driver(tokio::task::JoinHandle<()>);

impl Drop for Driver {
    fn drop(&mut self) {
        self.0.abort();
    }
}

impl Transport for NetworkTransport {
    fn exchange(&mut self, request: &HttpRequest) -> Answer {
        self.exchanged(request, None, None)
    }

    fn exchange_streaming(
        &mut self,
        request: &HttpRequest,
        body: Option<&mut dyn RequestBody>,
        into: Option<&mut dyn ResponseBody>,
    ) -> Option<Answer> {
        Some(self.exchanged(request, body, into))
    }
}

impl NetworkTransport {
    fn exchanged(
        &self,
        request: &HttpRequest,
        body: Option<&mut dyn RequestBody>,
        into: Option<&mut dyn ResponseBody>,
    ) -> Answer {
        let (sending, pump) = match body {
            None => (
                Sending::Whole(Full::new(Bytes::from(request.body.clone()))),
                None,
            ),
            Some(body) => {
                let (to, pieces) = mpsc::channel(1);
                let left = body.length();
                (
                    Sending::Streamed { left, pieces },
                    Some(Pump { pieces: to, body }),
                )
            }
        };
        // The policy resolves before the exchange's bound starts: the system
        // resolver keeps its own, and a call into it is not interrupted.
        let (destination, outgoing) = self.judge(request, sending)?;
        let total = self.settings.timeouts.total;
        self.runtime
            .as_ref()
            .expect("the runtime is held until the transport is dropped")
            .block_on(async {
                tokio::time::timeout(total, self.carry(destination, outgoing, pump, into))
                    .await
                    .unwrap_or(Err(TransportFailure::Network))
            })
            .map(Some)
    }
}

/// The request as hyper sends it: the origin form of the target, `Host`, the
/// request's own fields, and `body`.
fn outgoing(
    request: &HttpRequest,
    uri: &Uri,
    host_field: &str,
    body: Sending,
) -> Result<Outgoing, TransportFailure> {
    let method =
        Method::from_bytes(request.method.as_bytes()).map_err(|_| TransportFailure::Network)?;
    let target = uri
        .path_and_query()
        .map(|path| path.as_str())
        .filter(|path| !path.is_empty())
        .unwrap_or("/");
    let mut builder = Request::builder()
        .method(method)
        .uri(target)
        .header(HOST, host_field);
    for (name, value) in &request.headers {
        builder = builder.header(name.as_str(), value.as_str());
    }
    builder.body(body).map_err(|_| TransportFailure::Network)
}

/// Ask the proxy `tcp` is connected to for a tunnel to `target` (`address:port`,
/// an IPv6 address in brackets), with `authorization` as `Proxy-Authorization`;
/// whether it opened one, which only a `2xx` answer is. The answer's head is
/// read a byte at a time, so nothing after it (the first bytes of the target)
/// is read here.
async fn tunnel(
    tcp: &mut TcpStream,
    target: &str,
    authorization: Option<&str>,
) -> std::io::Result<bool> {
    let mut head = format!("CONNECT {target} HTTP/1.1\r\nHost: {target}\r\n");
    if let Some(authorization) = authorization {
        head.push_str(&format!("Proxy-Authorization: {authorization}\r\n"));
    }
    head.push_str("\r\n");
    tcp.write_all(head.as_bytes()).await?;
    let mut answer = Vec::new();
    while !answer.ends_with(b"\r\n\r\n") {
        if answer.len() >= TUNNEL_ANSWER_MOST {
            return Ok(false);
        }
        answer.push(tcp.read_u8().await?);
    }
    let status_line = answer.split(|b| *b == b'\r').next().unwrap_or_default();
    let mut words = status_line.split(|b| *b == b' ');
    let version = words.next().unwrap_or_default();
    let code = words.next().unwrap_or_default();
    Ok(version.starts_with(b"HTTP/1.") && code.len() == 3 && code.first() == Some(&b'2'))
}

/// The client's TLS, on `provider`: the platform's verifier with `extra`
/// beside it, and HTTP/1.1 alone offered.
fn client_tls(
    extra: &[Vec<u8>],
    provider: Arc<CryptoProvider>,
) -> Result<Arc<ClientConfig>, rustls::Error> {
    let extra: Vec<CertificateDer<'static>> = extra
        .iter()
        .map(|der| CertificateDer::from(der.clone()))
        .collect();
    #[cfg(not(target_os = "android"))]
    let verifier =
        rustls_platform_verifier::Verifier::new_with_extra_roots(extra, Arc::clone(&provider))?;
    #[cfg(target_os = "android")]
    let verifier = {
        if !extra.is_empty() {
            return Err(rustls::Error::General(
                "an additional authority cannot be believed on Android".to_string(),
            ));
        }
        rustls_platform_verifier::Verifier::new(Arc::clone(&provider))?
    };
    let mut config = ClientConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()?
        .dangerous()
        .with_custom_certificate_verifier(Arc::new(verifier))
        .with_no_client_auth();
    config.alpn_protocols = vec![b"http/1.1".to_vec()];
    Ok(Arc::new(config))
}

#[cfg(test)]
mod tests {
    use super::*;
    use rustls::NamedGroup;

    fn names(provider: &CryptoProvider) -> Vec<NamedGroup> {
        provider
            .kx_groups
            .iter()
            .map(|group| group.name())
            .collect()
    }

    /// The transport's TLS runs on the provider its caller passes: the default offers the
    /// post-quantum key exchange first, and a provider narrowed to one classical group is the one
    /// a configuration is built on. Red if the transport builds on a provider of its own choosing.
    #[test]
    fn the_transport_runs_on_the_provider_its_caller_passes() {
        let default = sce_rust_tls::default_provider();
        let config = client_tls(&[], Arc::clone(&default)).expect("the platform's verifier");
        assert!(Arc::ptr_eq(config.crypto_provider(), &default));
        assert_eq!(
            names(config.crypto_provider()).first(),
            Some(&NamedGroup::X25519MLKEM768)
        );

        let mut narrowed = CryptoProvider::clone(&default);
        narrowed
            .kx_groups
            .retain(|group| group.name() == NamedGroup::secp256r1);
        let narrowed = Arc::new(narrowed);
        let config = client_tls(&[], Arc::clone(&narrowed)).expect("the platform's verifier");
        assert!(Arc::ptr_eq(config.crypto_provider(), &narrowed));
        assert_eq!(names(config.crypto_provider()), vec![NamedGroup::secp256r1]);
    }

    /// A transport is dropped by a task of its host's runtime as well as by a thread of its own.
    /// Red if its drop waits for the runtime it holds, which panics there.
    #[test]
    fn a_transport_is_dropped_by_a_task_of_its_hosts_runtime() {
        let transport = NetworkTransport::new(
            DestinationPolicy::public_internet(),
            NetworkSettings::default(),
            sce_rust_tls::default_provider(),
        )
        .expect("a transport");
        tokio::runtime::Builder::new_current_thread()
            .build()
            .expect("the host's runtime")
            .block_on(async move { drop(transport) });
    }

    /// docs/adr/0150, D1: a transport reads a body and a head to the named
    /// bounds its host serves at, and the default is the library's numbers.
    /// Red if `bounded_by` reads a literal for either.
    #[test]
    fn a_transport_reads_a_response_to_the_named_bounds_it_is_given() {
        let moved = NamedBounds {
            http_response_body: 65536,
            http_response_head: 131072,
            ..NamedBounds::LIBRARY
        };
        let settings = NetworkSettings::bounded_by(&moved);
        assert_eq!(
            (settings.max_response_bytes, settings.max_header_bytes),
            (65536, 131072)
        );
        let library = NetworkSettings::default();
        assert_eq!(
            (library.max_response_bytes, library.max_header_bytes),
            (16384, 65536)
        );
    }

    #[test]
    fn an_authority_that_is_not_a_certificate_is_refused_at_construction() {
        let refused = NetworkTransport::new(
            DestinationPolicy::public_internet(),
            NetworkSettings {
                extra_authorities: vec![b"not a certificate".to_vec()],
                ..NetworkSettings::default()
            },
            sce_rust_tls::default_provider(),
        );
        assert!(matches!(refused, Err(NetworkTransportError::Tls(_))));
    }

    #[test]
    fn the_target_is_sent_in_origin_form_with_the_host_of_the_url() {
        let request = HttpRequest {
            method: "POST".to_string(),
            url: "http://user@api.example.com:9443/items?page=2#top".to_string(),
            headers: vec![("X-Trace".to_string(), "7".to_string())],
            body: "payload".to_string(),
        };
        let uri: Uri = request.url.parse().expect("a URL");
        let body = || Sending::Whole(Full::new(Bytes::from("payload")));
        let sent = outgoing(&request, &uri, "api.example.com:9443", body()).expect("a request");
        assert_eq!(*sent.method(), Method::POST);
        assert_eq!(sent.uri().to_string(), "/items?page=2");
        assert_eq!(sent.headers()[HOST], "api.example.com:9443");
        assert_eq!(sent.headers()["x-trace"], "7");
        let bare: Uri = "https://api.example.com".parse().expect("a URL");
        let sent = outgoing(&request, &bare, "api.example.com", body()).expect("a request");
        assert_eq!(sent.uri().to_string(), "/");
    }
}
