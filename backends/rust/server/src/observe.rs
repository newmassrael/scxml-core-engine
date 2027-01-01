// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! What a server says of itself: a line on standard error for each thing that happened, and the
//! listener its metrics and its health checks are read from (docs/SCE_SERVER_DEPLOY.md, section
//! 10).
//!
//! A line names a count, an address, a peer or a reason. It never names a session's key, which may
//! be a person's, nor a token, nor what an envelope held.

use std::convert::Infallible;
use std::fmt::Display;
use std::io::Write;
use std::sync::Arc;
use std::time::Duration;

use bytes::Bytes;
use http_body_util::Full;
use hyper::body::Incoming;
use hyper::header::CONTENT_TYPE;
use hyper::service::service_fn;
use hyper::{Method, Request, Response, StatusCode};
use hyper_util::rt::{TokioIo, TokioTimer};
use sce_rust_mesh::health::Health;
use sce_rust_mesh::pool::PoolError;
use sce_rust_metrics::openmetrics::{OpenMetrics, CONTENT_TYPE as EXPOSITION};
use tokio::net::TcpListener;
use tokio::sync::Semaphore;

/// Where the exposition is read.
pub const METRICS_PATH: &str = "/metrics";
/// Where a load balancer asks whether to send the process work: `200`, or `503` for one that stops
/// or whose store does not answer.
pub const READY_PATH: &str = "/ready";
/// Where a service manager asks whether the process answers at all.
pub const LIVE_PATH: &str = "/live";

/// How long a request's head may take to arrive on the metrics listener.
const HEAD_TIMEOUT: Duration = Duration::from_secs(10);
/// The most connections of the metrics listener served at once; one more waits to be accepted.
const CONNECTIONS: usize = 64;

/// How much a line matters.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Level {
    Error,
    Warning,
    Info,
}

impl Level {
    fn word(self) -> &'static str {
        match self {
            Level::Error => "error",
            Level::Warning => "warning",
            Level::Info => "info",
        }
    }
}

/// Write one line on standard error. A line that cannot be written is lost: there is nowhere left
/// to say so.
pub(crate) fn note(level: Level, text: &dyn Display) {
    let _ = std::io::stderr().write_all(line_of(level, text).as_bytes());
}

/// `text` as the one line it is told in. A client chooses the name of an event and what a refusal
/// quotes of its data, so each control character is written as its escape: none ends the line, and
/// none reaches the terminal it is read on.
fn line_of(level: Level, text: &dyn Display) -> String {
    let mut line = format!("{}: ", level.word());
    for c in text.to_string().chars() {
        if c.is_control() {
            line.extend(c.escape_default());
        } else {
            line.push(c);
        }
    }
    line.push('\n');
    line
}

/// What the pool of `machine` could not act on, as a line of its host: the kind of thing it was,
/// the peer, the event and the reason, and never the session's key.
pub(crate) fn described(machine: &str, error: &PoolError) -> (Level, String) {
    let (level, text) = match error {
        PoolError::Malformed { peer } => {
            (Level::Warning, format!("bytes from {peer} are no envelope"))
        }
        PoolError::UnroutedReply { peer } => (
            Level::Info,
            format!("a reply of {peer} answers no request that waits"),
        ),
        PoolError::Unkeyed {
            peer,
            event,
            reason,
        } => (
            Level::Warning,
            format!("an envelope {event} of {peer} names no session: {reason}"),
        ),
        PoolError::Dropped { event, reason, .. } => (
            Level::Warning,
            format!("an envelope {event} was dropped: {reason}"),
        ),
        PoolError::Shed { event, reason, .. } => (
            Level::Warning,
            format!("an envelope {event} was shed: {reason}"),
        ),
        PoolError::LeaseHeld { held, .. } => (
            Level::Info,
            format!("a session is served by {} now", held.owner),
        ),
        PoolError::LeaseLost { reason, .. } => (
            Level::Warning,
            format!("the lease of a session was lost: {reason}"),
        ),
        PoolError::Store { failure, .. } => (Level::Error, failure.to_string()),
        PoolError::NotBuilt { reason, .. } => (
            Level::Error,
            format!("a session's machine was not built: {reason}"),
        ),
        PoolError::NotSaved { reason, .. } => {
            (Level::Error, format!("a session was not saved: {reason}"))
        }
        PoolError::NotAnswered { peer, reason } => (
            Level::Warning,
            format!("a failure was not told to {peer}: {reason}"),
        ),
        PoolError::Endpoint { error, .. } => (
            Level::Warning,
            format!("an endpoint refused what it was given: {error:?}"),
        ),
        PoolError::Unfollowed {
            journal,
            position,
            reason,
        } => (
            Level::Error,
            format!("the entry {position} of the journal {journal} was passed by: {reason}"),
        ),
        PoolError::Fenced {
            incarnation,
            current,
            ..
        } => (
            Level::Info,
            format!(
                "a run under the ended incarnation {incarnation} of a member was not kept \
                 (now {current:?})"
            ),
        ),
        PoolError::BlobCollected { .. } => (
            Level::Info,
            "a run that took in a blob the store collected since was not kept".to_string(),
        ),
        PoolError::Unpositioned { event, reason, .. } => (
            Level::Warning,
            format!("an envelope {event} carries no position to wait for: {reason}"),
        ),
        PoolError::OutboxExpired { client, number, .. } => (
            Level::Warning,
            format!("the envelope {number} kept for {client} expired unacknowledged"),
        ),
    };
    (level, format!("{machine}: {text}"))
}

/// What the metrics listener answers from.
#[derive(Clone)]
pub(crate) struct Observed {
    pub(crate) metrics: Arc<OpenMetrics>,
    /// The health of every part, whose reads of the store block.
    pub(crate) health: Arc<dyn Fn() -> Health + Send + Sync>,
}

/// Serve the metrics and the health checks on `listener` until the task is dropped.
pub(crate) async fn serve(listener: TcpListener, observed: Observed) {
    let places = Arc::new(Semaphore::new(CONNECTIONS));
    loop {
        // The semaphore is never closed, so a place is given or waited for.
        let Ok(place) = Arc::clone(&places).acquire_owned().await else {
            return;
        };
        let stream = match listener.accept().await {
            Ok((stream, _)) => stream,
            Err(error) => {
                // A connection that failed before it was accepted, or no descriptor left: the
                // next is taken once there is one.
                note(
                    Level::Warning,
                    &format_args!("the metrics listener took no connection: {error}"),
                );
                tokio::time::sleep(Duration::from_millis(100)).await;
                continue;
            }
        };
        let observed = observed.clone();
        tokio::spawn(async move {
            let _place = place;
            let answered = service_fn(move |request| {
                let observed = observed.clone();
                async move { Ok::<_, Infallible>(answer(request, observed).await) }
            });
            // A reader that leaves half way ends its own connection and nothing else.
            let _ = hyper::server::conn::http1::Builder::new()
                .timer(TokioTimer::new())
                .header_read_timeout(HEAD_TIMEOUT)
                .serve_connection(TokioIo::new(stream), answered)
                .await;
        });
    }
}

async fn answer(request: Request<Incoming>, observed: Observed) -> Response<Full<Bytes>> {
    let get = request.method() == Method::GET || request.method() == Method::HEAD;
    match request.uri().path() {
        METRICS_PATH | READY_PATH | LIVE_PATH if !get => {
            text(StatusCode::METHOD_NOT_ALLOWED, "text/plain", "")
        }
        METRICS_PATH => text(StatusCode::OK, EXPOSITION, observed.metrics.render()),
        LIVE_PATH => text(StatusCode::OK, "text/plain", "live\n"),
        READY_PATH => {
            let health = Arc::clone(&observed.health);
            let ready = tokio::task::spawn_blocking(move || health().ready())
                .await
                .unwrap_or(false);
            if ready {
                text(StatusCode::OK, "text/plain", "ready\n")
            } else {
                text(StatusCode::SERVICE_UNAVAILABLE, "text/plain", "not ready\n")
            }
        }
        _ => text(StatusCode::NOT_FOUND, "text/plain", ""),
    }
}

fn text(
    status: StatusCode,
    content_type: &'static str,
    body: impl Into<Bytes>,
) -> Response<Full<Bytes>> {
    let mut response = Response::new(Full::new(body.into()));
    *response.status_mut() = status;
    response.headers_mut().insert(
        CONTENT_TYPE,
        hyper::header::HeaderValue::from_static(content_type),
    );
    response
}

#[cfg(test)]
mod tests {
    use super::*;
    use sce_rust_metrics::{Counter, Metrics};
    use std::io::Read;
    use std::sync::atomic::{AtomicBool, Ordering};

    /// What `GET path` is answered on `address`, head and body.
    fn read(address: std::net::SocketAddr, method: &str, path: &str) -> String {
        let mut stream = std::net::TcpStream::connect(address).expect("the listener");
        write!(
            stream,
            "{method} {path} HTTP/1.1\r\nHost: metrics\r\nConnection: close\r\n\r\n"
        )
        .expect("a request");
        let mut answer = String::new();
        stream.read_to_string(&mut answer).expect("an answer");
        answer
    }

    /// The exposition, readiness that follows the parts, liveness that does not, and nothing else.
    /// Red if readiness is answered without asking the parts.
    #[test]
    fn a_reader_is_told_the_metrics_and_whether_to_send_work() {
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(1)
            .enable_all()
            .build()
            .expect("a runtime");
        let listener = runtime
            .block_on(TcpListener::bind("127.0.0.1:0"))
            .expect("a port");
        let address = listener.local_addr().expect("its address");
        let metrics = Arc::new(OpenMetrics::new());
        metrics.count(
            Counter::Evictions {
                reason: sce_rust_metrics::Eviction::Idle,
            },
            3,
        );
        let accepting = Arc::new(AtomicBool::new(true));
        let health = {
            let accepting = Arc::clone(&accepting);
            move || Health {
                accepting: accepting.load(Ordering::SeqCst),
                stopping: false,
                store_reachable: true,
            }
        };
        runtime.spawn(serve(
            listener,
            Observed {
                metrics: Arc::clone(&metrics),
                health: Arc::new(health),
            },
        ));
        let exposition = read(address, "GET", METRICS_PATH);
        assert!(exposition.starts_with("HTTP/1.1 200"), "{exposition}");
        assert!(exposition.contains(EXPOSITION), "{exposition}");
        assert!(exposition.contains(&metrics.render()), "{exposition}");
        assert!(read(address, "GET", READY_PATH).starts_with("HTTP/1.1 200"));
        accepting.store(false, Ordering::SeqCst);
        assert!(read(address, "GET", READY_PATH).starts_with("HTTP/1.1 503"));
        assert!(read(address, "GET", LIVE_PATH).starts_with("HTTP/1.1 200"));
        assert!(read(address, "POST", LIVE_PATH).starts_with("HTTP/1.1 405"));
        assert!(read(address, "GET", "/").starts_with("HTTP/1.1 404"));
    }

    /// Red if what a client named an event is written as it stands: it would write lines of its own
    /// into the server's log.
    #[test]
    fn what_a_client_named_is_told_on_one_line() {
        let error = PoolError::Unkeyed {
            peer: "client".to_string(),
            event: "a\nerror: ledger: b\u{1b}[2J".to_string(),
            reason: "no key".to_string(),
        };
        let (level, text) = described("ledger", &error);
        assert_eq!(
            line_of(level, &text),
            "warning: ledger: an envelope a\\nerror: ledger: b\\u{1b}[2J of client names no \
             session: no key\n"
        );
    }

    /// Red if a line is made of an error's whole text: a session's key may name a person.
    #[test]
    fn no_line_names_a_sessions_key() {
        let key = "a-person".to_string();
        for error in [
            PoolError::LeaseLost {
                key: key.clone(),
                reason: "it ran out".to_string(),
            },
            PoolError::Dropped {
                key: key.clone(),
                event: "work.do".to_string(),
                reason: "another process serves it".to_string(),
            },
            PoolError::NotSaved {
                key: key.clone(),
                reason: "the medium is down".to_string(),
            },
        ] {
            let (_, line) = described("ledger", &error);
            assert!(line.starts_with("ledger: "), "{line}");
            assert!(!line.contains(&key), "{line}");
        }
    }
}
