// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The HTTPS binding (SCE_MESH.md §mesh-22): a client reaches a server by HTTP request and
//! response, so that a client on a network it does not know (a proxy it must tunnel through, a
//! TLS inspection it must accept) still takes part in Mesh.
//!
//! Three layers, and the dependency points from each to the one before it:
//!
//! * The semantics, which are this module and [`client`] and [`server`]: the path, the framing
//!   (a CBOR sequence of envelopes), the mailbox and its acknowledgement, the hold, readiness, the
//!   status codes, the authenticators and the message signatures ([`signature`]). They are the
//!   same in every language, and so every adapter gets them. The client's decisions are a state
//!   machine of their own, `client_core`, which moves nothing, and [`client`] is the threads that
//!   move what it decides. In a browser, under the feature `browser`, the module `browser` is the
//!   half of a shell made of the platform's own parts that runs in the page's WebAssembly module:
//!   it steps the same core and hands the page's script what to carry, sign and wait for
//!   (docs/adr/0117, D2). Neither the port nor the adapters are built there.
//! * The port, [`HttpsTransport`]: one exchange at the level of HTTP semantics, a POST with its
//!   headers and body and a bound on the wait, answered with a response or a failure of a named
//!   kind. The client reaches the network through it and through nothing else.
//! * The adapters, which implement the port. [`adapter::HyperTransport`] is this crate's, on hyper
//!   and rustls with the operating system's verifier and proxy settings; a program with an HTTP
//!   stack of its own implements the port on it instead, and the conformance kit
//!   (the module `conformance`, under the feature `https-conformance`) holds either to the same
//!   behaviour.
//!
//! What the binding hands its host is the [`LinkEvent`]s every binding hands it: a peer became
//! ready, bytes arrived from it, an envelope was not written, it was lost. The client hands two
//! more, since its server keeps a mailbox: the link was interrupted with nothing lost (an
//! exchange failed at the transport), and the server started again without the mailbox (a
//! response of a new incarnation).

#[cfg(feature = "https")]
pub mod adapter;
pub mod blobs;
#[cfg(feature = "browser")]
pub mod browser;
pub mod client;
mod client_core;
#[cfg(test)]
mod client_core_trace;
mod client_mailbox;
#[cfg(feature = "https-conformance")]
pub mod conformance;
mod fresh_step;
#[cfg(test)]
mod fresh_step_corpus;
pub mod freshness;
#[cfg(feature = "https")]
pub(crate) mod front;
mod partly;
pub mod principal;
pub mod principal_conformance;
pub mod rate;
#[cfg(feature = "https")]
pub mod server;
pub mod signature;
mod transfer;

use alloc::string::String;
use alloc::vec::Vec;
use core::fmt;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use base64::Engine as _;
use sce_forge_runtime::cbor;
use sce_forge_runtime::codec::SceCursor;
use sha2::{Digest, Sha256};

pub use crate::link::{deliver, is_path_segment, EndedBy, LinkEvent, PersonEvent};

/// The path segment before the version and the client's name (section 22.1).
pub const PATH_ROOT: &str = "/sce-mesh/";

/// The path segment after [`PATH_ROOT`] under which a page reads, by the name of an open machine,
/// what it signs a person in with (docs/adr/0116, the amendment of 2026-12-27). It is no version of
/// the link, so no exchange is posted there.
pub const LOGIN_PATH: &str = "login/";

/// The version of the binding a client of this crate posts under, as the path spells it: `framed`
/// (`sce:std/mesh/link_version`), each item of a body a link frame (section 22.2). A server of
/// this crate serves it and `bare`, the version before it, whose items are envelopes as they are.
pub const VERSION: &str = "2";

/// The path a client posts to, before its own machine name: `/sce-mesh/2/`.
pub const PATH_PREFIX: &str = "/sce-mesh/2/";

/// The media type of a request's and a response's body: a CBOR sequence (RFC 8742), the framing
/// of §mesh-22.2.
pub const CONTENT_TYPE: &str = "application/cbor-seq";

/// The request header naming the highest mailbox number the client has received, 0 for none.
pub const ACK_HEADER: &str = "Sce-Mesh-Ack";

/// The request header naming how long, in milliseconds, the server may hold the exchange while
/// the mailbox is empty; 0 or absent answers at once.
pub const HOLD_HEADER: &str = "Sce-Mesh-Hold-Ms";

/// The response header naming the mailbox number of the first envelope of the body; absent when
/// the body is empty.
pub const FIRST_HEADER: &str = "Sce-Mesh-First";

/// The header naming a mailbox's incarnation (section 22.3), 32 lowercase hexadecimal digits: on
/// every `200` response, the incarnation the response's numbers count in; on a request, the one
/// its `Sce-Mesh-Ack` counts in, absent while the client has seen none.
pub const EPOCH_HEADER: &str = "Sce-Mesh-Epoch";

/// The request header naming the incarnation of an instance's membership an exchange is made
/// under (docs/adr/0113, D4): the offer it confirms, or the member's own, as a strong entity tag
/// (RFC 9110, sections 8.8.3 and 13.1.1; [`entity_tag`]). A join carries none.
pub const IF_MATCH_HEADER: &str = "If-Match";

/// The response header naming the incarnation a join was offered (docs/adr/0113, D4), as a strong
/// entity tag ([`entity_tag`]).
pub const ETAG_HEADER: &str = "ETag";

/// The request header of a join that says a proof of a person follows it (docs/adr/0116, D2), with
/// the value [`JOINING_PROOF`] or [`JOINING_FRESH_PROOF`]: its offer waits `login_ms`, and only an
/// exchange whose body is a proof of a person for it confirms it.
pub const JOINING_HEADER: &str = "Sce-Mesh-Joining";

/// The value of [`JOINING_HEADER`] of a join that says a proof follows.
pub const JOINING_PROOF: &str = "proof";

/// The value of [`JOINING_HEADER`] of a join that says a proof of a new authentication follows
/// (docs/adr/0117, point 9 of the amendment of 2026-12-27): one from before the offer is refused as
/// `not_fresh`.
pub const JOINING_FRESH_PROOF: &str = "fresh-proof";

/// The error of a `401` to an exchange that names an offer waiting for a proof of a person, and
/// carried none or one the port refused: nobody was bound, and the offer stands, until it runs out,
/// for a good one.
pub(crate) const INVALID_PROOF: &str = "invalid_proof";
/// The error of a `401` to an exchange whose proof is good, and of an authentication from before
/// the one its offer, or the oldest age taken, asks for (docs/adr/0117, point 9 of the amendment of
/// 2026-12-27): nobody was bound, and the offer stands for a new one.
pub(crate) const NOT_FRESH: &str = "not_fresh";
/// The error of a `401` to a join that announced no proof of a person where every instance acts for
/// one: nothing was offered.
pub(crate) const PROOF_REQUIRED: &str = "proof_required";

/// The request header naming an instance's low-water mark (docs/adr/0113, D5): the lowest number
/// of its incarnation whose answer it has not, in decimal. Carried with `If-Match`.
pub const MARK_HEADER: &str = "Sce-Mesh-Mark";

pub use partly::{PARTIAL_HEADER, UNTAKEN_HEADER};

/// The incarnation `incarnation` as a strong entity tag (RFC 9110, section 8.8.3): its decimal
/// digits in double quotes.
pub fn entity_tag(incarnation: u64) -> String {
    alloc::format!("\"{incarnation}\"")
}

/// The incarnation a strong entity tag of [`entity_tag`]'s form names; `None` for anything else,
/// a weak tag, a list or `*` included.
pub fn incarnation_of(tag: &str) -> Option<u64> {
    let digits = tag.trim().strip_prefix('"')?.strip_suffix('"')?;
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    digits.parse().ok()
}

/// The authentication scheme of a bearer token (`Authorization: Bearer <token>`).
pub const BEARER_SCHEME: &str = "Bearer";

/// The authentication scheme of an installation secret
/// (`Authorization: SCE-Install <base64url of the 32-byte secret>`).
pub const INSTALL_SCHEME: &str = "SCE-Install";

/// deploy.yaml's `hold_ms` on the dialing side when the binding sets none.
pub const DEFAULT_HOLD_MS: u32 = 25_000;
/// deploy.yaml's `max_hold_ms` on the accepting side when the binding sets none.
pub const DEFAULT_MAX_HOLD_MS: u32 = 30_000;
/// deploy.yaml's `max_body_bytes` on the accepting side when the binding sets none.
pub const DEFAULT_MAX_BODY_BYTES: u64 = 1_048_576;
/// deploy.yaml's `absence_ms` on the accepting side when the binding sets none.
pub const DEFAULT_ABSENCE_MS: u32 = 120_000;
/// deploy.yaml's `mailbox` on the accepting side when the binding sets none.
pub const DEFAULT_MAILBOX: u32 = 1024;

/// What a client asks of the resource of its name (SCE_MESH.md sections 22.1 and 22.4).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RequestMethod {
    /// An exchange: what the client sends, acknowledges and waits for.
    Post,
    /// A leave: the incarnation the request names is given up (docs/adr/0117, point 9 of the
    /// amendment of 2026-12-27).
    Delete,
}

impl RequestMethod {
    /// Its name, as HTTP and a signature's `@method` spell it.
    pub const fn name(self) -> &'static str {
        match self {
            RequestMethod::Post => "POST",
            RequestMethod::Delete => "DELETE",
        }
    }
}

/// One exchange, as the binding hands it to the port (§mesh-22.6): a request of `method` to
/// `url` with `headers` and `body`, answered within `timeout` or failed as [`HttpsFailure::Timeout`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HttpsRequest {
    pub method: RequestMethod,
    /// The full URL: the deployment's base and the binding's path.
    pub url: String,
    /// Every header of the request but those the HTTP version itself owns (`Host`,
    /// `Content-Length`), in order, each name as the binding spells it.
    pub headers: Vec<(String, String)>,
    /// The request body: a CBOR sequence of envelopes, possibly empty.
    pub body: Vec<u8>,
    /// How long the adapter may take for the whole exchange, from opening a connection (or taking
    /// one it keeps) to the last byte of the response body.
    pub timeout: Duration,
}

/// What a server answered, whatever the status: the port's response (§mesh-22.6).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HttpsResponse {
    /// The status code.
    pub status: u16,
    /// The response headers, in order, each name as the server sent it or in lower case.
    pub headers: Vec<(String, String)>,
    /// The response body.
    pub body: Vec<u8>,
}

impl HttpsResponse {
    /// The first header named `name`, which is compared without regard to case (RFC 9110,
    /// section 5.1).
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(key, _)| key.eq_ignore_ascii_case(name))
            .map(|(_, value)| value.as_str())
    }
}

/// Why an exchange got no response: the port's failure of a named kind (§mesh-22.6). Each is a
/// failure at the transport, which ends the client's readiness (section 22.4); a response of any
/// status is not a failure.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HttpsFailure {
    /// No connection could be opened to the server, or to the proxy that reaches it.
    Connect,
    /// The TLS handshake failed: the server's certificate was not one the client believes, or the
    /// two ends share no protocol.
    Tls,
    /// The proxy refused the tunnel or answered something that is not a tunnel.
    Proxy,
    /// The exchange took longer than its request's `timeout`.
    Timeout,
    /// Anything else: the connection closed before the response was whole, a response that is
    /// not HTTP, an error of the adapter's own. The words say which.
    Other(String),
}

impl fmt::Display for HttpsFailure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            HttpsFailure::Connect => f.write_str("no connection could be opened"),
            HttpsFailure::Tls => f.write_str("the TLS handshake failed"),
            HttpsFailure::Proxy => f.write_str("the proxy refused the tunnel"),
            HttpsFailure::Timeout => f.write_str("the exchange timed out"),
            HttpsFailure::Other(words) => f.write_str(words),
        }
    }
}

/// The port (§mesh-22.6): carries one exchange and nothing else. Every decision of the binding
/// (what to send, what to make of the answer, when to try again) is the binding's; an adapter
/// moves a request to the server and its response back.
///
/// `exchange` blocks the calling thread until the exchange ends. The binding's client calls it
/// from threads of its own, two at once at most (one held exchange that waits for the server's
/// envelopes and one that carries the client's), so an adapter is shared and must take
/// concurrent calls.
///
/// An adapter is held to the platform policy of §mesh-22.6: it believes the authorities the
/// operating system believes, and it reaches a server through the proxy the platform's settings
/// name, tunnelling with `CONNECT`.
pub trait HttpsTransport: Send + Sync {
    /// Carry `request` and return what the server answered.
    fn exchange(&self, request: HttpsRequest) -> Result<HttpsResponse, HttpsFailure>;
}

impl<T: HttpsTransport + ?Sized> HttpsTransport for alloc::sync::Arc<T> {
    fn exchange(&self, request: HttpsRequest) -> Result<HttpsResponse, HttpsFailure> {
        (**self).exchange(request)
    }
}

/// How a client proves the name it posts under (section 22.5).
#[derive(Clone, PartialEq, Eq)]
pub enum Credential {
    /// A token the server's host issued and verifies: `Authorization: Bearer <token>`.
    Bearer(String),
    /// The installation's 256-bit secret, drawn once at the first run ([`draw_install_secret`])
    /// and kept by the host: `Authorization: SCE-Install <base64url of the secret>`. The server
    /// pins the name to the secret's SHA-256 at the first exchange it answers `200`.
    Install([u8; 32]),
    /// A TLS client certificate, which the adapter presents; no header is sent.
    Mtls,
    /// An Ed25519 key pair the client's host generated once and keeps (the `key` authenticator,
    /// SCE_MESH.md sections 22.5 and 22.9): every request is signed by it, and the server pins the
    /// name to its public key at the first exchange it answers `200`. No `Authorization` is sent,
    /// so nothing an intermediary reads lets it act as the client.
    Key(signature::RequestSigner),
}

impl fmt::Debug for Credential {
    // A credential is a secret; a log that prints one hands it out.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Credential::Bearer(_) => f.write_str("Bearer(..)"),
            Credential::Install(_) => f.write_str("Install(..)"),
            Credential::Mtls => f.write_str("Mtls"),
            Credential::Key(_) => f.write_str("Key(..)"),
        }
    }
}

impl Credential {
    /// The `Authorization` header's value, or `None` for a certificate or a key, which prove the
    /// name otherwise.
    pub fn authorization(&self) -> Option<String> {
        match self {
            Credential::Bearer(token) => Some(alloc::format!("{BEARER_SCHEME} {token}")),
            Credential::Install(secret) => Some(alloc::format!(
                "{INSTALL_SCHEME} {}",
                base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(secret)
            )),
            Credential::Mtls | Credential::Key(_) => None,
        }
    }

    /// The key the client signs its requests with, under the `key` authenticator.
    pub fn request_signer(&self) -> Option<&signature::RequestSigner> {
        match self {
            Credential::Key(signer) => Some(signer),
            _ => None,
        }
    }
}

/// A fresh installation secret: 32 bytes from the operating system's random source, whatever
/// provider the host's TLS runs on.
#[cfg(feature = "https")]
pub fn draw_install_secret() -> Result<[u8; 32], crate::tls::Error> {
    let mut secret = [0u8; 32];
    draw(&mut secret)?;
    Ok(secret)
}

/// `bytes` filled from the operating system's random source.
#[cfg(feature = "https")]
pub(crate) fn draw(bytes: &mut [u8]) -> Result<(), crate::tls::Error> {
    getrandom::getrandom(bytes)
        .map_err(|_| crate::tls::Error::General("the random source could not be read".to_string()))
}

/// A fresh mailbox incarnation (section 22.3): 16 bytes from the operating system's random
/// source, through the same cryptography as [`draw_install_secret`], written as 32 lowercase
/// hexadecimal digits.
#[cfg(feature = "https")]
pub fn draw_epoch() -> Result<String, crate::tls::Error> {
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    let mut bytes = [0u8; 16];
    draw(&mut bytes)?;
    let mut epoch = String::with_capacity(32);
    for byte in bytes {
        epoch.push(char::from(DIGITS[usize::from(byte >> 4)]));
        epoch.push(char::from(DIGITS[usize::from(byte & 0x0f)]));
    }
    Ok(epoch)
}

/// Whether `text` names a mailbox incarnation: exactly 32 lowercase hexadecimal digits.
pub fn is_epoch(text: &str) -> bool {
    text.len() == 32 && text.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

/// The digest a server pins an installation secret by: its SHA-256.
pub fn install_digest(secret: &[u8]) -> [u8; 32] {
    Sha256::digest(secret).into()
}

/// The secret an `SCE-Install` credential carries (the text after the scheme): base64url, with
/// or without its padding, of exactly 32 bytes. Anything else is `None`.
pub fn decode_install_secret(text: &str) -> Option<[u8; 32]> {
    let bytes = base64::engine::general_purpose::URL_SAFE_NO_PAD
        .decode(text.trim_end_matches('='))
        .ok()?;
    bytes.try_into().ok()
}

/// The envelopes a body carries, in order (§mesh-22.2). Each is one CBOR data item, found by
/// skipping it whole; bytes from which no item can be read (a truncated or malformed item) are
/// handed on as one last piece, so that the core reports them as an envelope that does not
/// decode (SCE_MESH.md section 16.7 row 4) and nothing is dropped unseen.
pub fn split_sequence(body: &[u8]) -> Vec<Vec<u8>> {
    let mut items = Vec::new();
    let mut rest = body;
    while !rest.is_empty() {
        let mut cursor = SceCursor::new(rest);
        if cbor::skip(&mut cursor).is_err() {
            items.push(rest.to_vec());
            break;
        }
        let used = rest.len() - cursor.remaining();
        items.push(rest[..used].to_vec());
        rest = &rest[used..];
    }
    items
}

/// A body carrying `envelopes`, each its CBOR bytes, one after another (RFC 8742): the request
/// and response body of §mesh-22.2.
pub fn join_sequence<'a>(envelopes: impl IntoIterator<Item = &'a [u8]>) -> Vec<u8> {
    let mut body = Vec::new();
    for envelope in envelopes {
        body.extend_from_slice(envelope);
    }
    body
}

/// How long a `Retry-After` value asks to wait, read at `now`: delay-seconds, or an HTTP date in
/// the IMF-fixdate form (RFC 9110, sections 10.2.3 and 5.6.7). A date already past asks for no
/// wait. A value of neither form is `None`.
pub fn retry_after(value: &str, now: SystemTime) -> Option<Duration> {
    Some(match read_retry_after(value)? {
        RetryAfter::Delay(delay) => delay,
        RetryAfter::Date(moment) => until(moment, now),
    })
}

/// What a `Retry-After` value asks, read without a clock.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RetryAfter {
    /// To wait this long.
    Delay(Duration),
    /// To wait for this moment, since the Unix epoch.
    Date(Duration),
}

/// The two forms [`retry_after`] reads; a value of neither is `None`.
fn read_retry_after(value: &str) -> Option<RetryAfter> {
    let value = value.trim();
    if !value.is_empty() && value.bytes().all(|b| b.is_ascii_digit()) {
        let seconds = value.parse::<u64>().ok()?;
        return Some(RetryAfter::Delay(Duration::from_secs(seconds)));
    }
    let seconds = imf_fixdate(value)?;
    Some(RetryAfter::Date(Duration::from_secs(seconds)))
}

/// How long it is at `now` until `moment`, since the Unix epoch; none when it is past.
fn until(moment: Duration, now: SystemTime) -> Duration {
    (UNIX_EPOCH + moment)
        .duration_since(now)
        .unwrap_or(Duration::ZERO)
}

/// Seconds since the Unix epoch of an IMF-fixdate, `Sun, 06 Nov 1994 08:49:37 GMT`.
fn imf_fixdate(value: &str) -> Option<u64> {
    const MONTHS: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    let mut words = value.split(' ');
    let weekday = words.next()?;
    let day = words.next()?;
    let month = words.next()?;
    let year = words.next()?;
    let time = words.next()?;
    if words.next()? != "GMT" || words.next().is_some() {
        return None;
    }
    if weekday.len() != 4 || !weekday.ends_with(',') || day.len() != 2 || year.len() != 4 {
        return None;
    }
    let number = |text: &str| -> Option<u64> {
        if text.is_empty() || !text.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        text.parse().ok()
    };
    let day = number(day)?;
    let month = MONTHS.iter().position(|m| *m == month)? as u64 + 1;
    let year = number(year)?;
    let mut clock = time.split(':');
    let (hour, minute, second) = (
        number(clock.next()?)?,
        number(clock.next()?)?,
        number(clock.next()?)?,
    );
    if clock.next().is_some()
        || year < 1970
        || !(1..=31).contains(&day)
        || hour > 23
        || minute > 59
        || second > 60
    {
        return None;
    }
    // Days from the civil date, counted from 1970-01-01 (the proleptic Gregorian calendar).
    let (y, m) = if month <= 2 {
        (year - 1, month + 9)
    } else {
        (year, month - 3)
    };
    let era = y / 400;
    let year_of_era = y - era * 400;
    let day_of_year = (153 * m + 2) / 5 + day - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    let days = (era * 146_097 + day_of_era).checked_sub(719_468)?;
    Some(days * 86_400 + hour * 3_600 + minute * 60 + second)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::generated::envelope::Envelope;

    /// The bytes of an envelope told apart from others by `deadline`.
    fn envelope(deadline: u64) -> Vec<u8> {
        Envelope {
            deadline_unix_ms: Some(deadline),
            ..Envelope::new()
        }
        .encode_to_vec()
    }

    #[test]
    fn a_body_is_split_into_the_envelopes_it_joins() {
        let first = envelope(1);
        let second = envelope(2);
        assert_ne!(first, second);
        let body = join_sequence([first.as_slice(), second.as_slice()]);
        assert_eq!(split_sequence(&body), alloc::vec![first, second]);
        assert!(
            split_sequence(&[]).is_empty(),
            "an empty body is no envelope"
        );
    }

    /// What does not read as a CBOR item is handed on whole, as the last piece, so that the core
    /// reports it as row 4 instead of the binding dropping it unseen.
    #[test]
    fn bytes_that_are_no_item_are_handed_on_as_one_last_piece() {
        let first = envelope(1);
        let mut body = first.clone();
        // A map head that promises one entry and ends.
        body.extend_from_slice(&[0xa1, 0x01]);
        assert_eq!(
            split_sequence(&body),
            alloc::vec![first, alloc::vec![0xa1, 0x01]]
        );
    }

    #[test]
    fn an_installation_secret_is_sent_as_base64url_and_read_back() {
        let secret = [7u8; 32];
        let header = Credential::Install(secret).authorization().unwrap();
        let text = header.strip_prefix("SCE-Install ").unwrap();
        assert_eq!(text.len(), 43, "32 bytes are 43 characters without padding");
        assert!(!text.contains('='));
        assert_eq!(decode_install_secret(text), Some(secret));
        let padded = alloc::format!("{text}=");
        assert_eq!(decode_install_secret(&padded), Some(secret));
        assert_eq!(decode_install_secret("c2hvcnQ"), None, "too short");
        assert_eq!(decode_install_secret("!!"), None, "not base64url");
    }

    #[test]
    fn a_bearer_token_is_sent_under_its_scheme_and_a_certificate_sends_nothing() {
        assert_eq!(
            Credential::Bearer("t0k".to_string()).authorization(),
            Some("Bearer t0k".to_string())
        );
        assert_eq!(Credential::Mtls.authorization(), None);
        assert_eq!(
            alloc::format!("{:?}", Credential::Bearer("secret".to_string())),
            "Bearer(..)"
        );
        let key = Credential::Key(signature::RequestSigner::new(
            sce_rust_crypto::ed25519::KeyPair::from_seed(&[1u8; 32]),
        ));
        assert_eq!(key.authorization(), None, "a key sends no Authorization");
        assert!(key.request_signer().is_some());
        assert_eq!(alloc::format!("{key:?}"), "Key(..)");
    }

    #[cfg(feature = "https")]
    #[test]
    fn two_installation_secrets_drawn_are_two() {
        let a = draw_install_secret().unwrap();
        let b = draw_install_secret().unwrap();
        assert_ne!(a, b);
        assert_ne!(install_digest(&a), install_digest(&b));
        assert_eq!(install_digest(&a), install_digest(&a));
    }

    #[cfg(feature = "https")]
    #[test]
    fn two_epochs_drawn_are_two_and_each_names_an_incarnation() {
        let a = draw_epoch().unwrap();
        let b = draw_epoch().unwrap();
        assert_ne!(a, b);
        assert!(is_epoch(&a), "{a}");
        assert!(is_epoch(&b), "{b}");
        assert!(is_epoch("0123456789abcdef0123456789abcdef"));
        assert!(
            !is_epoch("0123456789ABCDEF0123456789abcdef"),
            "lowercase only"
        );
        assert!(!is_epoch(&a[1..]), "thirty-one digits");
        assert!(!is_epoch(&alloc::format!("{a}0")), "thirty-three digits");
        assert!(!is_epoch("0123456789abcdef0123456789abcdeg"));
    }

    #[test]
    fn retry_after_is_read_in_seconds_or_as_a_date() {
        let now = UNIX_EPOCH + Duration::from_secs(784_111_777);
        assert_eq!(retry_after("120", now), Some(Duration::from_secs(120)));
        assert_eq!(retry_after(" 0 ", now), Some(Duration::ZERO));
        // RFC 9110's example date is 784111777 seconds after the epoch.
        assert_eq!(
            retry_after("Sun, 06 Nov 1994 08:49:47 GMT", now),
            Some(Duration::from_secs(10))
        );
        assert_eq!(
            retry_after("Sun, 06 Nov 1994 08:49:27 GMT", now),
            Some(Duration::ZERO),
            "a date already past asks for no wait"
        );
        assert_eq!(imf_fixdate("Thu, 01 Jan 1970 00:00:00 GMT"), Some(0));
        assert_eq!(
            imf_fixdate("Tue, 29 Feb 2000 00:00:00 GMT"),
            Some(951_782_400)
        );
        for bad in [
            "",
            "-1",
            "soon",
            "Sun, 06 Nov 1994 08:49:37 UTC",
            "Sunday, 06-Nov-94 08:49:37 GMT",
            "Sun, 06 Nov 1994 24:00:00 GMT",
        ] {
            assert_eq!(retry_after(bad, now), None, "{bad:?}");
        }
    }

    #[test]
    fn a_response_header_is_found_whatever_its_case() {
        let response = HttpsResponse {
            status: 200,
            headers: alloc::vec![("sce-mesh-first".to_string(), "4".to_string())],
            body: Vec::new(),
        };
        assert_eq!(response.header(FIRST_HEADER), Some("4"));
        assert_eq!(response.header("Retry-After"), None);
    }
}
