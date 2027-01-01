// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The front of a server of HTTP: what the `https` server ([`super::server`]) and the door of
//! `http_api` ([`crate::http_api`]) do alike before either reads a request as its own
//! (docs/adr/0238, "Decided while building step 8", item 2).
//!
//! It accepts connections, with TLS or without, and holds them to their bounds (docs/adr/0109,
//! D1): how many are open, in all and from one address, how long a handshake and a request's head
//! may take. It counts the requests in flight and refuses one past their bound, keeps the limiters
//! of the edge and the clock they read (D2), says from which address a request came, reads a
//! request's body within its size and its time, and stops in order (D10): no connection more, a
//! signal to whatever is held, and a wait for what is in flight.
//!
//! What a request is, who may make it and how it is answered are the server's behind it
//! ([`Behind`]).

use alloc::sync::Arc;
use alloc::vec::Vec;
use core::convert::Infallible;
use core::future::Future;
use core::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::collections::hash_map::Entry;
use std::collections::HashMap;
use std::net::IpAddr;
use std::sync::Mutex;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use bytes::Bytes;
use http_body_util::{BodyExt, LengthLimitError, Limited};
use hyper::body::{Body, Incoming};
use hyper::header::{HeaderMap, AUTHORIZATION, CONTENT_LENGTH};
use hyper::{Request, Response};
use hyper_util::rt::{TokioExecutor, TokioIo, TokioTimer};
use sce_rust_metrics::{Counter, Metrics, ServerShed};
use tokio::io::{AsyncRead, AsyncWrite};
use tokio::net::TcpListener;
use tokio::sync::futures::Notified;
use tokio::sync::Notify;

use super::rate::{client_address, is_trusted, Cidr, Edge};
use crate::peers::EdgeRates;

/// Why a lock of the front cannot be poisoned.
const HELD: &str = "the front's tables are never left mid-update";

/// What a front holds its server's connections and requests to.
#[derive(Debug, Clone)]
pub(crate) struct Bounds {
    /// The longest a TLS handshake may take; the connection is closed past it.
    pub handshake_timeout: Duration,
    /// The longest a request's head may take to arrive; the connection is closed past it.
    pub header_timeout: Duration,
    /// The most connections open at once; one more is closed at accept.
    pub max_connections: usize,
    /// The most connections open at once from one address ([`address_key`]); one more is closed at
    /// accept. A trusted proxy's connections are counted only toward `max_connections`.
    pub max_connections_per_address: usize,
    /// The most requests in flight at once.
    pub max_exchanges: usize,
    /// The edge's limiters (docs/adr/0109, D2).
    pub rates: EdgeRates,
    /// The proxies whose `Forwarded` header names the client's address.
    pub trusted_proxies: Vec<Cidr>,
}

/// The connections a server holds open (docs/adr/0109, D1).
#[derive(Default)]
struct Connections {
    open: usize,
    by_address: HashMap<IpAddr, usize>,
}

/// The front of one server. See the module documentation.
pub(crate) struct Front {
    bounds: Bounds,
    /// The connections open, and how many come from each address ([`address_key`]).
    connections: Mutex<Connections>,
    /// The requests in flight.
    exchanges: Arc<AtomicUsize>,
    /// The edge's limiters (docs/adr/0109, D2), and the moment their clock counts from.
    edge: Mutex<Edge>,
    started: Instant,
    /// Set by [`Front::stop`] (docs/adr/0109, D10), whose signal ends the accept loop and wakes
    /// whatever a request is held for.
    stopping: AtomicBool,
    stopped: Notify,
    /// What the server reports to (docs/adr/0109, D16).
    metrics: Arc<dyn Metrics>,
}

impl Front {
    pub(crate) fn new(bounds: Bounds, metrics: Arc<dyn Metrics>) -> Self {
        let edge = Edge::new(&bounds.rates);
        Front {
            bounds,
            connections: Mutex::new(Connections::default()),
            exchanges: Arc::new(AtomicUsize::new(0)),
            edge: Mutex::new(edge),
            started: Instant::now(),
            stopping: AtomicBool::new(false),
            stopped: Notify::new(),
            metrics,
        }
    }

    /// What the server reports to.
    pub(crate) fn metrics(&self) -> &Arc<dyn Metrics> {
        &self.metrics
    }

    /// Load shed for `reason` (SCE_MESH.md section 22.4), reported as a shed of it
    /// (docs/adr/0109, D16). What the client is answered is the server's to write.
    pub(crate) fn shed(&self, reason: ServerShed) {
        self.metrics.count(Counter::ServerSheds { reason }, 1);
    }

    /// Ask the edge `judge` at the server's clock: milliseconds since the front was made.
    pub(crate) fn edge<T>(&self, judge: impl FnOnce(&mut Edge, i64) -> T) -> T {
        let now = i64::try_from(self.started.elapsed().as_millis()).unwrap_or(i64::MAX);
        judge(&mut self.edge.lock().expect(HELD), now)
    }

    /// The address a request is limited by (docs/adr/0109, D2): `remote`, the one its connection
    /// came from, or the one `headers` name in `Forwarded` when `remote` is a trusted proxy.
    pub(crate) fn address(&self, remote: Option<IpAddr>, headers: &HeaderMap) -> Option<IpAddr> {
        remote.map(|peer| {
            let forwarded = headers
                .get_all("forwarded")
                .iter()
                .filter_map(|value| value.to_str().ok());
            address_key(client_address(
                peer,
                forwarded,
                &self.bounds.trusted_proxies,
            ))
        })
    }

    /// Count a request in flight for as long as the answer lives, which may be longer than the call
    /// that answered it: a stream holds it until its last byte. `None` when as many as
    /// `max_exchanges` already are.
    pub(crate) fn enter(&self) -> Option<Counted> {
        if self.exchanges.fetch_add(1, Ordering::AcqRel) >= self.bounds.max_exchanges {
            self.exchanges.fetch_sub(1, Ordering::AcqRel);
            return None;
        }
        Some(Counted(Arc::clone(&self.exchanges)))
    }

    /// How many requests are in flight.
    pub(crate) fn in_flight(&self) -> usize {
        self.exchanges.load(Ordering::Acquire)
    }

    /// How many connections are open.
    #[cfg(test)]
    pub(crate) fn connections(&self) -> usize {
        self.connections.lock().expect(HELD).open
    }

    /// Whether a stop has begun: a server that is stopping takes nothing in.
    pub(crate) fn is_stopping(&self) -> bool {
        self.stopping.load(Ordering::SeqCst)
    }

    /// The signal of a stop. Enabled before [`Self::is_stopping`] is read, it misses no stop
    /// between the two.
    pub(crate) fn stopped(&self) -> Notified<'_> {
        self.stopped.notified()
    }

    /// Stop: accept no connection more and signal [`Self::stopped`], then wait, at most
    /// `within`, for the requests in flight to end. Answers whether they all did.
    pub(crate) async fn stop(&self, within: Duration) -> bool {
        self.stopping.store(true, Ordering::SeqCst);
        self.stopped.notify_waiters();
        let until = tokio::time::Instant::now() + within;
        loop {
            if self.in_flight() == 0 {
                return true;
            }
            if tokio::time::Instant::now() >= until {
                return false;
            }
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    }
}

/// Counts a request in flight, server-wide, for as long as it lives.
pub(crate) struct Counted(Arc<AtomicUsize>);

impl Drop for Counted {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::AcqRel);
    }
}

/// The key a remote address is counted and limited by (docs/adr/0109, D1 and D2): an IPv4
/// address as it is, an IPv6 address by its /64, the block one subscriber is given, so a client
/// does not escape a bound by moving within its own block. An IPv4 address mapped into IPv6 is
/// the IPv4 address.
pub fn address_key(address: IpAddr) -> IpAddr {
    match address {
        IpAddr::V4(_) => address,
        IpAddr::V6(v6) => match v6.to_ipv4_mapped() {
            Some(v4) => IpAddr::V4(v4),
            None => {
                let mut segments = v6.segments();
                segments[4..].fill(0);
                IpAddr::V6(std::net::Ipv6Addr::from(segments))
            }
        },
    }
}

/// A connection counted open, released when it closes.
struct Open {
    front: Arc<Front>,
    /// The address it is counted under, `None` for a trusted proxy's.
    address: Option<IpAddr>,
}

impl Open {
    /// Count a connection from `address` open, unless the server holds `max_connections`, or
    /// `max_connections_per_address` from its address ([`address_key`]): the bound it met then.
    fn admit(front: &Arc<Front>, address: IpAddr) -> Result<Open, ServerShed> {
        let bounds = &front.bounds;
        // A trusted proxy carries many clients on its connections: it is held to the server's
        // bound alone.
        let counted = (!is_trusted(&bounds.trusted_proxies, address)).then(|| address_key(address));
        let mut connections = front.connections.lock().expect(HELD);
        let from_address = counted
            .and_then(|key| connections.by_address.get(&key).copied())
            .unwrap_or(0);
        if connections.open >= bounds.max_connections {
            return Err(ServerShed::MaxConnections);
        }
        if counted.is_some() && from_address >= bounds.max_connections_per_address {
            return Err(ServerShed::MaxConnectionsPerAddress);
        }
        connections.open += 1;
        if let Some(key) = counted {
            connections.by_address.insert(key, from_address + 1);
        }
        Ok(Open {
            front: Arc::clone(front),
            address: counted,
        })
    }
}

impl Drop for Open {
    fn drop(&mut self) {
        let mut connections = self.front.connections.lock().expect(HELD);
        connections.open = connections.open.saturating_sub(1);
        let Some(address) = self.address else {
            return;
        };
        if let Entry::Occupied(mut count) = connections.by_address.entry(address) {
            *count.get_mut() -= 1;
            if *count.get() == 0 {
                count.remove();
            }
        }
    }
}

/// How a request reached the server: what is said of it by its connection.
#[derive(Debug, Clone)]
pub(crate) struct Came {
    /// The certificate the client presented in the handshake, DER.
    pub certificate: Option<Arc<Vec<u8>>>,
    /// The address the connection came from, where it is known.
    pub remote: Option<IpAddr>,
    /// The scheme the client reached the server under, `https` or, without TLS, `http`.
    pub scheme: &'static str,
}

/// A server behind a front: what makes an answer of a request.
pub(crate) trait Behind: Clone + Send + Sync + 'static {
    /// What its answers carry. One that fails ends the answer short of the length it said, by
    /// closing the connection or, on HTTP/2, resetting the stream.
    type Body: Body<Data = Bytes, Error: core::error::Error + Send + Sync> + Send;

    /// The front it stands behind.
    fn front(&self) -> &Arc<Front>;

    /// Answer `request`, which reached the server as `came` says.
    fn answer(
        self,
        request: Request<Incoming>,
        came: Came,
    ) -> impl Future<Output = Response<Self::Body>> + Send;
}

/// Accept on `listener` until it fails, or until the server is stopped ([`Front::stop`]), which
/// answers an error of kind `Interrupted`, with TLS from `tls` (or none, for a loopback test),
/// serving each connection on a task of its own.
///
/// A connection past `max_connections`, or past `max_connections_per_address` from its address, is
/// closed at accept, and one whose TLS handshake takes longer than `handshake_timeout` is closed
/// (docs/adr/0109, D1).
pub(crate) async fn serve<B: Behind>(
    behind: B,
    listener: TcpListener,
    tls: Option<Arc<rustls::ServerConfig>>,
) -> std::io::Error {
    let front = Arc::clone(behind.front());
    let acceptor = tls.map(tokio_rustls::TlsAcceptor::from);
    // The scheme a request's target URI is read in (`@target-uri`, SCE_MESH.md section
    // 22.9): `http` only for the loopback test that serves without TLS.
    let scheme = if acceptor.is_some() { "https" } else { "http" };
    let handshake_timeout = front.bounds.handshake_timeout;
    loop {
        // docs/adr/0109, D10: a stop ends the accept loop; the signal is enabled before the
        // flag is read, so a stop between the two is not missed.
        let stopped = front.stopped();
        tokio::pin!(stopped);
        stopped.as_mut().enable();
        if front.is_stopping() {
            return std::io::Error::new(std::io::ErrorKind::Interrupted, "the server was stopped");
        }
        let accepted = tokio::select! {
            accepted = listener.accept() => accepted,
            _ = &mut stopped => continue,
        };
        let (stream, remote) = match accepted {
            Ok(accepted) => accepted,
            Err(error) => return error,
        };
        let open = match Open::admit(&front, remote.ip()) {
            Ok(open) => open,
            Err(reason) => {
                // docs/adr/0109, D16: a connection closed at accept is a shed of its bound.
                front.shed(reason);
                drop(stream);
                continue;
            }
        };
        let behind = behind.clone();
        let acceptor = acceptor.clone();
        tokio::spawn(async move {
            // Held for as long as the connection is served.
            let _open = open;
            let mut came = Came {
                certificate: None,
                remote: Some(remote.ip()),
                scheme,
            };
            match acceptor {
                Some(acceptor) => {
                    let handshake =
                        tokio::time::timeout(handshake_timeout, acceptor.accept(stream)).await;
                    let Ok(Ok(stream)) = handshake else {
                        return;
                    };
                    came.certificate = stream
                        .get_ref()
                        .1
                        .peer_certificates()
                        .and_then(|chain| chain.first())
                        .map(|certificate| Arc::new(certificate.as_ref().to_vec()));
                    serve_stream(behind, stream, came).await;
                }
                None => serve_stream(behind, stream, came).await,
            }
        });
    }
}

/// Serve the requests of one connection that was accepted (and, for TLS, handshook) already, each
/// of which reached the server as `came` says, until it closes. A request head that takes longer
/// than `header_timeout` closes the connection (docs/adr/0109, D1).
pub(crate) async fn serve_stream<B: Behind, S>(behind: B, stream: S, came: Came)
where
    S: AsyncRead + AsyncWrite + Unpin + Send + 'static,
{
    let header_timeout = behind.front().bounds.header_timeout;
    let service = hyper::service::service_fn(move |request| {
        let behind = behind.clone();
        let came = came.clone();
        async move { Ok::<_, Infallible>(behind.answer(request, came).await) }
    });
    let mut builder = hyper_util::server::conn::auto::Builder::new(TokioExecutor::new());
    builder
        .http1()
        .timer(TokioTimer::new())
        .header_read_timeout(header_timeout);
    let _ = builder
        .serve_connection(TokioIo::new(stream), service)
        .await;
}

/// Why a request's body was not taken in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum NoBody {
    /// It did not arrive whole in its time: `408` (RFC 9110, section 15.5.9).
    TooSlow,
    /// It is longer than the server takes: `413`.
    TooLarge,
    /// The connection ended or broke before it was whole; nobody reads the answer.
    Broken,
}

/// Whether `headers` declare a body longer than `most`, which the server need not read to refuse.
pub(crate) fn declares_more(headers: &HeaderMap, most: usize) -> bool {
    headers
        .get(CONTENT_LENGTH)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.parse::<u64>().ok())
        .is_some_and(|length| length > most as u64)
}

/// The whole of `body`, of at most `most` bytes, arrived within `within` (docs/adr/0109, D1).
pub(crate) async fn whole_body(
    body: Incoming,
    most: usize,
    within: Duration,
) -> Result<Bytes, NoBody> {
    match tokio::time::timeout(within, Limited::new(body, most).collect()).await {
        Err(_) => Err(NoBody::TooSlow),
        Ok(Ok(collected)) => Ok(collected.to_bytes()),
        Ok(Err(error)) if error.downcast_ref::<LengthLimitError>().is_some() => {
            Err(NoBody::TooLarge)
        }
        Ok(Err(_)) => Err(NoBody::Broken),
    }
}

/// The credential text after `scheme` in the `Authorization` header.
pub(crate) fn credential<'a>(headers: &'a HeaderMap, scheme: &str) -> Option<&'a str> {
    let value = headers.get(AUTHORIZATION)?.to_str().ok()?;
    let (given, text) = value.split_once(' ')?;
    given.eq_ignore_ascii_case(scheme).then(|| text.trim())
}

/// The milliseconds since the Unix epoch on the server's clock.
pub(crate) fn unix_millis() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|since| u64::try_from(since.as_millis()).unwrap_or(u64::MAX))
        .unwrap_or(0)
}
