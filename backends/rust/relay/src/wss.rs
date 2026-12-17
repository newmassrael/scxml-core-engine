// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The client side of the relay's WebSocket binding: the reference [`Transport`] (ADR 0079 section
//! 5), and the one a deployment with no other uses.
//!
//! A device connects to [`PATH`] with the token its login earned as `Authorization: Bearer
//! <token>`, sends each request text as a text message and reads the response text as the next one,
//! one connection for one device (the server is `crate::serve`). The link owns a small runtime of
//! its own and blocks on each exchange, so it is called from a thread of the host's (a background
//! worker), never from inside another runtime.
//!
//! An exchange connects when the link has no connection, and gives the connection up whenever the
//! exchange does not come to its response: the connection failed or closed, the deadline passed,
//! the exchange was cancelled, or the network changed while it waited. A response that comes late on
//! a connection given up is never read as the answer to a later request; the next exchange dials
//! again with the same token. When the network's signal was raised since the connection was made,
//! the next exchange dials again before it asks, and so it does when the relay closed the
//! connection while the link held it unused (a relay closes one that asks nothing for longer than
//! its bound): what came on the connection since the last exchange is read before a request is
//! sent on it, so a request is never sent on a connection already closed, and never twice. A
//! refusal of the token at the upgrade (401) is [`TransportError::Unauthorized`], and a refusal of
//! the connection for its source's rate (429, which the relay's server answers an anonymous
//! connection past `connections_per_minute` with) is [`TransportError::RateLimited`] with the wait
//! its `Retry-After` gives ([`retry_after_ms`]): nothing of the request was sent, and the driver
//! waits it out as it waits out the relay's `rate_limited`. Each dial, connection, refusal and
//! connection given up is a record of the `log` facade (`crate::logs`), which names the endpoint and
//! whether a token is presented, and never the token.
//!
//! A link made with the empty token presents none, and dials the anonymous connection a device logs
//! in on (ADR 0080); the token its login earned is given to it with [`Transport::set_token`], and
//! the connection made without it, or with another, is given up for one that presents it.
//!
//! A `wss://` link runs TLS as `crate::tls` configures it: on the provider the host passes, named
//! to rustls rather than taken from the process, and believing the public certificate authorities
//! ([`WssLink::new`]) or the ones a deployment names ([`WssLink::believing`]). A certificate they
//! did not issue fails the exchange as the link's failure. The link keeps its configuration for
//! every dial it makes, so a dial again resumes the session of the last.

use std::io;
use std::sync::Arc;
use std::time::Instant;

use futures_util::{FutureExt, SinkExt, StreamExt};
use sce_rust_crypto::equal::same_secret;
use sce_rust_relay_transport::{Notice, Notices, Signal, Transport, TransportError};
use tokio::net::TcpStream;
use tokio::sync::Notify;
use tokio_tungstenite::tungstenite::client::IntoClientRequest;
use tokio_tungstenite::tungstenite::handshake::client::Request as UpgradeRequest;
use tokio_tungstenite::tungstenite::{http, Error as WsError, Message};
use tokio_tungstenite::{Connector, MaybeTlsStream, WebSocketStream};

use crate::protocol::CLOSE_UNREAD;
use crate::tls::{self, ClientConfig, CryptoProvider, Roots};

/// The path a device connects to.
pub const PATH: &str = "/sce-relay/1";

type Socket = WebSocketStream<MaybeTlsStream<TcpStream>>;

/// A link to a relay over a WebSocket, with the token that names the device of one list.
pub struct WssLink {
    runtime: tokio::runtime::Runtime,
    url: String,
    token: String,
    /// What a `wss://` dial runs TLS on; a `ws://` one passes it unused.
    tls: Arc<ClientConfig>,
    socket: Option<Socket>,
    /// How many times the network's signal was raised when the connection was made.
    dialled_at: u64,
    network: Signal,
    notices: Notices,
}

/// Why one exchange on the socket did not come to its response.
enum Broke {
    Unauthorized(String),
    /// The upgrade was refused for the rate (429), with the wait its `Retry-After` gave.
    RateLimited {
        retry_after_ms: u64,
        reason: String,
    },
    Link(String),
    /// The relay answered the request with its close for a request it never read
    /// ([`CLOSE_UNREAD`]): the request may be sent again, on a connection dialled again.
    Unread,
}

/// Why a connection the relay closed before it read a request was given up.
const RELAY_CLOSED_IDLE: &str = "the relay closed the connection while it was idle";

/// How the wait for one exchange ended.
enum Waited {
    Answered(Result<String, Broke>),
    /// The cancellation or the network's signal was raised.
    Woken,
    Expired,
}

impl WssLink {
    /// A link to the relay at `base` (`ws://host:port` or `wss://host:port`) with `token` (the empty
    /// one for none), whose TLS runs on `provider` (the host's choice, or `tls::default_provider`)
    /// and believes the public certificate authorities. Nothing is dialled until the first
    /// exchange; an address that is not a WebSocket's is refused here.
    pub fn new(base: &str, token: &str, provider: Arc<CryptoProvider>) -> io::Result<Self> {
        Self::believing(base, token, &Roots::Public, provider)
    }

    /// [`WssLink::new`] believing `roots` for a `wss://` relay's certificate: a relay under a
    /// private authority is reached with [`Roots::Only`] and that authority's certificate, and a
    /// deployment whose relays are under either a private authority or a public one with
    /// [`Roots::PublicAnd`]. An authority that is not a certificate is refused here.
    pub fn believing(
        base: &str,
        token: &str,
        roots: &Roots,
        provider: Arc<CryptoProvider>,
    ) -> io::Result<Self> {
        let url = endpoint(base)?;
        let tls = tls::client_config(roots, provider).map_err(|error| {
            io::Error::new(
                io::ErrorKind::InvalidInput,
                format!("the authorities to believe are not usable: {error}"),
            )
        })?;
        Ok(Self {
            runtime: tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()?,
            url,
            token: token.to_string(),
            tls,
            socket: None,
            dialled_at: 0,
            network: Signal::new(),
            notices: Notices::default(),
        })
    }

    /// Give the connection up, when there is one, and tell the host why.
    fn give_up(&mut self, why: &str) {
        if self.socket.take().is_some() {
            log::info!(reason = why; "connection_given_up");
            self.notices.push(Notice::Lost(why.to_string()));
        }
    }
}

/// The wait a refusal of the upgrade for the rate (429) asks for, in milliseconds: its
/// `Retry-After` in seconds (RFC 9110 section 10.2.3, the delay form, which the relay's server
/// writes, rounded up). `None` for a header that is not there or gives a date, whose wait the link
/// does not read.
pub fn retry_after_ms(headers: &http::HeaderMap) -> Option<u64> {
    let seconds: u64 = headers
        .get(http::header::RETRY_AFTER)?
        .to_str()
        .ok()?
        .trim()
        .parse()
        .ok()?;
    Some(seconds.saturating_mul(1000))
}

/// The address a device connects to at the relay whose base is `base` (`ws://host:port` or
/// `wss://host:port`, with a final `/` or without): the base and [`PATH`]. A base that is not a
/// WebSocket's is refused.
pub fn endpoint(base: &str) -> io::Result<String> {
    let base = base.trim_end_matches('/');
    if !(base.starts_with("ws://") || base.starts_with("wss://")) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            format!("`{base}` is not a ws:// or wss:// address"),
        ));
    }
    Ok(format!("{base}{PATH}"))
}

/// The upgrade a device asks for at `url` (an [`endpoint`]), presenting `token` as `Authorization:
/// Bearer <token>`, or no header for the empty token: what every client of the binding sends, the
/// link's dial and a probe's alike.
pub fn upgrade_request(url: &str, token: &str) -> Result<UpgradeRequest, String> {
    let mut upgrade = url
        .into_client_request()
        .map_err(|error| error.to_string())?;
    if token.is_empty() {
        return Ok(upgrade);
    }
    let value = http::HeaderValue::from_str(&format!("Bearer {token}"))
        .map_err(|_| "the token is not a header value".to_string())?;
    upgrade
        .headers_mut()
        .insert(http::header::AUTHORIZATION, value);
    Ok(upgrade)
}

/// Dial the relay at `url`, over TLS as `tls` says when it is a `wss://` one, and present `token`.
async fn dial(url: &str, token: &str, tls: &Arc<ClientConfig>) -> Result<Socket, Broke> {
    let upgrade = upgrade_request(url, token).map_err(Broke::Link)?;
    let connector = Connector::Rustls(Arc::clone(tls));
    // What a record says of the dial: where, and whether it presents a token; never the token.
    log::debug!(endpoint = url, presents_token = !token.is_empty(); "dialling");
    match tokio_tungstenite::connect_async_tls_with_config(upgrade, None, false, Some(connector))
        .await
    {
        Ok((socket, _)) => {
            log::info!(endpoint = url, presents_token = !token.is_empty(); "connected");
            Ok(socket)
        }
        Err(WsError::Http(response)) if response.status() == http::StatusCode::UNAUTHORIZED => {
            let why = body_of(&response);
            log::info!(status = 401u16, reason = why.as_str(); "dial_refused");
            Err(Broke::Unauthorized(why))
        }
        Err(WsError::Http(response))
            if response.status() == http::StatusCode::TOO_MANY_REQUESTS =>
        {
            let why = body_of(&response);
            match retry_after_ms(response.headers()) {
                Some(retry_after_ms) => {
                    log::info!(
                        status = 429u16,
                        retry_after_ms = retry_after_ms,
                        reason = why.as_str();
                        "dial_refused"
                    );
                    Err(Broke::RateLimited {
                        retry_after_ms,
                        reason: why,
                    })
                }
                None => {
                    log::info!(status = 429u16, reason = why.as_str(); "dial_refused_without_wait");
                    Err(Broke::Link(format!(
                        "the relay refused the connection for the rate and gave no wait in \
                         seconds: {why}"
                    )))
                }
            }
        }
        Err(error) => {
            log::info!(reason = error.to_string().as_str(); "dial_failed");
            Err(Broke::Link(error.to_string()))
        }
    }
}

/// The text of a refused upgrade's body: what the relay said of why.
fn body_of(response: &http::Response<Option<Vec<u8>>>) -> String {
    response
        .body()
        .as_deref()
        .map(String::from_utf8_lossy)
        .unwrap_or_default()
        .into_owned()
}

/// Carry `request` on the connection, dialled first when there is none.
async fn carry(
    socket: &mut Option<Socket>,
    url: &str,
    token: &str,
    tls: &Arc<ClientConfig>,
    request: &str,
) -> Result<String, Broke> {
    if socket.is_none() {
        *socket = Some(dial(url, token, tls).await?);
    }
    match socket.as_mut() {
        Some(open) => ask(open, request).await,
        None => Err(Broke::Link("the link is not open".to_string())),
    }
}

/// Whether `socket` can no longer carry a request: what came on it since the last exchange, which
/// nothing read while the link was idle, is read without waiting. A ping or a pong is no answer and
/// is passed over; anything else (the relay's close, the end of the stream, an error, or a text no
/// request asked for) means the connection is gone.
async fn closed_while_idle(socket: &mut Socket) -> bool {
    // One turn of the runtime first, so that its driver takes in what the kernel holds for the
    // socket: no task polled it while the link was idle, and a read before the turn would find
    // its readiness unknown and wait.
    tokio::task::yield_now().await;
    loop {
        match socket.next().now_or_never() {
            None => return false,
            Some(Some(Ok(Message::Ping(_) | Message::Pong(_)))) => continue,
            Some(_) => return true,
        }
    }
}

/// Send `request` on `socket` and read the text that answers it.
async fn ask(socket: &mut Socket, request: &str) -> Result<String, Broke> {
    socket
        .send(Message::Text(request.into()))
        .await
        .map_err(|error| Broke::Link(error.to_string()))?;
    loop {
        match socket.next().await {
            Some(Ok(Message::Text(text))) => return Ok(text.to_string()),
            Some(Ok(Message::Ping(_) | Message::Pong(_))) => continue,
            Some(Ok(Message::Close(Some(frame)))) if u16::from(frame.code) == CLOSE_UNREAD => {
                return Err(Broke::Unread)
            }
            Some(Ok(_)) | Some(Err(_)) | None => {
                return Err(Broke::Link("the relay closed the link".to_string()))
            }
        }
    }
}

impl Transport for WssLink {
    fn exchange(
        &mut self,
        request: &str,
        deadline: Option<Instant>,
        cancel: &Signal,
    ) -> Result<String, TransportError> {
        if self.socket.is_some() && self.network.raised() != self.dialled_at {
            self.give_up("the network changed");
        }
        // A connection the relay closed while the link held it is given up before a request is
        // sent on it, and the exchange dials again; nothing was sent, so nothing is sent twice.
        let closed = {
            let Self {
                runtime, socket, ..
            } = &mut *self;
            match socket.as_mut() {
                Some(open) => runtime.block_on(closed_while_idle(open)),
                None => false,
            }
        };
        if closed {
            self.give_up(RELAY_CLOSED_IDLE);
        }
        // One wake for the two signals, made for this exchange alone, so that a raise of an earlier
        // exchange's is never taken for one of this.
        let woken = Arc::new(Notify::new());
        let _cancelled = {
            let woken = Arc::clone(&woken);
            cancel.watch(move || woken.notify_one())
        };
        let _moved = {
            let woken = Arc::clone(&woken);
            self.network.watch(move || woken.notify_one())
        };
        // Read after the watches began, so that a raise before them is not missed.
        if cancel.is_raised() {
            return Err(TransportError::Cancelled);
        }
        let network_at = self.network.raised();

        // A request the relay answered with its close for a request unread was never read, so it is
        // carried once more on a connection dialled again; the relay's close is read as the close of a
        // connection idle, which is what it was to the relay.
        let mut redialled = false;
        loop {
            let dialling = self.socket.is_none();
            let Self {
                runtime,
                url,
                token,
                tls,
                socket,
                ..
            } = &mut *self;
            let work = carry(socket, url.as_str(), token.as_str(), tls, request);
            let expiry = async move {
                match deadline {
                    Some(deadline) => {
                        tokio::time::sleep_until(tokio::time::Instant::from_std(deadline)).await
                    }
                    None => std::future::pending::<()>().await,
                }
            };
            let waited = runtime.block_on(async {
                // An answer that came is taken before a wake or the deadline that came with it.
                tokio::select! {
                    biased;
                    answered = work => Waited::Answered(answered),
                    () = woken.notified() => Waited::Woken,
                    () = expiry => Waited::Expired,
                }
            });
            if dialling && self.socket.is_some() {
                self.dialled_at = network_at;
                self.notices.push(Notice::Connected);
            }

            let error = match waited {
                Waited::Answered(Ok(text)) => return Ok(text),
                Waited::Answered(Err(Broke::Unread)) if !redialled => {
                    redialled = true;
                    self.give_up(RELAY_CLOSED_IDLE);
                    continue;
                }
                Waited::Answered(Err(Broke::Unread)) => TransportError::Link(
                    "the relay closed the connection it dialled again before it read the request"
                        .to_string(),
                ),
                Waited::Answered(Err(Broke::Unauthorized(why))) => {
                    TransportError::Unauthorized(why)
                }
                Waited::Answered(Err(Broke::RateLimited {
                    retry_after_ms,
                    reason,
                })) => TransportError::RateLimited {
                    retry_after_ms,
                    reason,
                },
                Waited::Answered(Err(Broke::Link(why))) => TransportError::Link(why),
                Waited::Woken if cancel.is_raised() => TransportError::Cancelled,
                Waited::Woken => TransportError::Link("the network changed".to_string()),
                Waited::Expired => {
                    // The runtime's timer counts in its own ticks: the deadline is passed by the clock
                    // the caller reads before the exchange says it is.
                    if let Some(left) = deadline
                        .and_then(|deadline| deadline.checked_duration_since(Instant::now()))
                    {
                        std::thread::sleep(left);
                    }
                    TransportError::Deadline
                }
            };
            log::info!(reason = error.to_string().as_str(); "exchange_failed");
            self.give_up(&error.to_string());
            return Err(error);
        }
    }

    fn take_notices(&mut self) -> Vec<Notice> {
        self.notices.take()
    }

    fn network(&self) -> Signal {
        self.network.clone()
    }

    fn set_token(&mut self, token: &str) -> bool {
        if !same_secret(token.as_bytes(), self.token.as_bytes()) {
            self.token = token.to_string();
            self.give_up("the token changed");
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn with(value: Option<&str>) -> http::HeaderMap {
        let mut headers = http::HeaderMap::new();
        if let Some(value) = value {
            headers.insert(
                http::header::RETRY_AFTER,
                http::HeaderValue::from_str(value).unwrap(),
            );
        }
        headers
    }

    /// The wait of a 429 is its `Retry-After` in seconds, as milliseconds; a date, a word, a
    /// negative number and no header give none, and a wait too long for milliseconds is the longest.
    #[test]
    fn the_wait_of_a_refusal_for_the_rate_is_its_retry_after_in_seconds() {
        assert_eq!(retry_after_ms(&with(Some("60"))), Some(60_000));
        assert_eq!(retry_after_ms(&with(Some(" 7 "))), Some(7_000));
        assert_eq!(retry_after_ms(&with(Some("0"))), Some(0));
        assert_eq!(
            retry_after_ms(&with(Some("18446744073709551615"))),
            Some(u64::MAX)
        );
        assert_eq!(
            retry_after_ms(&with(Some("Wed, 21 Oct 2026 07:28:00 GMT"))),
            None
        );
        assert_eq!(retry_after_ms(&with(Some("-1"))), None);
        assert_eq!(retry_after_ms(&with(None)), None);
    }
}
