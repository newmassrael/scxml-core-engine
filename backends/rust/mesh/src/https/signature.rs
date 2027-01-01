// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! Message signatures of the HTTPS binding (SCE_MESH.md section 22.9, ADR 0109 D9): HTTP Message
//! Signatures (RFC 9421) with Ed25519, over a body bound by its digest (RFC 9530), so that what a
//! server sent is told from what an intermediary that reads the exchange (a proxy that inspects
//! TLS) wrote, and what a client sent is proved by a key no such intermediary holds.
//!
//! Two signatures, each under the label `sce`, with `alg="ed25519"` and `tag="sce-mesh-1"`:
//!
//! * **A response** of status `200`, signed by the server's `sign:` key and verified by a client
//!   under `verify:` against its trust set, the key chosen by `keyid`: `@status`,
//!   `content-digest`, `sce-mesh-epoch`, `sce-mesh-first`, `sce-mesh-fresh` and
//!   `sce-mesh-untaken` when the response carries them, and of the request it answers (`;req`) `@method`, `@target-uri`,
//!   `content-digest` when that request carried one, `sce-mesh-ack` and `sce-mesh-nonce`. The
//!   nonce is 16 random bytes the client draws for each exchange, so a response answers one
//!   request and no other; the request's digest binds it to the body that request carried, the
//!   cursors of its subscriptions among it (docs/adr/0152, D3), so that a response is taken as
//!   the answer to no other body. A `401` that refuses a request
//!   for its freshness (docs/adr/0117, D4) is signed as a `200` is, over `@status`,
//!   `content-digest`, the `sce-mesh-fresh` it gives, and the same components of the request.
//! * **A request** of the `key` authenticator, signed by the client's key and verified by the
//!   server against the key its name is pinned to: `@method`, `@target-uri`, `content-digest`,
//!   `sce-mesh-ack`, `sce-mesh-epoch` and `sce-mesh-fresh` when the request carries them,
//!   `sce-mesh-hold-ms` and `sce-mesh-nonce`, with `created`; `keyid` is the key's COSE key
//!   thumbprint (RFC 9679) in base64url. The key itself travels in `Sce-Mesh-Key`, as the
//!   `COSE_Key` its thumbprint digests, for a server that has not pinned the name yet.
//!
//! What a signature covers is fixed by this profile and by what the message carries, never read
//! from the message: a verifier builds the list it expects and refuses a signature that covers
//! another. Both lists come from one table ([`TABLE`], docs/adr/0113 D4), a row for every field the
//! binding defines and a party acts on, with the signature that covers it and when: the
//! incarnation an exchange is made under (`If-Match`) and an instance's low-water mark
//! (`Sce-Mesh-Mark`) in a request, that it may be taken in part (`Sce-Mesh-Partial`) and what an
//! answer to it says was not (`Sce-Mesh-Untaken`; docs/adr/0248, D5), the incarnation a join is
//! offered (`ETag`) in a response, and the fence's `412` signed as a `200` is, over its status and the request it answers. The structured fields (RFC 8941) are read and written here as far as the profile
//! needs, and the signature base is RFC 9421's, so that any implementation of the RFC makes and
//! checks the same bytes (Appendix B.2.6 is held below).
//!
//! **The blob routes** (SCE_MESH.md section 22.10; docs/adr/0153, D6) carry other fields, so they
//! are signed by a table of their own ([`BLOB_TABLE`]) under a tag of their own ([`BLOB_TAG`]):
//! neither kind of message is ever read as the other. A request of them is a [`BlobAsk`].

use alloc::string::{String, ToString};
use alloc::vec::Vec;
use core::fmt;

use base64::engine::general_purpose::{STANDARD, STANDARD_NO_PAD, URL_SAFE_NO_PAD};
use base64::Engine as _;
use sha2::{Digest, Sha256};

use sce_rust_crypto::cose::{
    cose_key_ed25519_required, ed25519_of_cose_key, thumbprint_ed25519, TrustedKey,
};
use sce_rust_crypto::ed25519::{self, KeyPair, PUBLIC_KEY_BYTES};
use sce_rust_crypto::random::RandomSource;

use super::blobs::{
    BlobMethod, CONTENT_LENGTH_HEADER, CONTENT_RANGE_HEADER, RANGE_HEADER, REPR_DIGEST_HEADER,
};
use super::freshness::FRESH_HEADER;
use super::{
    RequestMethod, ACK_HEADER, EPOCH_HEADER, ETAG_HEADER, FIRST_HEADER, HOLD_HEADER,
    IF_MATCH_HEADER, JOINING_HEADER, MARK_HEADER, PARTIAL_HEADER, UNTAKEN_HEADER,
};

/// The field that names what a signature covers and how (RFC 9421 section 4.1).
pub const SIGNATURE_INPUT_HEADER: &str = "Signature-Input";
/// The field that carries a signature (RFC 9421 section 4.2).
pub const SIGNATURE_HEADER: &str = "Signature";
/// The digest of a message's content (RFC 9530 section 2).
pub const CONTENT_DIGEST_HEADER: &str = "Content-Digest";
/// The request header of the client's nonce: 16 random bytes in base64url without padding.
pub const NONCE_HEADER: &str = "Sce-Mesh-Nonce";
/// The request header that offers the client's public key under the `key` authenticator: the
/// `COSE_Key` its thumbprint digests, in base64url without padding.
pub const KEY_HEADER: &str = "Sce-Mesh-Key";
/// The label both signatures are kept under in the two fields.
pub const LABEL: &str = "sce";
/// The algorithm of RFC 9421 section 3.3.6.
pub const ALGORITHM: &str = "ed25519";
/// The application tag of RFC 9421 section 2.3, which keeps a signature this profile makes from
/// being taken for one another application of the same key makes.
pub const TAG: &str = "sce-mesh-1";
/// The application tag of a message of the blob routes (SCE_MESH.md section 22.10), so that no
/// signature of one is taken for an exchange's.
pub const BLOB_TAG: &str = "sce-mesh-blob-1";
/// The random bytes of a nonce.
pub const NONCE_BYTES: usize = 16;
/// The authentication scheme a `401` of the `key` authenticator names.
pub const KEY_SCHEME: &str = "SCE-Signature";
/// deploy.yaml's `max_skew_ms` when the binding sets none: how far a request's `created` may lie
/// from the server's clock.
pub const DEFAULT_MAX_SKEW_MS: u32 = 300_000;

// ── Structured field values (RFC 8941), as far as the profile reads and writes them ──

/// A bare item (RFC 8941 section 3.3). A decimal is not one the profile reads.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BareItem {
    Integer(i64),
    String(String),
    Token(String),
    Bytes(Vec<u8>),
    Boolean(bool),
}

/// The parameters of an item or an inner list, in order (RFC 8941 section 3.1.2).
pub type Parameters = Vec<(String, BareItem)>;

/// An item and its parameters.
pub type Item = (BareItem, Parameters);

/// A member of a dictionary (RFC 8941 section 3.2): an item, or an inner list with parameters
/// of its own.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Member {
    Item(Item),
    InnerList(Vec<Item>, Parameters),
}

/// A cursor over a structured field's text.
struct Reader<'a> {
    text: &'a [u8],
    at: usize,
}

impl Reader<'_> {
    fn peek(&self) -> Option<u8> {
        self.text.get(self.at).copied()
    }

    fn take(&mut self) -> Option<u8> {
        let byte = self.peek()?;
        self.at += 1;
        Some(byte)
    }

    fn skip_spaces(&mut self) {
        while self.peek() == Some(b' ') {
            self.at += 1;
        }
    }

    fn skip_whitespace(&mut self) {
        while matches!(self.peek(), Some(b' ' | b'\t')) {
            self.at += 1;
        }
    }

    fn key(&mut self) -> Option<String> {
        let first = self.peek()?;
        if !(first.is_ascii_lowercase() || first == b'*') {
            return None;
        }
        let start = self.at;
        while let Some(byte) = self.peek() {
            if byte.is_ascii_lowercase()
                || byte.is_ascii_digit()
                || matches!(byte, b'_' | b'-' | b'.' | b'*')
            {
                self.at += 1;
            } else {
                break;
            }
        }
        Some(String::from_utf8_lossy(&self.text[start..self.at]).into_owned())
    }

    fn bare_item(&mut self) -> Option<BareItem> {
        match self.peek()? {
            b'-' | b'0'..=b'9' => self.integer(),
            b'"' => self.string(),
            b':' => self.bytes(),
            b'?' => self.boolean(),
            byte if byte.is_ascii_alphabetic() || byte == b'*' => self.token(),
            _ => None,
        }
    }

    fn integer(&mut self) -> Option<BareItem> {
        let negative = self.peek() == Some(b'-');
        if negative {
            self.at += 1;
        }
        let start = self.at;
        while self.peek().is_some_and(|byte| byte.is_ascii_digit()) {
            self.at += 1;
        }
        let digits = self.at - start;
        // RFC 8941 section 3.3.1: at most fifteen digits; a `.` would make it a decimal.
        if digits == 0 || digits > 15 || self.peek() == Some(b'.') {
            return None;
        }
        let magnitude: i64 = core::str::from_utf8(&self.text[start..self.at])
            .ok()?
            .parse()
            .ok()?;
        Some(BareItem::Integer(if negative {
            -magnitude
        } else {
            magnitude
        }))
    }

    fn string(&mut self) -> Option<BareItem> {
        self.take()?;
        let mut out = String::new();
        loop {
            match self.take()? {
                b'\\' => match self.take()? {
                    escaped @ (b'"' | b'\\') => out.push(char::from(escaped)),
                    _ => return None,
                },
                b'"' => return Some(BareItem::String(out)),
                byte @ 0x20..=0x7e => out.push(char::from(byte)),
                _ => return None,
            }
        }
    }

    fn token(&mut self) -> Option<BareItem> {
        let start = self.at;
        self.at += 1;
        while let Some(byte) = self.peek() {
            let tchar = byte.is_ascii_alphanumeric()
                || matches!(
                    byte,
                    b'!' | b'#'
                        | b'$'
                        | b'%'
                        | b'&'
                        | b'\''
                        | b'*'
                        | b'+'
                        | b'-'
                        | b'.'
                        | b'^'
                        | b'_'
                        | b'`'
                        | b'|'
                        | b'~'
                        | b':'
                        | b'/'
                );
            if !tchar {
                break;
            }
            self.at += 1;
        }
        Some(BareItem::Token(
            String::from_utf8_lossy(&self.text[start..self.at]).into_owned(),
        ))
    }

    fn bytes(&mut self) -> Option<BareItem> {
        self.take()?;
        let start = self.at;
        while let Some(byte) = self.peek() {
            if byte == b':' {
                break;
            }
            if !(byte.is_ascii_alphanumeric() || matches!(byte, b'+' | b'/' | b'=')) {
                return None;
            }
            self.at += 1;
        }
        let encoded = &self.text[start..self.at];
        self.take()?;
        // RFC 8941 section 4.2.7: a parser does not fail on absent `=` padding.
        let unpadded: &[u8] = {
            let mut end = encoded.len();
            while end > 0 && encoded[end - 1] == b'=' {
                end -= 1;
            }
            &encoded[..end]
        };
        STANDARD_NO_PAD.decode(unpadded).ok().map(BareItem::Bytes)
    }

    fn boolean(&mut self) -> Option<BareItem> {
        self.take()?;
        match self.take()? {
            b'1' => Some(BareItem::Boolean(true)),
            b'0' => Some(BareItem::Boolean(false)),
            _ => None,
        }
    }

    fn parameters(&mut self) -> Option<Parameters> {
        let mut parameters: Parameters = Vec::new();
        while self.peek() == Some(b';') {
            self.at += 1;
            self.skip_spaces();
            let key = self.key()?;
            let value = if self.peek() == Some(b'=') {
                self.at += 1;
                self.bare_item()?
            } else {
                BareItem::Boolean(true)
            };
            // RFC 8941 section 4.2.3.2: a repeated key keeps its first place and its last value.
            match parameters.iter_mut().find(|(held, _)| *held == key) {
                Some(slot) => slot.1 = value,
                None => parameters.push((key, value)),
            }
        }
        Some(parameters)
    }

    fn item(&mut self) -> Option<Item> {
        let bare = self.bare_item()?;
        Some((bare, self.parameters()?))
    }

    fn inner_list(&mut self) -> Option<Member> {
        self.take()?;
        let mut items = Vec::new();
        loop {
            self.skip_spaces();
            if self.peek()? == b')' {
                self.at += 1;
                return Some(Member::InnerList(items, self.parameters()?));
            }
            items.push(self.item()?);
            if !matches!(self.peek()?, b' ' | b')') {
                return None;
            }
        }
    }
}

/// The members of a dictionary field (RFC 8941 section 4.2.2), in order; `None` for a text that
/// is not one. Several field lines are one field, joined by `", "` first.
pub fn parse_dictionary(text: &str) -> Option<Vec<(String, Member)>> {
    let mut reader = Reader {
        text: text.as_bytes(),
        at: 0,
    };
    reader.skip_spaces();
    let mut members: Vec<(String, Member)> = Vec::new();
    while reader.peek().is_some() {
        let key = reader.key()?;
        let member = if reader.peek() == Some(b'=') {
            reader.at += 1;
            if reader.peek()? == b'(' {
                reader.inner_list()?
            } else {
                Member::Item(reader.item()?)
            }
        } else {
            Member::Item((BareItem::Boolean(true), reader.parameters()?))
        };
        match members.iter_mut().find(|(held, _)| *held == key) {
            Some(slot) => slot.1 = member,
            None => members.push((key, member)),
        }
        reader.skip_whitespace();
        if reader.peek().is_none() {
            break;
        }
        if reader.take()? != b',' {
            return None;
        }
        reader.skip_whitespace();
        // A comma is followed by a member: a trailing comma, which ends the text, is refused.
        reader.peek()?;
    }
    Some(members)
}

fn serialize_bare_item(item: &BareItem, out: &mut String) {
    match item {
        BareItem::Integer(value) => out.push_str(&value.to_string()),
        BareItem::String(text) => {
            out.push('"');
            for c in text.chars() {
                if matches!(c, '"' | '\\') {
                    out.push('\\');
                }
                out.push(c);
            }
            out.push('"');
        }
        BareItem::Token(token) => out.push_str(token),
        BareItem::Bytes(bytes) => {
            out.push(':');
            out.push_str(&STANDARD.encode(bytes));
            out.push(':');
        }
        BareItem::Boolean(value) => out.push_str(if *value { "?1" } else { "?0" }),
    }
}

fn serialize_parameters(parameters: &Parameters, out: &mut String) {
    for (key, value) in parameters {
        out.push(';');
        out.push_str(key);
        if *value != BareItem::Boolean(true) {
            out.push('=');
            serialize_bare_item(value, out);
        }
    }
}

/// The serialization of an inner list (RFC 8941 section 4.1.1.1): what the `@signature-params`
/// line of a signature base holds (RFC 9421 section 2.3).
pub fn serialize_inner_list(items: &[Item], parameters: &Parameters) -> String {
    let mut out = String::from("(");
    for (at, (bare, item_parameters)) in items.iter().enumerate() {
        if at > 0 {
            out.push(' ');
        }
        serialize_bare_item(bare, &mut out);
        serialize_parameters(item_parameters, &mut out);
    }
    out.push(')');
    serialize_parameters(parameters, &mut out);
    out
}

// ── The signature base (RFC 9421 section 2.5) ──

/// A component a signature covers (RFC 9421 section 2): a derived component (`@method`) or a
/// field by its name in lower case, and whether it is read from the request a response answers
/// (`;req`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Component {
    pub name: String,
    pub req: bool,
}

impl Component {
    /// The component `name` of the message itself.
    pub fn of(name: &str) -> Self {
        Component {
            name: name.to_ascii_lowercase(),
            req: false,
        }
    }

    /// The component `name` of the request a response answers.
    pub fn of_request(name: &str) -> Self {
        Component {
            name: name.to_ascii_lowercase(),
            req: true,
        }
    }

    /// Its component identifier, as a signature's inner list names it.
    pub fn identifier(&self) -> Item {
        let parameters = if self.req {
            alloc::vec![("req".to_string(), BareItem::Boolean(true))]
        } else {
            Vec::new()
        };
        (BareItem::String(self.name.clone()), parameters)
    }
}

/// The signature base of RFC 9421 section 2.5: a line of each covered component and its value,
/// in the order covered, then the `@signature-params` line, `signature_params` being the
/// serialization of the inner list of the covered components with the signature's parameters.
pub fn signature_base(covered: &[(Component, String)], signature_params: &str) -> String {
    let mut base = String::new();
    for (component, value) in covered {
        let (bare, parameters) = component.identifier();
        serialize_bare_item(&bare, &mut base);
        serialize_parameters(&parameters, &mut base);
        base.push_str(": ");
        base.push_str(value);
        base.push('\n');
    }
    base.push_str("\"@signature-params\": ");
    base.push_str(signature_params);
    base
}

/// The value of the field `name` among `headers`, compared without regard to case: every line of
/// it, each trimmed, joined by `", "` (RFC 9421 section 2.1). `None` when there is none.
pub fn field_value(headers: &[(String, String)], name: &str) -> Option<String> {
    let lines: Vec<&str> = headers
        .iter()
        .filter(|(key, _)| key.eq_ignore_ascii_case(name))
        .map(|(_, value)| value.trim())
        .collect();
    (!lines.is_empty()).then(|| lines.join(", "))
}

// ── What the profile signs ──

/// The `Content-Digest` of a body (RFC 9530): its SHA-256, as the dictionary member `sha-256`.
pub fn content_digest(body: &[u8]) -> String {
    digest_field(&Sha256::digest(body).into())
}

/// The `Content-Digest` or the `Repr-Digest` (RFC 9530) of bytes whose SHA-256 is `sha256`.
pub fn digest_field(sha256: &[u8; 32]) -> String {
    let mut value = String::from("sha-256=");
    serialize_bare_item(&BareItem::Bytes(sha256.to_vec()), &mut value);
    value
}

/// The SHA-256 a `Content-Digest` or a `Repr-Digest` holds. Another algorithm beside it is passed
/// over; a value without `sha-256` is not one the profile takes.
pub fn sha256_of_field(field: &str) -> Option<[u8; 32]> {
    parse_dictionary(field)?
        .into_iter()
        .find_map(|(key, member)| match member {
            Member::Item((BareItem::Bytes(digest), _)) if key == "sha-256" => {
                digest.try_into().ok()
            }
            _ => None,
        })
}

/// Whether `field`, a `Content-Digest` value, holds the SHA-256 of `body` ([`sha256_of_field`]).
pub fn digest_matches(field: &str, body: &[u8]) -> bool {
    sha256_of_field(field).is_some_and(|digest| digest == <[u8; 32]>::from(Sha256::digest(body)))
}

/// A fresh nonce of [`NONCE_BYTES`] from `random`, in base64url without padding; `None` when the
/// source gave no bytes.
pub fn draw_nonce(random: &mut dyn RandomSource) -> Option<String> {
    let mut bytes = [0u8; NONCE_BYTES];
    random
        .fill(&mut bytes)
        .then(|| URL_SAFE_NO_PAD.encode(bytes))
}

/// The `keyid` of a request signature: the COSE key thumbprint (RFC 9679) of the client's public
/// key, in base64url without padding.
pub fn key_id_of(public_key: &[u8; PUBLIC_KEY_BYTES]) -> String {
    URL_SAFE_NO_PAD.encode(thumbprint_ed25519(public_key))
}

/// The value of `Sce-Mesh-Key` that offers `public_key`: the `COSE_Key` its thumbprint digests,
/// in base64url without padding.
pub fn offered_key(public_key: &[u8; PUBLIC_KEY_BYTES]) -> String {
    URL_SAFE_NO_PAD.encode(cose_key_ed25519_required(public_key))
}

/// The public key a `Sce-Mesh-Key` value offers, when it is exactly what [`offered_key`] writes.
pub fn key_of_offer(text: &str) -> Option<[u8; PUBLIC_KEY_BYTES]> {
    let bytes = URL_SAFE_NO_PAD.decode(text.trim()).ok()?;
    ed25519_of_cose_key(&bytes)
}

/// A target URI (RFC 9110 section 7.1) as both ends of the binding read it for `@target-uri`:
/// the scheme and the host in lower case, the port left out when it is the scheme's own, and an
/// empty path written `/`. `None` for a text that is no absolute `http` or `https` URI.
pub fn normalize_target_uri(uri: &str) -> Option<String> {
    let (scheme, rest) = uri.split_once("://")?;
    let split = rest.find(['/', '?']).unwrap_or(rest.len());
    let (authority, path_and_query) = rest.split_at(split);
    target_uri(scheme, authority, path_and_query)
}

/// [`normalize_target_uri`] of a URI given by its parts, as a server reads them from a request:
/// its scheme, its authority (`Host`, or the `:authority` of HTTP/2) and its path and query.
pub fn target_uri(scheme: &str, authority: &str, path_and_query: &str) -> Option<String> {
    let scheme = scheme.to_ascii_lowercase();
    let default_port = match scheme.as_str() {
        "https" => "443",
        "http" => "80",
        _ => return None,
    };
    let authority = authority.rsplit('@').next().unwrap_or_default();
    let (host, port) = if let Some(literal) = authority.strip_prefix('[') {
        let (host, after) = literal.split_once(']')?;
        let port = match after {
            "" => None,
            colon => Some(colon.strip_prefix(':')?),
        };
        (alloc::format!("[{}]", host.to_ascii_lowercase()), port)
    } else {
        match authority.rsplit_once(':') {
            Some((host, port)) => (host.to_ascii_lowercase(), Some(port)),
            None => (authority.to_ascii_lowercase(), None),
        }
    };
    if host.is_empty() || port.is_some_and(|port| !port.bytes().all(|b| b.is_ascii_digit())) {
        return None;
    }
    let port = port.filter(|port| !port.is_empty() && *port != default_port);
    let path = if path_and_query.is_empty() {
        "/"
    } else {
        path_and_query
    };
    Some(match port {
        Some(port) => alloc::format!("{scheme}://{host}:{port}{path}"),
        None => alloc::format!("{scheme}://{host}{path}"),
    })
}

/// Why a signed message was not taken: the words a refusal is told with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refusal {
    /// No `Content-Digest`, or one that is not the body's.
    Digest,
    /// No signature under the profile's label, or fields that do not read as RFC 8941 says.
    Unsigned,
    /// A signature that covers another list of components, names other parameters, or covers a
    /// field the message lacks.
    Profile,
    /// A `keyid` of no key the verifier holds for the signer.
    UnknownKey,
    /// A `created` further from the verifier's clock than it allows.
    Skew,
    /// The signature does not verify.
    Signature,
}

impl fmt::Display for Refusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Refusal::Digest => "the Content-Digest is absent or not the body's",
            Refusal::Unsigned => "no signature of the binding's profile",
            Refusal::Profile => "a signature that covers other than the profile names",
            Refusal::UnknownKey => "a signature by no key the verifier holds",
            Refusal::Skew => "a signature created too far from the verifier's clock",
            Refusal::Signature => "a signature that does not verify",
        })
    }
}

/// The parts of the request a response answers that its signature covers (`;req`), as the
/// request carried them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Answered {
    /// The request's method.
    pub method: RequestMethod,
    /// The request's target URI, normalized ([`normalize_target_uri`]).
    pub target_uri: String,
    /// The request's `Sce-Mesh-Ack`.
    pub ack: String,
    /// The request's `Sce-Mesh-Nonce`.
    pub nonce: String,
    /// The request's `Content-Digest` (RFC 9530), when it carried one: a request signed under
    /// the `key` authenticator always does, and the response covers it (`content-digest;req`,
    /// docs/adr/0152, D3).
    pub content_digest: Option<String>,
    /// The request's `If-Match`, the incarnation of an instance's membership it was made under
    /// (docs/adr/0113, D4), when it carried one.
    pub if_match: Option<String>,
}

// ── The one table of what is signed (SCE_MESH.md section 22.9; docs/adr/0113, D4) ──

/// A field of the binding that a party acts on: each is a row of [`TABLE`], from which the signer
/// and the verifier both build what a signature covers, and a party reads it through
/// [`Field::read`], so that a field the table does not hold is never read and none is acted on
/// unsigned. RFC 9421 section 7.2.1: a verifier trusts only what was signed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Field {
    /// `@method`, a derived component.
    Method,
    /// `@target-uri`, a derived component.
    TargetUri,
    /// `@status`, a derived component of a response.
    Status,
    /// `Content-Digest`: the body.
    ContentDigest,
    /// `Sce-Mesh-Ack`: what the client acknowledged of its mailbox.
    Ack,
    /// `Sce-Mesh-Epoch`: the incarnation of the mailbox an acknowledgement or a response counts in.
    Epoch,
    /// `Sce-Mesh-First`: the number of a response's first envelope.
    First,
    /// `Sce-Mesh-Fresh`: the value of the freshness step a request signs and an answer gives
    /// (docs/adr/0117, D4).
    Fresh,
    /// `ETag`: the incarnation a join was offered (docs/adr/0113, D4).
    ETag,
    /// `Sce-Mesh-Hold-Ms`: how long a request asks to be held.
    Hold,
    /// `Sce-Mesh-Nonce`: what ties a response to the one request it answers.
    Nonce,
    /// `If-Match`: the incarnation an exchange is made under (docs/adr/0113, D4).
    IfMatch,
    /// `Sce-Mesh-Mark`: an instance's low-water mark (docs/adr/0113, D5).
    Mark,
    /// `Sce-Mesh-Joining`: a join that says a proof of a person follows (docs/adr/0116, D2).
    Joining,
    /// `Sce-Mesh-Partial`: that a request may be taken in part (docs/adr/0248, D5).
    Partial,
    /// `Sce-Mesh-Untaken`: what of the request it answers was not taken in (docs/adr/0248, D5).
    Untaken,
    /// `Content-Length`: the size an upload of a blob declares (docs/adr/0153, D6).
    ContentLength,
    /// `Repr-Digest`: the address of the blob a download hands on, the whole or a range of it.
    ReprDigest,
    /// `Range`: the bytes of a blob a download asks for.
    Range,
    /// `Content-Range`: those it is answered with.
    ContentRange,
}

impl Field {
    /// Its component name (RFC 9421 section 2): the derived component's, or the field's name in
    /// lower case.
    pub const fn name(self) -> &'static str {
        match self {
            Field::Method => "@method",
            Field::TargetUri => "@target-uri",
            Field::Status => "@status",
            Field::ContentDigest => "content-digest",
            Field::Ack => "sce-mesh-ack",
            Field::Epoch => "sce-mesh-epoch",
            Field::First => "sce-mesh-first",
            Field::Fresh => "sce-mesh-fresh",
            Field::ETag => "etag",
            Field::Hold => "sce-mesh-hold-ms",
            Field::Nonce => "sce-mesh-nonce",
            Field::IfMatch => "if-match",
            Field::Mark => "sce-mesh-mark",
            Field::Joining => "sce-mesh-joining",
            Field::Partial => "sce-mesh-partial",
            Field::Untaken => "sce-mesh-untaken",
            Field::ContentLength => "content-length",
            Field::ReprDigest => "repr-digest",
            Field::Range => "range",
            Field::ContentRange => "content-range",
        }
    }

    /// The header that carries it, as the binding spells it; `None` for a derived component.
    pub const fn header(self) -> Option<&'static str> {
        match self {
            Field::Method | Field::TargetUri | Field::Status => None,
            Field::ContentDigest => Some(CONTENT_DIGEST_HEADER),
            Field::Ack => Some(ACK_HEADER),
            Field::Epoch => Some(EPOCH_HEADER),
            Field::First => Some(FIRST_HEADER),
            Field::Fresh => Some(FRESH_HEADER),
            Field::ETag => Some(ETAG_HEADER),
            Field::Hold => Some(HOLD_HEADER),
            Field::Nonce => Some(NONCE_HEADER),
            Field::IfMatch => Some(IF_MATCH_HEADER),
            Field::Mark => Some(MARK_HEADER),
            Field::Joining => Some(JOINING_HEADER),
            Field::Partial => Some(PARTIAL_HEADER),
            Field::Untaken => Some(UNTAKEN_HEADER),
            Field::ContentLength => Some(CONTENT_LENGTH_HEADER),
            Field::ReprDigest => Some(REPR_DIGEST_HEADER),
            Field::Range => Some(RANGE_HEADER),
            Field::ContentRange => Some(CONTENT_RANGE_HEADER),
        }
    }

    /// Its value among the fields `field` reads by name; `None` when the message does not carry
    /// it, and for a derived component, which no header carries.
    pub fn read(self, field: &dyn Fn(&str) -> Option<String>) -> Option<String> {
        self.header().and_then(field)
    }
}

/// Which message's signature covers a row of [`TABLE`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Signer {
    /// A request's, under the `key` authenticator.
    Request,
    /// A response's, under `sign:`.
    Response,
}

/// When a row of [`TABLE`] is covered.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum When {
    /// By every signature of its signer.
    Always,
    /// When the message (for a row of the request a response answers, that request) carries it:
    /// a signature covers what its message carries and a verifier expects exactly that, so a
    /// field added to or taken from a signed message is refused either way.
    Carried,
}

/// One row of [`TABLE`]: the field, the signature that covers it, whether it is read from the
/// request a response answers (`;req`), and when it is covered.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Row {
    pub signer: Signer,
    pub field: Field,
    pub of_request: bool,
    pub when: When,
}

/// Every field the binding defines and a party acts on, in the order each signature covers them
/// (SCE_MESH.md section 22.9; docs/adr/0113, D4). A request is signed over its method, target,
/// body, acknowledgement, numbering, hold and nonce, the value of the freshness step it carries
/// (docs/adr/0117, D4), the incarnation it is made under, the low-water mark it carries and
/// whether it may be taken in part; an answer that changes what the client holds (`200`, and the
/// fence's `412`) over its status, its body, what it numbers, offers or did not take in, and the
/// request it answers, the body and the incarnation that request named included.
pub const TABLE: &[Row] = &[
    Row {
        signer: Signer::Response,
        field: Field::Status,
        of_request: false,
        when: When::Always,
    },
    Row {
        signer: Signer::Response,
        field: Field::ContentDigest,
        of_request: false,
        when: When::Always,
    },
    Row {
        signer: Signer::Response,
        field: Field::Epoch,
        of_request: false,
        when: When::Carried,
    },
    Row {
        signer: Signer::Response,
        field: Field::First,
        of_request: false,
        when: When::Carried,
    },
    Row {
        signer: Signer::Response,
        field: Field::Fresh,
        of_request: false,
        when: When::Carried,
    },
    Row {
        signer: Signer::Response,
        field: Field::ETag,
        of_request: false,
        when: When::Carried,
    },
    Row {
        signer: Signer::Response,
        field: Field::Untaken,
        of_request: false,
        when: When::Carried,
    },
    Row {
        signer: Signer::Response,
        field: Field::Method,
        of_request: true,
        when: When::Always,
    },
    Row {
        signer: Signer::Response,
        field: Field::TargetUri,
        of_request: true,
        when: When::Always,
    },
    Row {
        signer: Signer::Response,
        field: Field::ContentDigest,
        of_request: true,
        when: When::Carried,
    },
    Row {
        signer: Signer::Response,
        field: Field::Ack,
        of_request: true,
        when: When::Always,
    },
    Row {
        signer: Signer::Response,
        field: Field::Nonce,
        of_request: true,
        when: When::Always,
    },
    Row {
        signer: Signer::Response,
        field: Field::IfMatch,
        of_request: true,
        when: When::Carried,
    },
    Row {
        signer: Signer::Request,
        field: Field::Method,
        of_request: false,
        when: When::Always,
    },
    Row {
        signer: Signer::Request,
        field: Field::TargetUri,
        of_request: false,
        when: When::Always,
    },
    Row {
        signer: Signer::Request,
        field: Field::ContentDigest,
        of_request: false,
        when: When::Always,
    },
    Row {
        signer: Signer::Request,
        field: Field::Ack,
        of_request: false,
        when: When::Always,
    },
    Row {
        signer: Signer::Request,
        field: Field::Epoch,
        of_request: false,
        when: When::Carried,
    },
    Row {
        signer: Signer::Request,
        field: Field::Fresh,
        of_request: false,
        when: When::Carried,
    },
    Row {
        signer: Signer::Request,
        field: Field::Hold,
        of_request: false,
        when: When::Always,
    },
    Row {
        signer: Signer::Request,
        field: Field::Nonce,
        of_request: false,
        when: When::Always,
    },
    Row {
        signer: Signer::Request,
        field: Field::IfMatch,
        of_request: false,
        when: When::Carried,
    },
    Row {
        signer: Signer::Request,
        field: Field::Mark,
        of_request: false,
        when: When::Carried,
    },
    Row {
        signer: Signer::Request,
        field: Field::Joining,
        of_request: false,
        when: When::Carried,
    },
    Row {
        signer: Signer::Request,
        field: Field::Partial,
        of_request: false,
        when: When::Carried,
    },
];

/// Every field the blob routes define and a party acts on (SCE_MESH.md section 22.10;
/// docs/adr/0153, D6), in the order each signature covers them. A request is signed over its method
/// and target, the digest and the length of what it uploads, the range it asks for, the freshness
/// value, the incarnation it is made under and its nonce; an answer over its status, the digest of
/// its own body or of the blob whose bytes follow, the range they are, and the request it answers.
pub const BLOB_TABLE: &[Row] = &[
    Row {
        signer: Signer::Response,
        field: Field::Status,
        of_request: false,
        when: When::Always,
    },
    Row {
        signer: Signer::Response,
        field: Field::ContentDigest,
        of_request: false,
        when: When::Carried,
    },
    Row {
        signer: Signer::Response,
        field: Field::ReprDigest,
        of_request: false,
        when: When::Carried,
    },
    Row {
        signer: Signer::Response,
        field: Field::ContentRange,
        of_request: false,
        when: When::Carried,
    },
    Row {
        signer: Signer::Response,
        field: Field::ETag,
        of_request: false,
        when: When::Carried,
    },
    Row {
        signer: Signer::Response,
        field: Field::Fresh,
        of_request: false,
        when: When::Carried,
    },
    Row {
        signer: Signer::Response,
        field: Field::Method,
        of_request: true,
        when: When::Always,
    },
    Row {
        signer: Signer::Response,
        field: Field::TargetUri,
        of_request: true,
        when: When::Always,
    },
    Row {
        signer: Signer::Response,
        field: Field::ContentDigest,
        of_request: true,
        when: When::Carried,
    },
    Row {
        signer: Signer::Response,
        field: Field::Range,
        of_request: true,
        when: When::Carried,
    },
    Row {
        signer: Signer::Response,
        field: Field::Nonce,
        of_request: true,
        when: When::Always,
    },
    Row {
        signer: Signer::Response,
        field: Field::IfMatch,
        of_request: true,
        when: When::Carried,
    },
    Row {
        signer: Signer::Request,
        field: Field::Method,
        of_request: false,
        when: When::Always,
    },
    Row {
        signer: Signer::Request,
        field: Field::TargetUri,
        of_request: false,
        when: When::Always,
    },
    Row {
        signer: Signer::Request,
        field: Field::ContentDigest,
        of_request: false,
        when: When::Carried,
    },
    Row {
        signer: Signer::Request,
        field: Field::ContentLength,
        of_request: false,
        when: When::Carried,
    },
    Row {
        signer: Signer::Request,
        field: Field::Range,
        of_request: false,
        when: When::Carried,
    },
    Row {
        signer: Signer::Request,
        field: Field::Fresh,
        of_request: false,
        when: When::Carried,
    },
    Row {
        signer: Signer::Request,
        field: Field::Nonce,
        of_request: false,
        when: When::Always,
    },
    Row {
        signer: Signer::Request,
        field: Field::IfMatch,
        of_request: false,
        when: When::Carried,
    },
];

/// One kind of message the binding signs: the tag its signatures name, and the table of what they
/// cover.
#[derive(Clone, Copy)]
struct Profile {
    tag: &'static str,
    table: &'static [Row],
}

/// An exchange and its answer.
const EXCHANGE: Profile = Profile {
    tag: TAG,
    table: TABLE,
};

/// A request of a blob route and its answer.
const BLOBS: Profile = Profile {
    tag: BLOB_TAG,
    table: BLOB_TABLE,
};

/// The statuses a response is signed with: the answers that change what the client holds
/// (docs/adr/0113, D4). Any other is to a client that verifies no more than an exchange that
/// failed at the transport.
pub const SIGNED_STATUSES: [u16; 3] = [200, 401, 412];

impl Profile {
    /// The components `signer`'s signature covers, in the table's order; `carried` says whether the
    /// message carries a field, or, of a row read from the request a response answers, whether that
    /// request does.
    fn components(self, signer: Signer, carried: &dyn Fn(Field, bool) -> bool) -> Vec<Component> {
        self.table
            .iter()
            .filter(|row| row.signer == signer)
            .filter(|row| match row.when {
                When::Always => true,
                When::Carried => carried(row.field, row.of_request),
            })
            .map(|row| {
                if row.of_request {
                    Component::of_request(row.field.name())
                } else {
                    Component::of(row.field.name())
                }
            })
            .collect()
    }

    /// The field of the table whose component name is `name`.
    fn field_named(self, name: &str) -> Option<Field> {
        self.table
            .iter()
            .map(|row| row.field)
            .find(|field| field.name() == name)
    }

    /// The components a response covers, given what it carries (`field`) and what the request it
    /// answers does (`asked`).
    fn response_components(
        self,
        field: &dyn Fn(&str) -> Option<String>,
        asked: &dyn Fn(Field) -> Option<String>,
    ) -> Vec<Component> {
        self.components(Signer::Response, &|row, of_request| {
            if of_request {
                asked(row).is_some()
            } else {
                row.read(field).is_some()
            }
        })
    }

    /// The values of a response's `components`: its status, its fields as `field` reads them, and
    /// those of the request it answers. `None` when one is absent.
    fn response_values(
        self,
        components: Vec<Component>,
        status: u16,
        field: &dyn Fn(&str) -> Option<String>,
        asked: &dyn Fn(Field) -> Option<String>,
    ) -> Option<Vec<(Component, String)>> {
        components
            .into_iter()
            .map(|component| {
                let named = self.field_named(&component.name)?;
                let value = match (named, component.req) {
                    (Field::Status, false) => Some(status.to_string()),
                    (named, true) => asked(named),
                    (named, false) => named.read(field),
                }?;
                Some((component, value))
            })
            .collect()
    }

    /// The components a request covers, each with its value, given what the request carries
    /// (`value`): `None` when it lacks one its signature always covers.
    fn request_values(
        self,
        value: &dyn Fn(Field) -> Option<String>,
    ) -> Option<Vec<(Component, String)>> {
        self.components(Signer::Request, &|row, _| value(row).is_some())
            .into_iter()
            .map(|component| {
                let value = value(self.field_named(&component.name)?)?;
                Some((component, value))
            })
            .collect()
    }
}

/// The value of a component of the request `answered` sums up: `@method` and `@target-uri`
/// derived, and the fields it carried.
fn answered_value(answered: &Answered, field: Field) -> Option<String> {
    match field {
        Field::Method => Some(answered.method.name().to_string()),
        Field::TargetUri => Some(answered.target_uri.clone()),
        Field::Ack => Some(answered.ack.clone()),
        Field::Nonce => Some(answered.nonce.clone()),
        Field::ContentDigest => answered.content_digest.clone(),
        Field::IfMatch => answered.if_match.clone(),
        _ => None,
    }
}

/// The value of a component of an exchange's request of `method` to `target_uri` whose fields
/// `field` reads.
fn exchange_value(
    method: RequestMethod,
    target_uri: &str,
    field: &dyn Fn(&str) -> Option<String>,
    of: Field,
) -> Option<String> {
    match of {
        Field::Method => Some(method.name().to_string()),
        Field::TargetUri => Some(target_uri.to_string()),
        of => of.read(field),
    }
}

/// A request of a blob route as its signature and that of its answer cover it (docs/adr/0153, D6):
/// what its method, its target and its headers say of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BlobAsk {
    pub method: BlobMethod,
    /// The request's target URI, normalized ([`normalize_target_uri`]).
    pub target_uri: String,
    /// Its headers; one that [`BLOB_TABLE`] does not name is not read.
    pub headers: Vec<(String, String)>,
}

impl BlobAsk {
    /// What the request says in `field`. The length is an upload's alone: what stands between the
    /// two ends may write `Content-Length: 0` on a request that has no body.
    pub fn value(&self, field: Field) -> Option<String> {
        match field {
            Field::Method => Some(self.method.name().to_string()),
            Field::TargetUri => Some(self.target_uri.clone()),
            Field::ContentLength if self.method != BlobMethod::Upload => None,
            field => field.read(&|name| field_value(&self.headers, name)),
        }
    }
}

/// The two fields that carry a signature of `base` by `key` under [`LABEL`]: `Signature-Input`
/// with `signature_params`, and `Signature`.
fn signature_fields(
    key: &KeyPair,
    covered: &[(Component, String)],
    signature_params: &str,
) -> [(String, String); 2] {
    let signature = key.sign(signature_base(covered, signature_params).as_bytes());
    carrying(signature_params, &signature)
}

/// The two fields that carry `signature`, made over a base whose `@signature-params` line is
/// `signature_params`, under [`LABEL`]: `Signature-Input` and `Signature`.
fn carrying(signature_params: &str, signature: &[u8]) -> [(String, String); 2] {
    let mut value = alloc::format!("{LABEL}=");
    serialize_bare_item(&BareItem::Bytes(signature.to_vec()), &mut value);
    [
        (
            SIGNATURE_INPUT_HEADER.to_string(),
            alloc::format!("{LABEL}={signature_params}"),
        ),
        (SIGNATURE_HEADER.to_string(), value),
    ]
}

/// A signature as a message carries it under [`LABEL`]: what its inner list covers, its
/// parameters, and its bytes.
struct Carried {
    items: Vec<Item>,
    parameters: Parameters,
    signature: Vec<u8>,
}

impl Carried {
    /// The signature `field` finds under [`LABEL`], or why there is none.
    fn read(field: &dyn Fn(&str) -> Option<String>) -> Result<Carried, Refusal> {
        let input = field(SIGNATURE_INPUT_HEADER)
            .and_then(|text| parse_dictionary(&text))
            .ok_or(Refusal::Unsigned)?;
        let signatures = field(SIGNATURE_HEADER)
            .and_then(|text| parse_dictionary(&text))
            .ok_or(Refusal::Unsigned)?;
        let Some((_, Member::InnerList(items, parameters))) =
            input.into_iter().find(|(key, _)| key == LABEL)
        else {
            return Err(Refusal::Unsigned);
        };
        let Some((_, Member::Item((BareItem::Bytes(signature), _)))) =
            signatures.into_iter().find(|(key, _)| key == LABEL)
        else {
            return Err(Refusal::Unsigned);
        };
        Ok(Carried {
            items,
            parameters,
            signature,
        })
    }

    /// Whether it covers exactly `expected`, in that order.
    fn covers(&self, expected: &[Component]) -> bool {
        self.items.len() == expected.len()
            && self
                .items
                .iter()
                .zip(expected)
                .all(|(item, component)| *item == component.identifier())
    }

    /// The parameter `name`, which must be there once.
    fn parameter(&self, name: &str) -> Option<&BareItem> {
        self.parameters
            .iter()
            .find(|(key, _)| key == name)
            .map(|(_, value)| value)
    }

    /// Whether its parameters are exactly `names`, in any order, with `alg` the one algorithm and
    /// `tag` the one of `profile`.
    fn parameters_are(&self, profile: Profile, names: &[&str]) -> bool {
        self.parameters.len() == names.len()
            && names.iter().all(|name| self.parameter(name).is_some())
            && self.parameter("alg") == Some(&BareItem::String(ALGORITHM.to_string()))
            && self.parameter("tag") == Some(&BareItem::String(profile.tag.to_string()))
    }

    /// The `keyid` parameter's text.
    fn key_id(&self) -> Result<&str, Refusal> {
        match self.parameter("keyid") {
            Some(BareItem::String(id)) => Ok(id.as_str()),
            _ => Err(Refusal::Profile),
        }
    }

    /// Whether `public_key` made it over `covered`.
    fn verifies(
        &self,
        public_key: &[u8; PUBLIC_KEY_BYTES],
        covered: &[(Component, String)],
    ) -> bool {
        let params = serialize_inner_list(&self.items, &self.parameters);
        ed25519::verify(
            public_key,
            signature_base(covered, &params).as_bytes(),
            &self.signature,
        )
    }
}

/// What a server's response signature is made of: the key a client's trust set knows by
/// `key_id`, a `sign` key of the server's host (docs/SCE_HOST_FEATURES.md section 13).
#[derive(Clone, PartialEq, Eq)]
pub struct ResponseSigner {
    key_id: String,
    key: KeyPair,
}

impl fmt::Debug for ResponseSigner {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ResponseSigner")
            .field("key_id", &self.key_id)
            .field("key", &self.key)
            .finish()
    }
}

impl ResponseSigner {
    /// The signer of the key `key`, known to clients as `key_id`.
    pub fn new(key_id: impl Into<String>, key: KeyPair) -> Self {
        ResponseSigner {
            key_id: key_id.into(),
            key,
        }
    }

    /// The id clients know the key by.
    pub fn key_id(&self) -> &str {
        &self.key_id
    }

    /// The `Signature-Input` and `Signature` of a `200` whose `Content-Digest`, `Sce-Mesh-Epoch`,
    /// `Sce-Mesh-First` (when it carries one) and `Sce-Mesh-Fresh` (when it carries one) are
    /// given, answering `answered`.
    pub fn sign(
        &self,
        content_digest: &str,
        epoch: &str,
        first: Option<&str>,
        fresh: Option<&str>,
        answered: &Answered,
    ) -> [(String, String); 2] {
        let mut headers = alloc::vec![
            (
                CONTENT_DIGEST_HEADER.to_string(),
                content_digest.to_string()
            ),
            (EPOCH_HEADER.to_string(), epoch.to_string()),
        ];
        if let Some(first) = first {
            headers.push((FIRST_HEADER.to_string(), first.to_string()));
        }
        if let Some(fresh) = fresh {
            headers.push((FRESH_HEADER.to_string(), fresh.to_string()));
        }
        self.sign_answer(200, &headers, answered)
            .expect("a 200 carries every field its signature covers")
    }

    /// The `Signature-Input` and `Signature` of a `401` that refuses a request for its freshness
    /// (docs/adr/0117, D4) and gives the present value `fresh`, whose `Content-Digest` is given,
    /// answering `answered`.
    pub fn sign_refusal(
        &self,
        content_digest: &str,
        fresh: &str,
        answered: &Answered,
    ) -> [(String, String); 2] {
        // docs/adr/0117, D4: a refusal changes what the client signs, so it is signed as a `200`
        // is, over its status, its body's digest, the value it gives and the request it answers.
        let headers = alloc::vec![
            (
                CONTENT_DIGEST_HEADER.to_string(),
                content_digest.to_string()
            ),
            (FRESH_HEADER.to_string(), fresh.to_string()),
        ];
        self.sign_answer(401, &headers, answered)
            .expect("a refusal carries every field its signature covers")
    }

    /// The `Signature-Input` and `Signature` of an answer of `status` whose fields are
    /// `headers` (its `Content-Digest`, and what of [`TABLE`] it carries), answering
    /// `answered`: the components are the table's, built from what the answer carries. `None`
    /// for a status no answer is signed with ([`SIGNED_STATUSES`]), or an answer that lacks a
    /// field its signature always covers.
    pub fn sign_answer(
        &self,
        status: u16,
        headers: &[(String, String)],
        answered: &Answered,
    ) -> Option<[(String, String); 2]> {
        // §mesh-22.9: an answer that changes what the client holds is signed over its status,
        // its body's digest, what it numbers or offers, and the request it answers, so that it
        // answers that request alone.
        if !SIGNED_STATUSES.contains(&status) {
            return None;
        }
        self.sign_response(EXCHANGE, status, headers, &|field| {
            answered_value(answered, field)
        })
    }

    /// The `Signature-Input` and `Signature` of an answer of `status` whose fields are `headers`
    /// to the request `asked` of a blob route (docs/adr/0153, D6): the components are
    /// [`BLOB_TABLE`]'s, built from what the answer carries. `None` for a request without a nonce,
    /// whose answer would be one to any request.
    pub fn sign_blob_answer(
        &self,
        status: u16,
        headers: &[(String, String)],
        asked: &BlobAsk,
    ) -> Option<[(String, String); 2]> {
        // Every answer to a request whose client was proved is signed, whatever it says, since the
        // client tells who asked for the transfer what it was answered.
        self.sign_response(BLOBS, status, headers, &|field| asked.value(field))
    }

    fn sign_response(
        &self,
        profile: Profile,
        status: u16,
        headers: &[(String, String)],
        asked: &dyn Fn(Field) -> Option<String>,
    ) -> Option<[(String, String); 2]> {
        let field = |name: &str| field_value(headers, name);
        let expected = profile.response_components(&field, asked);
        let covered = profile.response_values(expected, status, &field, asked)?;
        let items: Vec<Item> = covered
            .iter()
            .map(|(component, _)| component.identifier())
            .collect();
        let parameters: Parameters = alloc::vec![
            ("keyid".to_string(), BareItem::String(self.key_id.clone())),
            ("alg".to_string(), BareItem::String(ALGORITHM.to_string())),
            ("tag".to_string(), BareItem::String(profile.tag.to_string())),
        ];
        Some(signature_fields(
            &self.key,
            &covered,
            &serialize_inner_list(&items, &parameters),
        ))
    }
}

/// Whether a response of `status` with the fields `field` reads and the body `body` is an answer
/// of a signed status ([`SIGNED_STATUSES`]) that a key of `trusted` signed as this profile signs
/// one, answering `answered`; the signer is chosen by `keyid` alone (a trust set rotates keys by
/// id).
pub fn verify_response(
    trusted: &[TrustedKey],
    status: u16,
    field: &dyn Fn(&str) -> Option<String>,
    body: &[u8],
    answered: &Answered,
) -> Result<(), Refusal> {
    // §mesh-22.9: the list a response's signature covers is the profile's, built here from what
    // the response carries and never read from it; a signature of any other list is refused.
    // A `401` is signed only as the refusal of docs/adr/0117 D4, which `verify_refusal` reads.
    if !SIGNED_STATUSES.contains(&status) || status == 401 {
        return Err(Refusal::Profile);
    }
    verify_answer(trusted, status, field, body, answered)
}

/// Whether a response of `status` with the fields `field` reads and the body `body` is a `401`
/// that refuses a request for its freshness and gives the present value (docs/adr/0117, D4), and
/// that a key of `trusted` signed as this profile signs one, answering `answered`.
pub fn verify_refusal(
    trusted: &[TrustedKey],
    status: u16,
    field: &dyn Fn(&str) -> Option<String>,
    body: &[u8],
    answered: &Answered,
) -> Result<(), Refusal> {
    // docs/adr/0117, D4: a refusal that gives a value is signed as a `200` is, and one of any
    // other status, or without the value, is not a refusal of this profile.
    if status != 401 || field(FRESH_HEADER).is_none() {
        return Err(Refusal::Profile);
    }
    verify_answer(trusted, status, field, body, answered)
}

/// Whether a response of `status` with the fields `field` reads and the body `body` carries a
/// signature over exactly what [`TABLE`] covers of what it carries, by a key of `trusted` chosen
/// by `keyid`, answering `answered`, and has the body its `Content-Digest` says.
fn verify_answer(
    trusted: &[TrustedKey],
    status: u16,
    field: &dyn Fn(&str) -> Option<String>,
    body: &[u8],
    answered: &Answered,
) -> Result<(), Refusal> {
    let digest = field(CONTENT_DIGEST_HEADER).ok_or(Refusal::Digest)?;
    if !digest_matches(&digest, body) {
        return Err(Refusal::Digest);
    }
    verify_signed(EXCHANGE, trusted, status, field, &|of| {
        answered_value(answered, of)
    })
}

/// Whether the head of a response of `status`, whose fields `field` reads, is an answer a key of
/// `trusted` signed for the request `asked` of a blob route (docs/adr/0153, D6). Its body is held to
/// the digest the head states by who takes it, as its bytes come.
pub fn verify_blob_answer(
    trusted: &[TrustedKey],
    status: u16,
    field: &dyn Fn(&str) -> Option<String>,
    asked: &BlobAsk,
) -> Result<(), Refusal> {
    verify_signed(BLOBS, trusted, status, field, &|of| asked.value(of))
}

/// Whether a response of `status` with the fields `field` reads carries a signature over exactly
/// what the table of `profile` covers of what it carries, by a key of `trusted` chosen by `keyid`,
/// answering the request `asked` reads.
fn verify_signed(
    profile: Profile,
    trusted: &[TrustedKey],
    status: u16,
    field: &dyn Fn(&str) -> Option<String>,
    asked: &dyn Fn(Field) -> Option<String>,
) -> Result<(), Refusal> {
    let carried = Carried::read(field)?;
    let expected = profile.response_components(field, asked);
    if !carried.covers(&expected) || !carried.parameters_are(profile, &["keyid", "alg", "tag"]) {
        return Err(Refusal::Profile);
    }
    let key_id = carried.key_id()?;
    let signer = trusted
        .iter()
        .find(|key| key.id == key_id)
        .ok_or(Refusal::UnknownKey)?;
    let covered = profile
        .response_values(expected, status, field, asked)
        .ok_or(Refusal::Profile)?;
    if carried.verifies(&signer.public_key, &covered) {
        Ok(())
    } else {
        Err(Refusal::Signature)
    }
}

/// What a client signs its requests with under the `key` authenticator: its key pair, generated
/// once by its host (docs/SCE_HOST_FEATURES.md section 13), and the id and the offer derived from
/// the public key.
#[derive(Clone, PartialEq, Eq)]
pub struct RequestSigner {
    key: KeyPair,
    public: RequestKey,
}

impl fmt::Debug for RequestSigner {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("RequestSigner")
            .field("key_id", &self.public.key_id)
            .finish_non_exhaustive()
    }
}

impl RequestSigner {
    /// The signer of `key`.
    pub fn new(key: KeyPair) -> Self {
        RequestSigner {
            public: RequestKey::new(&key.public_key()),
            key,
        }
    }

    /// The `keyid` its signatures name: the thumbprint of its public key.
    pub fn key_id(&self) -> &str {
        self.public.key_id()
    }

    /// The fields that sign a request of `method` to `target_uri` (normalized) whose other fields are
    /// `headers`, made at `created` (seconds since the Unix epoch): `Sce-Mesh-Key`,
    /// `Signature-Input` and `Signature`. `headers` holds `Content-Digest`, `Sce-Mesh-Ack`,
    /// `Sce-Mesh-Hold-Ms`, `Sce-Mesh-Nonce` and, when the request names them, `Sce-Mesh-Epoch` and
    /// `Sce-Mesh-Fresh`; `None` when one of the others is missing.
    pub fn sign(
        &self,
        method: RequestMethod,
        target_uri: &str,
        headers: &[(String, String)],
        created: i64,
    ) -> Option<[(String, String); 3]> {
        let unsigned = self.public.prepare(method, target_uri, headers, created)?;
        Some(self.signed(unsigned))
    }

    /// The fields that sign the request `asked` of a blob route, made at `created`
    /// ([`RequestKey::prepare_blob`]).
    pub fn sign_blob(&self, asked: &BlobAsk, created: i64) -> Option<[(String, String); 3]> {
        Some(self.signed(self.public.prepare_blob(asked, created)?))
    }

    fn signed(&self, unsigned: UnsignedRequest) -> [(String, String); 3] {
        let signature = self.key.sign(unsigned.base());
        unsigned.fields(&signature)
    }
}

/// The public half of a client's key under the `key` authenticator: the `keyid` its signatures
/// name and the offer of the key, both made from the public key alone. It prepares what the key
/// signs, so that a key whose secret cannot be read where it is kept (a browser's
/// `CryptoKey`, made not extractable: docs/adr/0117, D3) signs the same base as
/// [`RequestSigner`] and nothing of the profile is written twice.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RequestKey {
    key_id: String,
    offer: String,
}

impl RequestKey {
    /// The public half of the key whose public key is `public_key`.
    pub fn new(public_key: &[u8; PUBLIC_KEY_BYTES]) -> Self {
        RequestKey {
            key_id: key_id_of(public_key),
            offer: offered_key(public_key),
        }
    }

    /// The `keyid` its signatures name: the thumbprint of its public key.
    pub fn key_id(&self) -> &str {
        &self.key_id
    }

    /// What the key signs for a request of `method` to `target_uri` (normalized) whose other fields are
    /// `headers`, made at `created` (seconds since the Unix epoch), as [`RequestSigner::sign`]
    /// reads them; `None` when one of the fields it covers is missing.
    pub fn prepare(
        &self,
        method: RequestMethod,
        target_uri: &str,
        headers: &[(String, String)],
        created: i64,
    ) -> Option<UnsignedRequest> {
        // §mesh-22.9: the `key` authenticator's request signature, over the request's method,
        // target, body digest, numbering, hold and nonce, made at `created`.
        let field = |name: &str| field_value(headers, name);
        self.prepare_as(EXCHANGE, created, &|of| {
            exchange_value(method, target_uri, &field, of)
        })
    }

    /// What the key signs for the request `asked` of a blob route (docs/adr/0153, D6), made at
    /// `created` (seconds since the Unix epoch); `None` when it carries no nonce.
    pub fn prepare_blob(&self, asked: &BlobAsk, created: i64) -> Option<UnsignedRequest> {
        self.prepare_as(BLOBS, created, &|of| asked.value(of))
    }

    fn prepare_as(
        &self,
        profile: Profile,
        created: i64,
        value: &dyn Fn(Field) -> Option<String>,
    ) -> Option<UnsignedRequest> {
        let covered = profile.request_values(value)?;
        let items: Vec<Item> = covered
            .iter()
            .map(|(component, _)| component.identifier())
            .collect();
        let parameters: Parameters = alloc::vec![
            ("created".to_string(), BareItem::Integer(created)),
            ("keyid".to_string(), BareItem::String(self.key_id.clone())),
            ("alg".to_string(), BareItem::String(ALGORITHM.to_string())),
            ("tag".to_string(), BareItem::String(profile.tag.to_string())),
        ];
        let signature_params = serialize_inner_list(&items, &parameters);
        Some(UnsignedRequest {
            base: signature_base(&covered, &signature_params),
            signature_params,
            offer: self.offer.clone(),
        })
    }
}

/// A request's signature before its key made it: the base the key signs (RFC 9421 section 2.5)
/// and what the fields that carry the signature are made of besides it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnsignedRequest {
    base: String,
    signature_params: String,
    offer: String,
}

impl UnsignedRequest {
    /// The signature base, the bytes the key signs.
    pub fn base(&self) -> &[u8] {
        self.base.as_bytes()
    }

    /// The fields that sign the request with `signature`, the key's Ed25519 signature of
    /// [`Self::base`]: `Sce-Mesh-Key`, `Signature-Input` and `Signature`.
    pub fn fields(self, signature: &[u8]) -> [(String, String); 3] {
        let [input, carried] = carrying(&self.signature_params, signature);
        [(KEY_HEADER.to_string(), self.offer), input, carried]
    }
}

/// A request signature as a server reads it before the request's body: the signature itself, and
/// the `keyid` that says which key made it.
pub struct RequestSignature {
    profile: Profile,
    carried: Carried,
    key_id: String,
    created: i64,
}

impl RequestSignature {
    /// The signature the fields `field` reads carry, held to the profile's list of components
    /// and parameters.
    pub fn read(field: &dyn Fn(&str) -> Option<String>) -> Result<Self, Refusal> {
        Self::read_as(EXCHANGE, field, &|row| row.read(field).is_some())
    }

    /// The signature the request `asked` of a blob route carries, held to the list and the
    /// parameters of those routes.
    pub fn read_blob(asked: &BlobAsk) -> Result<Self, Refusal> {
        let field = |name: &str| field_value(&asked.headers, name);
        Self::read_as(BLOBS, &field, &|row| asked.value(row).is_some())
    }

    fn read_as(
        profile: Profile,
        field: &dyn Fn(&str) -> Option<String>,
        carries: &dyn Fn(Field) -> bool,
    ) -> Result<Self, Refusal> {
        let carried = Carried::read(field)?;
        let expected = profile.components(Signer::Request, &|row, _| carries(row));
        if !carried.covers(&expected)
            || !carried.parameters_are(profile, &["created", "keyid", "alg", "tag"])
        {
            return Err(Refusal::Profile);
        }
        let key_id = carried.key_id()?.to_string();
        let Some(BareItem::Integer(created)) = carried.parameter("created").cloned() else {
            return Err(Refusal::Profile);
        };
        Ok(RequestSignature {
            profile,
            carried,
            key_id,
            created,
        })
    }

    /// The `keyid` it names.
    pub fn key_id(&self) -> &str {
        &self.key_id
    }

    /// Whether `public_key` made it over a request of `method` to `target_uri` whose fields `field` reads, at
    /// a `created` no further than `max_skew_s` seconds from `now_s`. The body is held to its
    /// `Content-Digest` apart ([`digest_matches`]), once it has arrived.
    pub fn verify(
        &self,
        public_key: &[u8; PUBLIC_KEY_BYTES],
        method: RequestMethod,
        target_uri: &str,
        field: &dyn Fn(&str) -> Option<String>,
        now_s: i64,
        max_skew_s: u64,
    ) -> Result<(), Refusal> {
        self.verify_as(public_key, now_s, max_skew_s, &|of| {
            exchange_value(method, target_uri, field, of)
        })
    }

    /// [`Self::verify`] of the request `asked` of a blob route, which [`Self::read_blob`] read.
    pub fn verify_blob(
        &self,
        public_key: &[u8; PUBLIC_KEY_BYTES],
        asked: &BlobAsk,
        now_s: i64,
        max_skew_s: u64,
    ) -> Result<(), Refusal> {
        self.verify_as(public_key, now_s, max_skew_s, &|of| asked.value(of))
    }

    fn verify_as(
        &self,
        public_key: &[u8; PUBLIC_KEY_BYTES],
        now_s: i64,
        max_skew_s: u64,
        value: &dyn Fn(Field) -> Option<String>,
    ) -> Result<(), Refusal> {
        // §mesh-22.9: the key the name is held to, and a `created` within the server's skew.
        if self.key_id != key_id_of(public_key) {
            return Err(Refusal::UnknownKey);
        }
        if now_s.abs_diff(self.created) > max_skew_s {
            return Err(Refusal::Skew);
        }
        let covered = self.profile.request_values(value).ok_or(Refusal::Profile)?;
        if self.carried.verifies(public_key, &covered) {
            Ok(())
        } else {
            Err(Refusal::Signature)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hex32(text: &str) -> [u8; 32] {
        sce_rust_crypto::bytes_of_hex(text)
            .expect("hex")
            .try_into()
            .expect("32 bytes")
    }

    /// RFC 9421 Appendix B.1.4's `test-key-ed25519`: the seed its PKCS#8 document carries.
    const B14_SEED: &str = "9f8362f87a484a954e6e740c5b4c0e84229139a20aa8ab56ff66586f6a7d29c5";
    const B14_PUBLIC: &str = "26b40b8f93fff3d897112f7ebc582b232dbd72517d082fe83cfb30ddce43d1bb";

    /// RFC 9421 Appendix B.2.6: the request of B.2 signed with `test-key-ed25519` over `date`,
    /// `@method`, `@path`, `@authority`, `content-type` and `content-length`. Ed25519 is
    /// deterministic, so the signature base this module writes, signed with the key, is the
    /// signature the RFC prints; and the RFC's `Signature-Input` reads back as the inner list it
    /// writes. Red if a line of the base, the identifier serialization or the parameters move.
    #[test]
    fn rfc_9421_appendix_b_2_6_is_signed_byte_for_byte() {
        let key = KeyPair::from_seed(&hex32(B14_SEED));
        assert_eq!(key.public_key(), hex32(B14_PUBLIC));
        let covered = [
            (Component::of("date"), "Tue, 20 Apr 2021 02:07:55 GMT"),
            (Component::of("@method"), "POST"),
            (Component::of("@path"), "/foo"),
            (Component::of("@authority"), "example.com"),
            (Component::of("content-type"), "application/json"),
            (Component::of("content-length"), "18"),
        ]
        .map(|(component, value)| (component, value.to_string()));
        let items: Vec<Item> = covered.iter().map(|(c, _)| c.identifier()).collect();
        let parameters: Parameters = alloc::vec![
            ("created".to_string(), BareItem::Integer(1_618_884_473)),
            (
                "keyid".to_string(),
                BareItem::String("test-key-ed25519".to_string())
            ),
        ];
        let params = serialize_inner_list(&items, &parameters);
        assert_eq!(
            params,
            r#"("date" "@method" "@path" "@authority" "content-type" "content-length");created=1618884473;keyid="test-key-ed25519""#
        );
        let base = signature_base(&covered, &params);
        assert_eq!(
            base,
            "\"date\": Tue, 20 Apr 2021 02:07:55 GMT\n\
             \"@method\": POST\n\
             \"@path\": /foo\n\
             \"@authority\": example.com\n\
             \"content-type\": application/json\n\
             \"content-length\": 18\n\
             \"@signature-params\": (\"date\" \"@method\" \"@path\" \"@authority\" \"content-type\" \"content-length\");created=1618884473;keyid=\"test-key-ed25519\""
        );
        let signature = key.sign(base.as_bytes());
        assert_eq!(
            STANDARD.encode(signature),
            "wqcAqbmYJ2ji2glfAMaRy4gruYYnx2nEFN2HN6jrnDnQCK1u02Gb04v9EDgwUPiu4A0w6vuQv5lIp5WPpBKRCw=="
        );
        assert!(ed25519::verify(
            &key.public_key(),
            base.as_bytes(),
            &signature
        ));

        let read = parse_dictionary(&alloc::format!("sig-b26={params}")).expect("a dictionary");
        let [(label, Member::InnerList(read_items, read_parameters))] = read.as_slice() else {
            panic!("one inner list, got {read:?}");
        };
        assert_eq!(label, "sig-b26");
        assert_eq!(serialize_inner_list(read_items, read_parameters), params);
        let signatures =
            parse_dictionary(&alloc::format!("sig-b26=:{}:", STANDARD.encode(signature)))
                .expect("a dictionary");
        assert_eq!(
            signatures,
            alloc::vec![(
                "sig-b26".to_string(),
                Member::Item((BareItem::Bytes(signature.to_vec()), Vec::new()))
            )]
        );
    }

    /// RFC 9530 section 2's example: the SHA-256 of `{"hello": "world"}`.
    #[test]
    fn a_content_digest_is_the_sha_256_of_the_body() {
        let body = br#"{"hello": "world"}"#;
        let digest = content_digest(body);
        assert_eq!(
            digest,
            "sha-256=:X48E9qOokqqrvdts8nOJRJN3OWDUoyWxBf7kbu9DBPE=:"
        );
        assert!(digest_matches(&digest, body));
        assert!(digest_matches(
            &alloc::format!("sha-512=:AAAA:, {digest}"),
            body
        ));
        assert!(!digest_matches(&digest, b"{}"));
        assert!(!digest_matches("sha-512=:AAAA:", body), "no sha-256");
        assert!(!digest_matches("not a dictionary(", body));
    }

    #[test]
    fn a_dictionary_reads_what_rfc_8941_writes_and_refuses_the_rest() {
        assert_eq!(
            parse_dictionary(r#"a=1, b=?0;x, c="q\"t", d=tok/en, e=(1 "two");p"#),
            Some(alloc::vec![
                (
                    "a".to_string(),
                    Member::Item((BareItem::Integer(1), Vec::new()))
                ),
                (
                    "b".to_string(),
                    Member::Item((
                        BareItem::Boolean(false),
                        alloc::vec![("x".to_string(), BareItem::Boolean(true))]
                    ))
                ),
                (
                    "c".to_string(),
                    Member::Item((BareItem::String("q\"t".to_string()), Vec::new()))
                ),
                (
                    "d".to_string(),
                    Member::Item((BareItem::Token("tok/en".to_string()), Vec::new()))
                ),
                (
                    "e".to_string(),
                    Member::InnerList(
                        alloc::vec![
                            (BareItem::Integer(1), Vec::new()),
                            (BareItem::String("two".to_string()), Vec::new())
                        ],
                        alloc::vec![("p".to_string(), BareItem::Boolean(true))]
                    )
                ),
            ])
        );
        for bad in ["a=", "a=1,", "A=1", "a=1.5", "a=(1", r#"a="\n""#, "a=1 b=2"] {
            assert_eq!(parse_dictionary(bad), None, "{bad:?}");
        }
    }

    #[test]
    fn a_target_uri_is_read_one_way_at_both_ends() {
        for (given, normal) in [
            (
                "https://Cal.Example:443/api/sce-mesh/1/phone",
                "https://cal.example/api/sce-mesh/1/phone",
            ),
            (
                "HTTPS://cal.example:9443/sce-mesh/1/phone",
                "https://cal.example:9443/sce-mesh/1/phone",
            ),
            ("http://127.0.0.1:80", "http://127.0.0.1/"),
            ("http://[::1]:9443/x?y", "http://[::1]:9443/x?y"),
        ] {
            assert_eq!(
                normalize_target_uri(given).as_deref(),
                Some(normal),
                "{given}"
            );
        }
        assert_eq!(
            target_uri("https", "cal.example:443", "/sce-mesh/1/phone").as_deref(),
            Some("https://cal.example/sce-mesh/1/phone")
        );
        for bad in [
            "cal.example/x",
            "wss://cal.example/x",
            "https://",
            "https://h:x/",
        ] {
            assert_eq!(normalize_target_uri(bad), None, "{bad}");
        }
    }

    const EPOCH: &str = "0123456789abcdef0123456789abcdef";

    fn answered() -> Answered {
        Answered {
            method: RequestMethod::Post,
            target_uri: "https://cal.example/sce-mesh/1/phone".to_string(),
            ack: "4".to_string(),
            nonce: "AAECAwQFBgcICQoLDA0ODw".to_string(),
            content_digest: Some(content_digest(&[0xA1, 0x01, 0x02])),
            if_match: None,
        }
    }

    fn server() -> (ResponseSigner, Vec<TrustedKey>) {
        let key = KeyPair::from_seed(&[3u8; 32]);
        let trusted = alloc::vec![TrustedKey {
            id: "server-2026".to_string(),
            public_key: key.public_key(),
        }];
        (ResponseSigner::new("server-2026", key), trusted)
    }

    /// A `200` the server signed, with `body` numbered from `first`.
    fn signed_response(
        signer: &ResponseSigner,
        first: Option<&str>,
        body: &[u8],
        answered: &Answered,
    ) -> Vec<(String, String)> {
        let digest = content_digest(body);
        let mut headers = alloc::vec![
            (EPOCH_HEADER.to_string(), EPOCH.to_string()),
            (CONTENT_DIGEST_HEADER.to_string(), digest.clone()),
        ];
        if let Some(first) = first {
            headers.push((FIRST_HEADER.to_string(), first.to_string()));
        }
        headers.extend(signer.sign(&digest, EPOCH, first, None, answered));
        headers
    }

    fn verify(
        trusted: &[TrustedKey],
        headers: &[(String, String)],
        body: &[u8],
        answered: &Answered,
    ) -> Result<(), Refusal> {
        let field = |name: &str| field_value(headers, name);
        verify_response(trusted, 200, &field, body, answered)
    }

    /// A response verifies under the key its `keyid` names, and each thing an intermediary could
    /// change is refused: the first number, the body, the request it answers (a response
    /// replayed to another nonce, or given as the answer to another body), the signer, and the
    /// signature's absence. Red if any covered
    /// component leaves the base, or `Content-Digest` is not held to the body.
    #[test]
    fn a_response_verifies_and_every_change_is_refused() {
        let (signer, trusted) = server();
        let body = [0x01, 0x02];
        let headers = signed_response(&signer, Some("5"), &body, &answered());
        assert_eq!(verify(&trusted, &headers, &body, &answered()), Ok(()));

        let mut first = headers.clone();
        first
            .iter_mut()
            .find(|(name, _)| name == FIRST_HEADER)
            .expect("a first number")
            .1 = "1".to_string();
        assert_eq!(
            verify(&trusted, &first, &body, &answered()),
            Err(Refusal::Signature)
        );

        let mut dropped_first = headers.clone();
        dropped_first.retain(|(name, _)| name != FIRST_HEADER);
        assert_eq!(
            verify(&trusted, &dropped_first, &body, &answered()),
            Err(Refusal::Profile),
            "the signature covers a first number the response no longer carries"
        );

        assert_eq!(
            verify(&trusted, &headers, &[0x01, 0x03], &answered()),
            Err(Refusal::Digest)
        );

        let replayed = Answered {
            nonce: "BBECAwQFBgcICQoLDA0ODw".to_string(),
            ..answered()
        };
        assert_eq!(
            verify(&trusted, &headers, &body, &replayed),
            Err(Refusal::Signature),
            "an earlier response answers another nonce"
        );

        // docs/adr/0152, D3: a response answers the body its request carried, and so the cursors
        // that body named; one given as the answer to another body, or to a request that carried
        // no digest, is refused.
        let another_body = Answered {
            content_digest: Some(content_digest(&[0xA1, 0x01, 0x03])),
            ..answered()
        };
        assert_eq!(
            verify(&trusted, &headers, &body, &another_body),
            Err(Refusal::Signature),
            "a response answers the body its request carried"
        );
        let no_digest = Answered {
            content_digest: None,
            ..answered()
        };
        assert_eq!(
            verify(&trusted, &headers, &body, &no_digest),
            Err(Refusal::Profile),
            "a response covers a digest its request did not carry"
        );

        let stranger = alloc::vec![TrustedKey {
            id: "someone-else".to_string(),
            public_key: KeyPair::from_seed(&[4u8; 32]).public_key(),
        }];
        assert_eq!(
            verify(&stranger, &headers, &body, &answered()),
            Err(Refusal::UnknownKey)
        );
        let impostor = alloc::vec![TrustedKey {
            id: "server-2026".to_string(),
            public_key: KeyPair::from_seed(&[4u8; 32]).public_key(),
        }];
        assert_eq!(
            verify(&impostor, &headers, &body, &answered()),
            Err(Refusal::Signature)
        );

        let mut unsigned = headers.clone();
        unsigned.retain(|(name, _)| name != SIGNATURE_HEADER);
        assert_eq!(
            verify(&trusted, &unsigned, &body, &answered()),
            Err(Refusal::Unsigned)
        );

        let empty = signed_response(&signer, None, &[], &answered());
        assert_eq!(verify(&trusted, &empty, &[], &answered()), Ok(()));
    }

    /// A value of the freshness step (docs/adr/0117, D4).
    const FRESH: &str = "28333333.AAECAwQFBgcICQoLDA0ODxAREhMUFRYXGBkaGxwdHh8";

    /// docs/adr/0117, D4: the value of the freshness step is one more component of each signature
    /// that carries it. A request signs it, so it can be neither changed nor taken off; a `200`
    /// that gives it signs it; and a `401` that refuses for freshness is signed over its status,
    /// the value it gives and the request it answers, and verifies as a refusal alone. Red if
    /// [`TABLE`] leaves the value out of a request, a `200` or a refusal.
    #[test]
    fn a_value_of_the_freshness_step_is_signed_wherever_it_is_carried() {
        let signer = RequestSigner::new(client_key());
        let mut headers = request_headers(&[0x05], Some(EPOCH));
        headers.push((FRESH_HEADER.to_string(), FRESH.to_string()));
        headers.extend(
            signer
                .sign(RequestMethod::Post, TARGET, &headers, 1_000_000)
                .expect("signed"),
        );
        let field = |name: &str| field_value(&headers, name);
        let read = RequestSignature::read(&field).expect("the profile's signature");
        let key = client_key().public_key();
        assert_eq!(
            read.verify(&key, RequestMethod::Post, TARGET, &field, 1_000_000, 300),
            Ok(())
        );
        let mut changed = headers.clone();
        changed
            .iter_mut()
            .find(|(name, _)| name == FRESH_HEADER)
            .expect("a value")
            .1 = "28333334.AAECAwQFBgcICQoLDA0ODxAREhMUFRYXGBkaGxwdHh8".to_string();
        let changed_field = |name: &str| field_value(&changed, name);
        assert_eq!(
            read.verify(
                &key,
                RequestMethod::Post,
                TARGET,
                &changed_field,
                1_000_000,
                300
            ),
            Err(Refusal::Signature),
            "a value changed"
        );
        let mut taken_off = headers.clone();
        taken_off.retain(|(name, _)| name != FRESH_HEADER);
        let taken_off_field = |name: &str| field_value(&taken_off, name);
        assert!(
            matches!(
                RequestSignature::read(&taken_off_field),
                Err(Refusal::Profile)
            ),
            "a value taken off"
        );

        let (server, trusted) = server();
        let digest = content_digest(&[]);
        let mut ok = alloc::vec![
            (EPOCH_HEADER.to_string(), EPOCH.to_string()),
            (CONTENT_DIGEST_HEADER.to_string(), digest.clone()),
            (FRESH_HEADER.to_string(), FRESH.to_string()),
        ];
        ok.extend(server.sign(&digest, EPOCH, None, Some(FRESH), &answered()));
        assert_eq!(verify(&trusted, &ok, &[], &answered()), Ok(()));
        let mut ok_changed = ok.clone();
        ok_changed
            .iter_mut()
            .find(|(name, _)| name == FRESH_HEADER)
            .expect("a value")
            .1 = "1.AAECAwQFBgcICQoLDA0ODxAREhMUFRYXGBkaGxwdHh8".to_string();
        assert_eq!(
            verify(&trusted, &ok_changed, &[], &answered()),
            Err(Refusal::Signature),
            "a value an intermediary gives in a `200`"
        );

        let mut refusal = alloc::vec![
            (CONTENT_DIGEST_HEADER.to_string(), digest.clone()),
            (FRESH_HEADER.to_string(), FRESH.to_string()),
        ];
        refusal.extend(server.sign_refusal(&digest, FRESH, &answered()));
        let refusal_field = |name: &str| field_value(&refusal, name);
        assert_eq!(
            verify_refusal(&trusted, 401, &refusal_field, &[], &answered()),
            Ok(())
        );
        assert_eq!(
            verify_response(&trusted, 401, &refusal_field, &[], &answered()),
            Err(Refusal::Profile),
            "a refusal is no `200`"
        );
        assert_eq!(
            verify_refusal(&trusted, 403, &refusal_field, &[], &answered()),
            Err(Refusal::Profile),
            "another status"
        );
        let replayed = Answered {
            nonce: "BBECAwQFBgcICQoLDA0ODw".to_string(),
            ..answered()
        };
        assert_eq!(
            verify_refusal(&trusted, 401, &refusal_field, &[], &replayed),
            Err(Refusal::Signature),
            "a refusal answers its own request alone"
        );
        let mut refusal_changed = refusal.clone();
        refusal_changed
            .iter_mut()
            .find(|(name, _)| name == FRESH_HEADER)
            .expect("a value")
            .1 = "1.AAECAwQFBgcICQoLDA0ODxAREhMUFRYXGBkaGxwdHh8".to_string();
        let refusal_changed_field = |name: &str| field_value(&refusal_changed, name);
        assert_eq!(
            verify_refusal(&trusted, 401, &refusal_changed_field, &[], &answered()),
            Err(Refusal::Signature),
            "a value an intermediary gives in a refusal"
        );
    }

    fn client_key() -> KeyPair {
        KeyPair::from_seed(&[9u8; 32])
    }

    const TARGET: &str = "https://cal.example/sce-mesh/1/phone";

    fn request_headers(body: &[u8], epoch: Option<&str>) -> Vec<(String, String)> {
        let mut headers = alloc::vec![
            (CONTENT_DIGEST_HEADER.to_string(), content_digest(body)),
            (ACK_HEADER.to_string(), "0".to_string()),
            (HOLD_HEADER.to_string(), "0".to_string()),
            (NONCE_HEADER.to_string(), answered().nonce),
        ];
        if let Some(epoch) = epoch {
            headers.push((EPOCH_HEADER.to_string(), epoch.to_string()));
        }
        headers
    }

    /// A request signed by the client's key verifies under that key within the skew, and is
    /// refused outside it, under another key, and with a covered field changed. Red if `created`
    /// is not held to the skew or a covered field leaves the base.
    #[test]
    fn a_request_verifies_under_its_key_and_its_clock() {
        let signer = RequestSigner::new(client_key());
        let mut headers = request_headers(&[0x05], Some(EPOCH));
        headers.extend(
            signer
                .sign(RequestMethod::Post, TARGET, &headers, 1_000_000)
                .expect("signed"),
        );
        let field = |name: &str| field_value(&headers, name);
        let read = RequestSignature::read(&field).expect("the profile's signature");
        assert_eq!(read.key_id(), signer.key_id());
        let offered = key_of_offer(&field(KEY_HEADER).expect("an offer")).expect("a key");
        assert_eq!(offered, client_key().public_key());
        assert_eq!(
            read.verify(
                &offered,
                RequestMethod::Post,
                TARGET,
                &field,
                1_000_000 + 300,
                300
            ),
            Ok(())
        );
        assert_eq!(
            read.verify(
                &offered,
                RequestMethod::Post,
                TARGET,
                &field,
                1_000_000 - 301,
                300
            ),
            Err(Refusal::Skew)
        );
        assert_eq!(
            read.verify(
                &KeyPair::from_seed(&[8u8; 32]).public_key(),
                RequestMethod::Post,
                TARGET,
                &field,
                1_000_000,
                300
            ),
            Err(Refusal::UnknownKey),
            "a second key is not the one the signature names"
        );
        assert_eq!(
            read.verify(
                &offered,
                RequestMethod::Post,
                "https://cal.example/sce-mesh/1/tablet",
                &field,
                1_000_000,
                300
            ),
            Err(Refusal::Signature),
            "a signature for one name is no signature for another"
        );
        assert_eq!(
            read.verify(
                &offered,
                RequestMethod::Delete,
                TARGET,
                &field,
                1_000_000,
                300
            ),
            Err(Refusal::Signature),
            "an exchange signed is no leave signed"
        );
        let mut acked = headers.clone();
        acked
            .iter_mut()
            .find(|(name, _)| name == ACK_HEADER)
            .expect("an acknowledgement")
            .1 = "9".to_string();
        let acked_field = |name: &str| field_value(&acked, name);
        assert_eq!(
            read.verify(
                &offered,
                RequestMethod::Post,
                TARGET,
                &acked_field,
                1_000_000,
                300
            ),
            Err(Refusal::Signature)
        );

        let mut first = request_headers(&[], None);
        first.extend(
            signer
                .sign(RequestMethod::Post, TARGET, &first, 7)
                .expect("signed"),
        );
        let first_field = |name: &str| field_value(&first, name);
        let read = RequestSignature::read(&first_field).expect("without an incarnation");
        assert_eq!(
            read.verify(&offered, RequestMethod::Post, TARGET, &first_field, 7, 0),
            Ok(())
        );
    }

    /// docs/adr/0113, D4, and docs/formal/OpenInstances.tla, `OpenInstances_without_signed_mark`
    /// and `OpenInstances_without_signed_incarnation`: a request made under an incarnation is
    /// signed over the incarnation it names and the low-water mark it carries, so an intermediary
    /// that changes either is refused. Red if `If-Match` or `Sce-Mesh-Mark` is not a row of the
    /// request's signature.
    #[test]
    fn a_request_is_signed_over_its_incarnation_and_its_mark() {
        let signer = RequestSigner::new(client_key());
        let mut headers = request_headers(&[0x05], Some(EPOCH));
        headers.push((IF_MATCH_HEADER.to_string(), super::super::entity_tag(7)));
        headers.push((MARK_HEADER.to_string(), "3".to_string()));
        headers.extend(
            signer
                .sign(RequestMethod::Post, TARGET, &headers, 1_000)
                .expect("signed"),
        );
        let field = |name: &str| field_value(&headers, name);
        let read = RequestSignature::read(&field).expect("the profile's signature");
        let key = client_key().public_key();
        assert_eq!(
            read.verify(&key, RequestMethod::Post, TARGET, &field, 1_000, 0),
            Ok(())
        );
        for (name, forged) in [
            (IF_MATCH_HEADER, super::super::entity_tag(8)),
            (MARK_HEADER, "9".to_string()),
        ] {
            let mut changed = headers.clone();
            changed
                .iter_mut()
                .find(|(header, _)| header == name)
                .expect("carried")
                .1 = forged;
            let changed_field = |header: &str| field_value(&changed, header);
            assert_eq!(
                read.verify(&key, RequestMethod::Post, TARGET, &changed_field, 1_000, 0),
                Err(Refusal::Signature),
                "{name} changed"
            );
        }
        let mut dropped = headers.clone();
        dropped.retain(|(header, _)| header != MARK_HEADER);
        let dropped_field = |header: &str| field_value(&dropped, header);
        assert_eq!(
            RequestSignature::read(&dropped_field).err(),
            Some(Refusal::Profile),
            "the signature covers a mark the request no longer carries"
        );
    }

    /// docs/adr/0113, D4, and docs/formal/OpenInstances.tla, `OpenInstances_without_signed_fence`
    /// and `OpenInstances_without_signed_offer`: the fence's `412` is signed over its status and
    /// the request it answers, the incarnation that request named included, and a join's `200`
    /// over the incarnation it offers; a forged fence, a fence of another incarnation and a
    /// changed offer are refused, and no other status is taken as signed. Red if `412` is not a
    /// signed status, or `If-Match;req` or `ETag` is not a row of the response's signature.
    #[test]
    fn the_fence_and_an_offer_are_signed_and_nothing_else_unsigned_is_taken() {
        let (signer, trusted) = server();
        let fenced = Answered {
            if_match: Some(super::super::entity_tag(7)),
            ..answered()
        };
        let digest = content_digest(&[]);
        let mut fence = alloc::vec![(CONTENT_DIGEST_HEADER.to_string(), digest.clone())];
        fence.extend(
            signer
                .sign_answer(412, &fence, &fenced)
                .expect("a 412 is signed"),
        );
        let field = |name: &str| field_value(&fence, name);
        assert_eq!(verify_response(&trusted, 412, &field, &[], &fenced), Ok(()));
        let leave = Answered {
            method: RequestMethod::Delete,
            ..fenced.clone()
        };
        assert_eq!(
            verify_response(&trusted, 412, &field, &[], &leave),
            Err(Refusal::Signature),
            "a fence of an exchange answers no leave"
        );
        let other = Answered {
            if_match: Some(super::super::entity_tag(8)),
            ..answered()
        };
        assert_eq!(
            verify_response(&trusted, 412, &field, &[], &other),
            Err(Refusal::Signature),
            "a fence of one incarnation fences no other"
        );
        assert_eq!(
            verify_response(&trusted, 200, &field, &[], &fenced),
            Err(Refusal::Signature),
            "a fence's signature is no 200's: it covers its status"
        );
        let forged = alloc::vec![(CONTENT_DIGEST_HEADER.to_string(), digest.clone())];
        let forged_field = |name: &str| field_value(&forged, name);
        assert_eq!(
            verify_response(&trusted, 412, &forged_field, &[], &fenced),
            Err(Refusal::Unsigned)
        );
        assert_eq!(signer.sign_answer(410, &fence, &fenced), None);
        assert_eq!(
            verify_response(&trusted, 410, &field, &[], &fenced),
            Err(Refusal::Profile)
        );

        let mut offer = alloc::vec![
            (CONTENT_DIGEST_HEADER.to_string(), digest),
            (EPOCH_HEADER.to_string(), EPOCH.to_string()),
            (ETAG_HEADER.to_string(), super::super::entity_tag(7)),
        ];
        offer.extend(
            signer
                .sign_answer(200, &offer, &answered())
                .expect("signed"),
        );
        let offer_field = |name: &str| field_value(&offer, name);
        assert_eq!(
            verify_response(&trusted, 200, &offer_field, &[], &answered()),
            Ok(())
        );
        let mut changed = offer.clone();
        changed
            .iter_mut()
            .find(|(name, _)| name == ETAG_HEADER)
            .expect("an offer")
            .1 = super::super::entity_tag(9);
        let changed_field = |name: &str| field_value(&changed, name);
        assert_eq!(
            verify_response(&trusted, 200, &changed_field, &[], &answered()),
            Err(Refusal::Signature),
            "an intermediary that offers another incarnation is refused"
        );
    }

    /// docs/adr/0113, D4: every field a party reads is a row of the one table, and a request and
    /// a response of a closed deployment are covered as they were before the table, so no
    /// signature a client or a server of another language makes changes.
    #[test]
    fn the_table_covers_what_a_closed_deployment_signed_before() {
        let names = |covered: Vec<Component>| -> Vec<(String, bool)> {
            covered
                .into_iter()
                .map(|component| (component.name, component.req))
                .collect()
        };
        let headers = request_headers(&[], Some(EPOCH));
        let field = |name: &str| field_value(&headers, name);
        assert_eq!(
            names(EXCHANGE.components(Signer::Request, &|row, _| row.read(&field).is_some())),
            [
                "@method",
                "@target-uri",
                "content-digest",
                "sce-mesh-ack",
                "sce-mesh-epoch",
                "sce-mesh-hold-ms",
                "sce-mesh-nonce"
            ]
            .map(|name| (name.to_string(), false))
        );
        let response = alloc::vec![
            (CONTENT_DIGEST_HEADER.to_string(), content_digest(&[])),
            (EPOCH_HEADER.to_string(), EPOCH.to_string()),
        ];
        let response_field = |name: &str| field_value(&response, name);
        assert_eq!(
            names(EXCHANGE.response_components(&response_field, &|field| {
                answered_value(&answered(), field)
            })),
            [
                ("@status", false),
                ("content-digest", false),
                ("sce-mesh-epoch", false),
                ("@method", true),
                ("@target-uri", true),
                ("content-digest", true),
                ("sce-mesh-ack", true),
                ("sce-mesh-nonce", true),
            ]
            .map(|(name, req)| (name.to_string(), req))
        );
        for profile in [EXCHANGE, BLOBS] {
            for row in profile.table {
                assert_eq!(profile.field_named(row.field.name()), Some(row.field));
                assert_eq!(
                    row.field.header().is_none(),
                    row.field.name().starts_with('@'),
                    "{:?}",
                    row.field
                );
            }
        }
    }

    const BLOB_TARGET: &str = "https://cal.example/sce-mesh/2/desk/a1/blobs";

    /// The request of an upload under an incarnation, with every field a blob route signs but a
    /// range, which an upload has none of.
    fn upload() -> BlobAsk {
        BlobAsk {
            method: BlobMethod::Upload,
            target_uri: BLOB_TARGET.to_string(),
            headers: alloc::vec![
                (CONTENT_LENGTH_HEADER.to_string(), "3".to_string()),
                (
                    CONTENT_DIGEST_HEADER.to_string(),
                    content_digest(&[1, 2, 3])
                ),
                (IF_MATCH_HEADER.to_string(), super::super::entity_tag(7)),
                (FRESH_HEADER.to_string(), FRESH.to_string()),
                (NONCE_HEADER.to_string(), answered().nonce),
            ],
        }
    }

    /// The request of a download from a byte on.
    fn download() -> BlobAsk {
        BlobAsk {
            method: BlobMethod::Download,
            target_uri: alloc::format!("{BLOB_TARGET}/blob:00112233445566778899aabbccddeeff"),
            headers: alloc::vec![
                (RANGE_HEADER.to_string(), "bytes=4-".to_string()),
                (IF_MATCH_HEADER.to_string(), super::super::entity_tag(7)),
                (FRESH_HEADER.to_string(), FRESH.to_string()),
                (NONCE_HEADER.to_string(), answered().nonce),
            ],
        }
    }

    /// `asked` with the value of `name` changed.
    fn with_changed(asked: &BlobAsk, name: &str) -> BlobAsk {
        let mut changed = asked.clone();
        let value = &mut changed
            .headers
            .iter_mut()
            .find(|(held, _)| held == name)
            .expect("the field")
            .1;
        *value = alloc::format!("{value}0");
        changed
    }

    /// docs/adr/0153, D6: a request of a blob route is signed over each field it is acted on by, so
    /// one that is changed or taken off on the way is refused, and so is the request made to
    /// another target or by another method. Red if a row leaves [`BLOB_TABLE`].
    #[test]
    fn a_request_of_a_blob_route_is_signed_over_all_it_asks() {
        let signer = RequestSigner::new(client_key());
        let key = client_key().public_key();
        let judge = |asked: &BlobAsk| {
            RequestSignature::read_blob(asked)
                .and_then(|read| read.verify_blob(&key, asked, 1_000_000, 300))
        };
        for asked in [upload(), download()] {
            let mut sent = asked.clone();
            sent.headers
                .extend(signer.sign_blob(&asked, 1_000_000).expect("a nonce"));
            assert_eq!(judge(&sent), Ok(()));
            for (name, _) in &asked.headers {
                assert_eq!(
                    judge(&with_changed(&sent, name)),
                    Err(Refusal::Signature),
                    "{name} changed"
                );
                let mut without = sent.clone();
                without.headers.retain(|(held, _)| held != name);
                assert_eq!(judge(&without), Err(Refusal::Profile), "{name} taken off");
            }
            let elsewhere = BlobAsk {
                target_uri: alloc::format!("{}0", sent.target_uri),
                ..sent.clone()
            };
            assert_eq!(judge(&elsewhere), Err(Refusal::Signature));
            assert_eq!(
                RequestSignature::read_blob(&sent)
                    .expect("signed")
                    .verify_blob(&key, &sent, 2_000_000, 300),
                Err(Refusal::Skew),
                "an old request"
            );
        }
        let mut released = download();
        released.headers.retain(|(name, _)| name != RANGE_HEADER);
        let fields = signer.sign_blob(&released, 1_000_000).expect("a nonce");
        released.headers.extend(fields);
        assert_eq!(judge(&released), Ok(()));
        released
            .headers
            .push((CONTENT_LENGTH_HEADER.to_string(), "0".to_string()));
        assert_eq!(
            judge(&released),
            Ok(()),
            "a length an intermediary writes on a request without a body"
        );
        released.method = BlobMethod::Release;
        assert_eq!(
            judge(&released),
            Err(Refusal::Signature),
            "a download is no release"
        );
    }

    /// docs/adr/0153, D6: the answer of a blob route is signed over what it says of the bytes and
    /// over the request, so neither another range or digest nor the answer to another request is
    /// taken. Red if a row leaves [`BLOB_TABLE`].
    #[test]
    fn an_answer_of_a_blob_route_is_signed_over_what_it_says() {
        let (signer, trusted) = server();
        let asked = download();
        let answer = alloc::vec![
            (REPR_DIGEST_HEADER.to_string(), content_digest(&[1, 2, 3])),
            (CONTENT_RANGE_HEADER.to_string(), "bytes 4-9/10".to_string()),
            (ETAG_HEADER.to_string(), "\"ab\"".to_string()),
            (FRESH_HEADER.to_string(), FRESH.to_string()),
        ];
        let signature = signer
            .sign_blob_answer(206, &answer, &asked)
            .expect("a nonce");
        let judge = |status: u16, answer: &[(String, String)], asked: &BlobAsk| {
            let mut headers = answer.to_vec();
            headers.extend(signature.clone());
            verify_blob_answer(&trusted, status, &|name| field_value(&headers, name), asked)
        };
        assert_eq!(judge(206, &answer, &asked), Ok(()));
        assert_eq!(judge(200, &answer, &asked), Err(Refusal::Signature));
        for at in 0..answer.len() {
            let mut changed = answer.clone();
            changed[at].1.push('0');
            assert_eq!(
                judge(206, &changed, &asked),
                Err(Refusal::Signature),
                "{} changed",
                answer[at].0
            );
            changed.remove(at);
            assert_eq!(
                judge(206, &changed, &asked),
                Err(Refusal::Profile),
                "{} taken off",
                answer[at].0
            );
        }
        for name in [RANGE_HEADER, IF_MATCH_HEADER, NONCE_HEADER] {
            assert_eq!(
                judge(206, &answer, &with_changed(&asked, name)),
                Err(Refusal::Signature),
                "the answer to a request of another {name}"
            );
        }
        let mut silent = asked.clone();
        silent.headers.retain(|(name, _)| name != NONCE_HEADER);
        assert_eq!(signer.sign_blob_answer(206, &answer, &silent), None);
    }

    /// The two kinds of message have a tag each, so that a signature of one is never read as the
    /// other's whatever fields the message has.
    #[test]
    fn a_signature_of_an_exchange_is_none_of_a_blob_route() {
        let signer = RequestSigner::new(client_key());
        let mut asked = BlobAsk {
            method: BlobMethod::Upload,
            target_uri: TARGET.to_string(),
            headers: request_headers(&[0x05], None),
        };
        let of_an_exchange = signer
            .sign(RequestMethod::Post, TARGET, &asked.headers, 1_000_000)
            .expect("a nonce");
        let of_a_blob = signer.sign_blob(&asked, 1_000_000).expect("a nonce");
        let bare = asked.headers.clone();
        asked.headers.extend(of_an_exchange);
        assert!(RequestSignature::read(&|name| field_value(&asked.headers, name)).is_ok());
        assert!(matches!(
            RequestSignature::read_blob(&asked),
            Err(Refusal::Profile)
        ));
        asked.headers = bare;
        asked.headers.extend(of_a_blob);
        assert!(RequestSignature::read_blob(&asked).is_ok());
        assert!(matches!(
            RequestSignature::read(&|name| field_value(&asked.headers, name)),
            Err(Refusal::Profile)
        ));
    }
}
