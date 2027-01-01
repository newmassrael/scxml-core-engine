// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! HTTP (docs/SCE_HOST_FEATURES.md, section 5): the semantics over a transport
//! the embedding supplies.

use crate::{failure, record, Asked, NamedBounds, Outcome, ReferenceHost};
use serde_json::json;

/// The type of one exchange that is never repeated.
pub(crate) const HTTP_FETCH: &str = "sce-host-http-fetch";

const METHODS: [&str; 7] = ["GET", "HEAD", "POST", "PUT", "PATCH", "DELETE", "OPTIONS"];

/// The methods of [`METHODS`] RFC 9110 section 9.2.2 does not name idempotent:
/// a server may apply each of them again when it is sent again.
pub(crate) const NOT_IDEMPOTENT: [&str; 2] = ["POST", "PATCH"];

/// What the host hands its transport: the request, its header lines already
/// split into name and value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HttpRequest {
    pub method: String,
    pub url: String,
    pub headers: Vec<(String, String)>,
    pub body: String,
}

/// What a transport answers: the response as it came, its `body` empty where it
/// was streamed ([`Transport::exchange_streaming`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HttpResponse {
    pub status: u16,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

/// Why a transport answered no response, each the failure code of section 5
/// it is reported as.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransportFailure {
    /// No response was received: name resolution, connection, TLS, a timeout,
    /// or the connection ended (`network`).
    Network,
    /// The transport's destination policy refused the target before anything
    /// was sent: it is not on the allow-list, or every address its name
    /// resolved to is refused (`destination_refused`; docs/adr/0109, D4).
    DestinationRefused,
    /// The response passed a bound of the transport before it was read whole
    /// (`response_too_large`); nothing of it is kept.
    ResponseTooLarge,
}

impl TransportFailure {
    /// The failure code of section 5 this is reported as.
    pub fn code(self) -> &'static str {
        match self {
            TransportFailure::Network => "network",
            TransportFailure::DestinationRefused => "destination_refused",
            TransportFailure::ResponseTooLarge => "response_too_large",
        }
    }
}

/// What a transport answers an exchange: `Ok(None)` when it has not answered,
/// and the host holds the exchange until it is cancelled.
pub type Answer = Result<Option<HttpResponse>, TransportFailure>;

/// A body that ended before its end: whoever gave or took it holds why, and the
/// transport ends the exchange.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BodyEnded;

/// The body of a request a transport streams, a piece at a time.
pub trait RequestBody {
    /// How many bytes it has, which the request says in its head.
    fn length(&self) -> u64;

    /// The next bytes of it, or `None` after the last.
    fn next_piece(&mut self) -> Result<Option<Vec<u8>>, BodyEnded>;
}

/// Where a transport streams the body of a response, a piece at a time.
pub trait ResponseBody {
    /// Take the next bytes of it.
    fn take(&mut self, piece: &[u8]) -> Result<(), BodyEnded>;
}

/// Carries one exchange.
pub trait Transport {
    fn exchange(&mut self, request: &HttpRequest) -> Answer;

    /// [`Self::exchange`] with a body streamed from `body` in place of the
    /// request's own, which is empty, or into `into` in place of the response's,
    /// or both, holding no more of either than one piece. `into` holds the body to
    /// its bound, and the transport to none. What ended an exchange whose body
    /// [ended](BodyEnded) is the body's to say, whatever is answered.
    ///
    /// `None` for a transport that streams none, having sent nothing.
    fn exchange_streaming(
        &mut self,
        request: &HttpRequest,
        body: Option<&mut dyn RequestBody>,
        into: Option<&mut dyn ResponseBody>,
    ) -> Option<Answer> {
        let _ = (request, body, into);
        None
    }
}

/// An RFC 9110 token: what a header name is made of.
pub(crate) fn is_token(name: &str) -> bool {
    !name.is_empty()
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"!#$%&'*+-.^_`|~".contains(&b))
}

/// The header lines of a request, split into name and value, or `None` for a
/// line that is not one. Empty lines are ignored, and the value is without the
/// spaces and tabs around it.
pub(crate) fn header_lines(text: &str) -> Option<Vec<(String, String)>> {
    let mut headers = Vec::new();
    for line in text.split('\n') {
        let line = line.strip_suffix('\r').unwrap_or(line);
        if line.is_empty() {
            continue;
        }
        let (name, value) = line.split_once(':')?;
        if !is_token(name) {
            return None;
        }
        headers.push((
            name.to_string(),
            value.trim_matches(|c| c == ' ' || c == '\t').to_string(),
        ));
    }
    Some(headers)
}

/// An absolute `http` or `https` URL with a host, and no ASCII space or control
/// character (U+0000 to U+0020 and U+007F) in it.
fn is_http_url(url: &str) -> bool {
    let rest = url
        .strip_prefix("http://")
        .or_else(|| url.strip_prefix("https://"));
    let Some(rest) = rest else { return false };
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    !authority.is_empty()
        && !authority.starts_with(':')
        && !url.chars().any(|c| c <= ' ' || c == '\u{7f}')
}

/// Whether the arguments of an exchange are ones the operation accepts: each
/// within the named bound of its field the host serves at (docs/adr/0150, D1),
/// a method of the operation, an `http` or `https` URL and header lines.
pub(crate) fn acceptable(
    method: &str,
    url: &str,
    headers: &str,
    body: &str,
    bounds: &NamedBounds,
) -> bool {
    url.len() <= bounds.http_url
        && headers.len() <= bounds.http_request_headers
        && body.len() <= bounds.http_request_body
        && METHODS.contains(&method)
        && is_http_url(url)
        && header_lines(headers).is_some()
}

/// One exchange of `sce-host-http-fetch`, its arguments accepted.
///
/// The start a restore makes again of an exchange that was running when the
/// session was saved may follow one the server already applied, and the host
/// keeps no request to tell (docs/adr/0150, D6): a `POST` or a `PATCH` is not
/// sent a second time and completes `outcome_unknown`, the one failure that
/// does not say nothing changed; a request of another method is sent as a
/// first start sends it, since sending it twice is the same as sending it once.
pub(crate) fn fetch<T: Transport>(
    host: &mut ReferenceHost<T>,
    id: &str,
    method: &str,
    url: &str,
    headers: &str,
    body: &str,
    asked: Asked,
) -> Outcome {
    if asked == Asked::Restarted && NOT_IDEMPOTENT.contains(&method) {
        sce_rust_runtime::sce_log_info!(
            "{HTTP_FETCH} {id}: a {method} started again by a restore is not sent again"
        );
        return failure(HTTP_FETCH, "outcome_unknown");
    }
    let request = HttpRequest {
        method: method.to_string(),
        url: url.to_string(),
        headers: header_lines(headers).expect("the arguments were accepted"),
        body: body.to_string(),
    };
    let response = match host.transport.exchange(&request) {
        Ok(Some(response)) => response,
        Ok(None) => {
            host.held.push(id.to_string());
            return Outcome::Hold;
        }
        Err(why) => return failure(HTTP_FETCH, why.code()),
    };
    match answered(method, response, &host.bounds) {
        Ok(fields) => record(fields),
        Err(code) => failure(HTTP_FETCH, code),
    }
}

/// The fields of the result record of a response to a request of `method`,
/// `status`, `headers` and `body` (docs/SCE_HOST_FEATURES.md, section 5), or
/// the failure code it comes to: `response_too_large` when the header lines or
/// the body pass the named bounds the host serves at (docs/adr/0150, D1), and
/// `invalid_body` when the body is not UTF-8. The header lines are one
/// `name: value` line per field, names in lower case, in the order the
/// transport gave them; a response to `HEAD` has no body, whatever the
/// transport carried. Every exchange of section 5 answers through it.
pub(crate) fn answered(
    method: &str,
    response: HttpResponse,
    bounds: &NamedBounds,
) -> Result<serde_json::Value, &'static str> {
    let lines: Vec<String> = response
        .headers
        .iter()
        .map(|(name, value)| format!("{}: {}", name.to_ascii_lowercase(), value.trim()))
        .collect();
    let headers = lines.join("\n");
    let body = if method == "HEAD" {
        Vec::new()
    } else {
        response.body
    };
    if headers.len() > bounds.http_response_headers || body.len() > bounds.http_response_body {
        return Err("response_too_large");
    }
    let Ok(body) = String::from_utf8(body) else {
        return Err("invalid_body");
    };
    Ok(json!({ "status": response.status, "headers": headers, "body": body }))
}
