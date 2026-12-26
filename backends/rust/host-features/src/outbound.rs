// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! The credentials an outbound exchange presents (`sce-host-http-exchange`,
//! docs/SCE_HOST_FEATURES.md section 5; docs/adr/0150, D5): configured by the
//! deployment and named, each of a kind of a closed set, sent only to the
//! origins it names, its secrets the host's and never a statechart's.
//!
//! - **Where a secret is.** In the host's outbound credential store
//!   ([`sce_rust_session_store::OutboundCredentialStore`], sealed at rest under
//!   `sce_rust_crypto::sealed::Sealed`), and in the host's memory while it is
//!   used, as a [`Secret`], whose `Debug` writes `sce-secret` and which is
//!   wiped when it is dropped. A request names a credential and its header is
//!   written at each attempt, so neither the request an exchange keeps nor its
//!   result, nor what the host records of a start, holds one.
//! - **The host refreshes.** An access token is kept with its expiry, and
//!   obtained again from the token endpoint once less than the credential's
//!   `refresh_before_s` remains, or once a server answered it `401` with
//!   `error="invalid_token"` (RFC 6750 section 3.1).
//! - **A refresh token is redeemed once, across processes.** A refresh claims
//!   the credential's row by a write over the generation it read, calls the
//!   token endpoint only once its claim is written, and writes what the
//!   endpoint answered over the generation of its claim. A process that finds
//!   the row claimed waits for the claim's write and uses the token it wrote;
//!   one whose write is refused reads the token the winner wrote. A claim
//!   lapses after [`CLAIM_MS`], so a process that stopped while it held one
//!   holds no credential up for longer.
//! - **A start takes no refresh back.** The operator provisions a credential
//!   ([`provision_credential`]), or a server does at each start from the place
//!   its configuration names ([`keep_credential_provisioned`]). The refresh
//!   token there is spent once the endpoint rotated it, so the store keeps
//!   which one was given beside the one it came to, and a start whose
//!   configuration gives the same writes nothing.

use core::fmt;

use base64ct::{Base64, Encoding};
use sce_rust_crypto::equal::same_secret;
use sce_rust_runtime::helpers::url_encoding::url_encode;
use sce_rust_session_store::{
    Failure, OutboundCredentialStore, OutboundWrite, OutboundWritten, LATEST_MOMENT,
};
use serde_json::Value;
use zeroize::{Zeroize, Zeroizing};

use crate::clock::ClockSource;
use crate::http::{is_token, HttpRequest, HttpResponse};
use crate::{ReferenceHost, Transport};

/// The failure of an exchange whose credential the host does not present to
/// its URL: no credential of the name is configured, or the URL's origin is
/// not one the credential names. Nothing is sent.
pub(crate) const CREDENTIAL_REFUSED: &str = "credential_refused";

/// The failure of an exchange whose credential gives no header: it is not
/// provisioned, or its token endpoint refused it or did not answer.
pub(crate) const CREDENTIAL_UNAVAILABLE: &str = "credential_unavailable";

/// The longest name of a credential: the bound of an exchange's `credential`.
pub const CREDENTIAL_NAME_MAX: usize = 64;

/// The header fields a document does not write on an exchange: the host
/// writes the ones a credential carries.
pub(crate) const FIELDS_THE_HOST_WRITES: [&str; 3] =
    ["authorization", "proxy-authorization", "cookie"];

/// The header fields an exchange's result leaves out: what a server hands
/// back of a session or an authentication is the host's.
pub(crate) const FIELDS_LEFT_OUT: [&str; 3] = [
    "set-cookie",
    "authentication-info",
    "proxy-authentication-info",
];

/// How long a refresh is claimed for: longer than a token endpoint takes to
/// answer, after which another process takes the refresh over.
pub const CLAIM_MS: u64 = 60_000;

/// How long a refresh that finds the row claimed waits before it reads it
/// again.
const POLL_MS: u64 = 50;

/// How often the row of a credential is read before it is given up on. Each
/// round reads it once; a round that waits waits [`POLL_MS`], and no claim
/// outlasts [`CLAIM_MS`], so these rounds see every claim lapse.
const ROUNDS: u64 = CLAIM_MS / POLL_MS + 2;

/// A secret of an outbound credential, in the host's memory: its `Debug`
/// writes `sce-secret`, and its bytes are wiped when it is dropped.
#[derive(Clone)]
pub struct Secret(Zeroizing<Vec<u8>>);

impl Secret {
    /// The secret `bytes`.
    pub fn new(bytes: impl Into<Vec<u8>>) -> Self {
        Self(Zeroizing::new(bytes.into()))
    }

    /// Its bytes, for the moment they are written into a request.
    pub fn expose(&self) -> &[u8] {
        &self.0
    }

    /// Whether `self` and `other` are the same bytes, compared in time that
    /// does not depend on where they differ.
    fn same(&self, other: &Secret) -> bool {
        same_secret(self.expose(), other.expose())
    }

    /// Its bytes as text, `None` when they are not UTF-8.
    fn text(&self) -> Option<&str> {
        core::str::from_utf8(self.expose()).ok()
    }
}

impl fmt::Debug for Secret {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("sce-secret")
    }
}

/// The token endpoint of a credential the host obtains an access token for
/// (RFC 6749 section 3.2), and how early it obtains the next one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TokenEndpoint {
    /// The endpoint's `https` URL.
    pub url: String,
    /// The client's id; its secret is the credential's provisioned secret,
    /// presented by HTTP Basic (RFC 6749 section 2.3.1).
    pub client_id: String,
    /// The access token is obtained again once less than this many seconds of
    /// it remain. The deployment states it; it has no default.
    pub refresh_before_s: u32,
}

/// The kinds of credential, a closed set (docs/adr/0150, D5). Each kind's
/// secret is the one the operator provisions
/// ([`provision_credential`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CredentialKind {
    /// A static token, sent as `Authorization: Bearer` (RFC 6750); its secret
    /// is the token.
    Bearer,
    /// A user and a password, sent as `Authorization: Basic` (RFC 7617); its
    /// secret is the password.
    Basic { user: String },
    /// A header field and its value, for a key a service issues; its secret is
    /// the value.
    Header { field: String },
    /// An access token the client's own credentials obtain (RFC 6749 section
    /// 4.4), for `scope` and the resource `resource` (RFC 8707) when they are
    /// given; its secret is the client's.
    ClientCredentials {
        endpoint: TokenEndpoint,
        scope: Option<String>,
        resource: Option<String>,
    },
    /// An access token a refresh token obtains (RFC 6749 section 6), the
    /// refresh token the operator provisioned and each one the endpoint
    /// rotates it to; its secret is the client's.
    Refresh { endpoint: TokenEndpoint },
}

impl CredentialKind {
    /// The token endpoint of a kind that obtains its access token.
    fn endpoint(&self) -> Option<&TokenEndpoint> {
        match self {
            CredentialKind::ClientCredentials { endpoint, .. }
            | CredentialKind::Refresh { endpoint } => Some(endpoint),
            _ => None,
        }
    }
}

/// An origin: a scheme, a host and a port (RFC 6454).
#[derive(Debug, Clone, PartialEq, Eq)]
struct Origin {
    scheme: String,
    host: String,
    port: u16,
}

/// The origin of the `http` or `https` URL `url`, its scheme and host in
/// lower case and its port the scheme's when the URL gives none; `None` for a
/// text that is no such URL.
fn origin_of(url: &str) -> Option<Origin> {
    let (scheme, rest) = url.split_once("://")?;
    let scheme = scheme.to_ascii_lowercase();
    let default_port = match scheme.as_str() {
        "http" => 80,
        "https" => 443,
        _ => return None,
    };
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    let host_port = authority
        .rsplit_once('@')
        .map_or(authority, |(_, host_port)| host_port);
    let (host, port) = if let Some(bracketed) = host_port.strip_prefix('[') {
        let (address, after) = bracketed.split_once(']')?;
        let port = match after {
            "" => None,
            _ => Some(after.strip_prefix(':')?),
        };
        (format!("[{address}]"), port)
    } else {
        match host_port.rsplit_once(':') {
            Some((host, port)) => (host.to_string(), Some(port)),
            None => (host_port.to_string(), None),
        }
    };
    if host.is_empty() {
        return None;
    }
    let port = match port {
        None | Some("") => default_port,
        Some(digits) if digits.bytes().all(|b| b.is_ascii_digit()) => digits.parse().ok()?,
        Some(_) => return None,
    };
    Some(Origin {
        scheme,
        host: host.to_ascii_lowercase(),
        port,
    })
}

/// A credential the deployment configured (docs/adr/0150, D5).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OutboundCredential {
    name: String,
    kind: CredentialKind,
    origins: Vec<Origin>,
}

impl OutboundCredential {
    /// The credential `name` of `kind`, presented to `origins`, each an
    /// `http` or `https` URL of no path (`https://api.example.com`, or with a
    /// port); `None` for a name empty or longer than [`CREDENTIAL_NAME_MAX`],
    /// no origin or one that is none, a `header` field that is no field name
    /// or is one the host writes itself, a `basic` user with a colon in it
    /// (RFC 7617 section 2), or a token endpoint that is not `https` (RFC 6749
    /// section 3.2).
    pub fn new(name: &str, kind: CredentialKind, origins: &[&str]) -> Option<Self> {
        if name.is_empty() || name.len() > CREDENTIAL_NAME_MAX || origins.is_empty() {
            return None;
        }
        let origins = origins
            .iter()
            .map(|text| {
                let path = text
                    .split_once("://")?
                    .1
                    .split_once('/')
                    .map(|(_, path)| path);
                if path.is_some_and(|path| !path.is_empty()) {
                    return None;
                }
                origin_of(text)
            })
            .collect::<Option<Vec<_>>>()?;
        let acceptable = match &kind {
            CredentialKind::Bearer => true,
            CredentialKind::Basic { user } => !user.contains(':'),
            CredentialKind::Header { field } => {
                is_token(field)
                    && !FIELDS_THE_HOST_WRITES
                        .iter()
                        .any(|written| field.eq_ignore_ascii_case(written))
            }
            CredentialKind::ClientCredentials { endpoint, .. }
            | CredentialKind::Refresh { endpoint } => {
                origin_of(&endpoint.url).is_some_and(|origin| origin.scheme == "https")
            }
        };
        if !acceptable {
            return None;
        }
        Some(Self {
            name: name.to_string(),
            kind,
            origins,
        })
    }

    /// The name a request names it by.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Its kind.
    pub fn kind(&self) -> &CredentialKind {
        &self.kind
    }

    /// Whether it is presented to the origin of `url`.
    fn presented_to(&self, url: &str) -> bool {
        origin_of(url).is_some_and(|origin| self.origins.contains(&origin))
    }

    /// Whether the host obtains its access token, and so refreshes it.
    pub(crate) fn refreshes(&self) -> bool {
        self.kind.endpoint().is_some()
    }

    /// The header field a `header` credential writes.
    pub(crate) fn field(&self) -> Option<&str> {
        match &self.kind {
            CredentialKind::Header { field } => Some(field),
            _ => None,
        }
    }
}

/// What the store keeps of a credential, opened: the secret the operator
/// provisioned, the refresh token the host redeems next, and the access token
/// it obtained last.
struct Held {
    provisioned: Secret,
    refresh: Option<Secret>,
    access: Option<Secret>,
    /// The refresh token a configuration gave, which `refresh` was until the
    /// endpoint rotated it; none for a credential no configuration keeps
    /// provisioned ([`keep_credential_provisioned`]).
    given: Option<Secret>,
}

impl Held {
    /// The bytes the store keeps: each of the first three a byte that says
    /// whether it is there and, when it is, its length as four bytes, most
    /// significant first, and its bytes; then the fourth, written alike, only
    /// where it is there, so that a credential no configuration keeps is
    /// written as it was before there was one.
    fn encoded(&self) -> Zeroizing<Vec<u8>> {
        let mut bytes = Zeroizing::new(Vec::new());
        let first = [
            Some(&self.provisioned),
            self.refresh.as_ref(),
            self.access.as_ref(),
        ];
        for secret in first.into_iter().chain(self.given.as_ref().map(Some)) {
            match secret {
                None => bytes.push(0),
                Some(secret) => {
                    let length = u32::try_from(secret.expose().len())
                        .expect("a secret is shorter than 4 GiB");
                    bytes.push(1);
                    bytes.extend_from_slice(&length.to_be_bytes());
                    bytes.extend_from_slice(secret.expose());
                }
            }
        }
        bytes
    }

    /// What `bytes` keep, `None` for bytes that keep none.
    fn decoded(bytes: &[u8]) -> Option<Self> {
        let mut rest = bytes;
        let provisioned = Self::next(&mut rest)??;
        let refresh = Self::next(&mut rest)?;
        let access = Self::next(&mut rest)?;
        let given = if rest.is_empty() {
            None
        } else {
            Some(Self::next(&mut rest)??)
        };
        rest.is_empty().then_some(Self {
            provisioned,
            refresh,
            access,
            given,
        })
    }

    /// The secret `rest` begins with, or that it is not there, taken off it;
    /// `None` for bytes that say neither.
    fn next(rest: &mut &[u8]) -> Option<Option<Secret>> {
        let (present, after) = rest.split_first()?;
        match present {
            0 => {
                *rest = after;
                Some(None)
            }
            1 => {
                let (length, after) = after.split_first_chunk::<4>()?;
                let length = usize::try_from(u32::from_be_bytes(*length)).ok()?;
                let (secret, after) = after.split_at_checked(length)?;
                *rest = after;
                Some(Some(Secret::new(secret)))
            }
            _ => None,
        }
    }
}

/// Provision the credential `name` in `store` as the operator does: its
/// `secret` (a `bearer` token, a `basic` password, a `header` value, or the
/// client's secret of the two kinds that obtain an access token) and, for
/// `oauth2-refresh`, the refresh token it is first redeemed with; no access
/// token. Whatever the store held of it is replaced. The generation it is
/// written at.
pub fn provision_credential(
    store: &dyn OutboundCredentialStore,
    name: &str,
    secret: &Secret,
    refresh_token: Option<&Secret>,
) -> Result<u64, Failure> {
    let held = Held {
        provisioned: secret.clone(),
        refresh: refresh_token.cloned(),
        access: None,
        given: None,
    };
    store.provision_outbound(name, &held.encoded())
}

/// Hold the credential `name` in `store` to the `secret` and the
/// `refresh_token` a configuration gives it, as
/// [`provision_credential`] takes them: what a server does at each of its
/// starts. Whether it wrote.
///
/// Only what the configuration changed since is written. The same secret and
/// the same refresh token leave the row as it is, with the access token it
/// holds and the refresh token the endpoint rotated the given one to: the
/// given one is spent, and putting it back would end the grant (RFC 9700
/// section 4.14.2). Another refresh token replaces the one the row came to,
/// and another secret alone keeps it. A refresh another process has claimed is
/// waited for where its refresh token is kept, by `clock`, since a write over
/// it would lose the token it is answered.
///
/// A row that does not say which refresh token it was given, written by
/// [`provision_credential`], is replaced.
///
/// # Errors
///
/// The store's failure, or one of kind
/// [`FailureKind::Away`](sce_rust_session_store::FailureKind::Away) where
/// other processes held the row for longer than a claim lasts.
pub fn keep_credential_provisioned(
    store: &dyn OutboundCredentialStore,
    clock: &mut dyn ClockSource,
    name: &str,
    secret: &Secret,
    refresh_token: Option<&Secret>,
) -> Result<bool, Failure> {
    let same = |held: Option<&Secret>, given: Option<&Secret>| match (held, given) {
        (Some(held), Some(given)) => held.same(given),
        (None, None) => true,
        (Some(_), None) | (None, Some(_)) => false,
    };
    // As many rounds as see every claim lapse (`access_token`).
    for _ in 0..ROUNDS {
        let Some(mut row) = store.outbound_credential(name)? else {
            let first = Held {
                provisioned: secret.clone(),
                refresh: refresh_token.cloned(),
                access: None,
                given: refresh_token.cloned(),
            };
            if store
                .provision_outbound_first(name, &first.encoded())?
                .is_some()
            {
                return Ok(true);
            }
            // Another process of the store provisioned it since it was read.
            continue;
        };
        let held = Held::decoded(&row.secrets);
        row.secrets.zeroize();
        // The refresh token the row came to, where it came from the given one.
        let kept = held.as_ref().filter(|held| {
            same(held.given.as_ref(), refresh_token)
                && held.refresh.is_some() == refresh_token.is_some()
        });
        if kept.is_some_and(|held| held.provisioned.same(secret)) {
            return Ok(false);
        }
        let now_ms = clock
            .read()
            .and_then(|reading| u64::try_from(reading.utc_ms).ok())
            .unwrap_or(0);
        if kept.is_some() && row.claimed_until_ms > now_ms {
            clock.sleep(POLL_MS);
            continue;
        }
        let next = Held {
            provisioned: secret.clone(),
            refresh: match kept {
                Some(held) => held.refresh.clone(),
                None => refresh_token.cloned(),
            },
            access: None,
            given: refresh_token.cloned(),
        };
        let mut write = OutboundWrite {
            secrets: Some(next.encoded().to_vec()),
            expires_ms: 0,
            claimed_until_ms: 0,
        };
        let written = store.write_outbound(name, row.generation, &write);
        if let Some(secrets) = write.secrets.as_mut() {
            secrets.zeroize();
        }
        match written? {
            OutboundWritten::Written { .. } => return Ok(true),
            // Another process wrote or removed the row since it was read.
            OutboundWritten::Moved(_) | OutboundWritten::Gone => {}
        }
    }
    Err(Failure::new(format!(
        "the credential {name} was held by the refreshes of other processes for longer than a \
         claim lasts"
    )))
}

/// Whether the host presents the credential `name` to `url`: `Ok` for no
/// credential (an empty name), or one configured whose origins hold the URL's;
/// otherwise [`CREDENTIAL_REFUSED`].
pub(crate) fn admits<T: Transport>(
    host: &ReferenceHost<T>,
    name: &str,
    url: &str,
) -> Result<(), &'static str> {
    if name.is_empty() {
        return Ok(());
    }
    match host.outbound_credentials.get(name) {
        Some(credential) if credential.presented_to(url) => Ok(()),
        _ => Err(CREDENTIAL_REFUSED),
    }
}

/// The header an attempt carries for a credential.
pub(crate) struct Presented {
    /// The header field.
    pub(crate) field: String,
    /// Its value, in memory that is wiped when it is dropped.
    pub(crate) value: Zeroizing<String>,
    /// The access token the value holds, for a kind that obtains one.
    pub(crate) access: Option<Secret>,
}

/// The header an attempt carries for `credential`. `rejected` is an access
/// token a server answered `invalid_token`, which is not presented again. A
/// wait for another process's refresh ends at `deadline_at`, a monotonic
/// reading, when it is given.
pub(crate) fn header<T: Transport>(
    host: &mut ReferenceHost<T>,
    credential: &OutboundCredential,
    rejected: Option<&Secret>,
    deadline_at: Option<i64>,
) -> Result<Presented, &'static str> {
    let authorization = |value: Zeroizing<String>, access: Option<Secret>| Presented {
        field: "Authorization".to_string(),
        value,
        access,
    };
    if let Some(endpoint) = credential.kind.endpoint() {
        let access = access_token(host, credential, endpoint, rejected, deadline_at)?;
        let value = bearer(&access)?;
        return Ok(authorization(value, Some(access)));
    }
    let held = match host.outbound.outbound_credential(&credential.name) {
        Ok(Some(mut row)) => {
            let held = Held::decoded(&row.secrets);
            row.secrets.zeroize();
            held.ok_or(CREDENTIAL_UNAVAILABLE)?
        }
        Ok(None) => return Err(CREDENTIAL_UNAVAILABLE),
        Err(why) => {
            sce_rust_runtime::sce_log_info!(
                "credential {}: the store was not read, {why}",
                credential.name
            );
            return Err(CREDENTIAL_UNAVAILABLE);
        }
    };
    let secret = held.provisioned.text().ok_or(CREDENTIAL_UNAVAILABLE)?;
    match &credential.kind {
        CredentialKind::Bearer => Ok(authorization(bearer(&held.provisioned)?, None)),
        CredentialKind::Basic { user } => {
            let pair = Zeroizing::new(format!("{user}:{secret}"));
            let encoded = Zeroizing::new(Base64::encode_string(pair.as_bytes()));
            Ok(authorization(
                Zeroizing::new(format!("Basic {}", encoded.as_str())),
                None,
            ))
        }
        CredentialKind::Header { field } => Ok(Presented {
            field: field.clone(),
            value: Zeroizing::new(secret.to_string()),
            access: None,
        }),
        CredentialKind::ClientCredentials { .. } | CredentialKind::Refresh { .. } => {
            unreachable!("a kind with a token endpoint is answered above")
        }
    }
}

/// The value of `Authorization` that presents `token` (RFC 6750 section 2.1).
fn bearer(token: &Secret) -> Result<Zeroizing<String>, &'static str> {
    let token = token.text().ok_or(CREDENTIAL_UNAVAILABLE)?;
    Ok(Zeroizing::new(format!("Bearer {token}")))
}

/// Whether `response` answers that the access token it was sent with is not
/// valid: a `401` whose `WWW-Authenticate` holds a `Bearer` challenge with
/// `error="invalid_token"` (RFC 6750 section 3.1).
pub(crate) fn rejects_the_token(response: &HttpResponse) -> bool {
    response.status == 401
        && response
            .headers
            .iter()
            .filter(|(name, _)| name.eq_ignore_ascii_case("www-authenticate"))
            .any(|(_, value)| {
                let lower = value.to_ascii_lowercase();
                let bearer = lower.starts_with("bearer ")
                    || lower.contains(", bearer ")
                    || lower.contains(",bearer ");
                bearer
                    && (lower.contains("error=\"invalid_token\"")
                        || lower.contains("error=invalid_token"))
            })
}

/// The access token of `credential`: the one the store keeps while more than
/// its endpoint's `refresh_before_s` of it remains and no server rejected it,
/// and otherwise one a refresh obtains (module documentation).
fn access_token<T: Transport>(
    host: &mut ReferenceHost<T>,
    credential: &OutboundCredential,
    endpoint: &TokenEndpoint,
    rejected: Option<&Secret>,
    deadline_at: Option<i64>,
) -> Result<Secret, &'static str> {
    let name = credential.name.as_str();
    let early_ms = u64::from(endpoint.refresh_before_s).saturating_mul(1_000);
    for _ in 0..ROUNDS {
        let Some(reading) = host.clock.read() else {
            return Err(CREDENTIAL_UNAVAILABLE);
        };
        let now_ms = u64::try_from(reading.utc_ms).map_err(|_| CREDENTIAL_UNAVAILABLE)?;
        let mut row = match host.outbound.outbound_credential(name) {
            Ok(Some(row)) => row,
            Ok(None) => return Err(CREDENTIAL_UNAVAILABLE),
            Err(why) => {
                sce_rust_runtime::sce_log_info!("credential {name}: the store was not read, {why}");
                return Err(CREDENTIAL_UNAVAILABLE);
            }
        };
        let held = Held::decoded(&row.secrets);
        row.secrets.zeroize();
        let held = held.ok_or(CREDENTIAL_UNAVAILABLE)?;
        if let Some(access) = &held.access {
            let fresh = now_ms.saturating_add(early_ms) < row.expires_ms;
            let refused = rejected.is_some_and(|rejected| rejected.same(access));
            if fresh && !refused {
                return Ok(access.clone());
            }
        }
        if row.claimed_until_ms > now_ms {
            if deadline_at.is_some_and(|at| {
                reading
                    .monotonic_ms
                    .saturating_add(i64::try_from(POLL_MS).unwrap_or(i64::MAX))
                    > at
            }) {
                return Err(CREDENTIAL_UNAVAILABLE);
            }
            host.clock.sleep(POLL_MS);
            continue;
        }
        let claim = OutboundWrite {
            secrets: None,
            expires_ms: row.expires_ms,
            claimed_until_ms: now_ms.saturating_add(CLAIM_MS),
        };
        let claimed = match host.outbound.write_outbound(name, row.generation, &claim) {
            Ok(OutboundWritten::Written { generation }) => generation,
            // Another process claimed or wrote it since it was read.
            Ok(OutboundWritten::Moved(_)) => continue,
            Ok(OutboundWritten::Gone) => return Err(CREDENTIAL_UNAVAILABLE),
            Err(why) => {
                sce_rust_runtime::sce_log_info!("credential {name}: no claim was written, {why}");
                return Err(CREDENTIAL_UNAVAILABLE);
            }
        };
        match redeem(host, credential, endpoint, held, claimed, row.expires_ms) {
            Redeemed::Token(access) => return Ok(access),
            // The claim lapsed and another process wrote: its token is read.
            Redeemed::Lost => continue,
            Redeemed::Refused => return Err(CREDENTIAL_UNAVAILABLE),
        }
    }
    Err(CREDENTIAL_UNAVAILABLE)
}

/// What a call of the token endpoint came to.
enum Redeemed {
    /// The access token the endpoint answered, written over the claim.
    Token(Secret),
    /// The endpoint answered and the write over the claim was refused: another
    /// process wrote the row since.
    Lost,
    /// The endpoint refused the grant, or did not answer.
    Refused,
}

/// What a token endpoint answered (RFC 6749 section 5.1).
struct Token {
    access: Secret,
    expires_in_s: Option<u64>,
    refresh: Option<Secret>,
}

/// Call the token endpoint of `credential` under the claim written at
/// `claimed`, and write what it answers over that claim; on a refusal, give
/// the claim up, the expiry `expires_ms` it held kept.
fn redeem<T: Transport>(
    host: &mut ReferenceHost<T>,
    credential: &OutboundCredential,
    endpoint: &TokenEndpoint,
    held: Held,
    claimed: u64,
    expires_ms: u64,
) -> Redeemed {
    let name = credential.name.as_str();
    let token = held
        .provisioned
        .text()
        .and_then(|client_secret| {
            let form = grant(&credential.kind, held.refresh.as_ref())?;
            Some((client_secret, form))
        })
        .and_then(|(client_secret, form)| {
            let pair = Zeroizing::new(format!(
                "{}:{}",
                url_encode(&endpoint.client_id),
                Zeroizing::new(url_encode(client_secret)).as_str()
            ));
            let mut request = HttpRequest {
                method: "POST".to_string(),
                url: endpoint.url.clone(),
                headers: vec![
                    (
                        "Content-Type".to_string(),
                        "application/x-www-form-urlencoded".to_string(),
                    ),
                    ("Accept".to_string(), "application/json".to_string()),
                    (
                        "Authorization".to_string(),
                        format!("Basic {}", Base64::encode_string(pair.as_bytes())),
                    ),
                ],
                body: form.as_str().to_owned(),
            };
            let answer = host.transport.exchange(&request);
            request.body.zeroize();
            for (_, value) in &mut request.headers {
                value.zeroize();
            }
            match answer {
                Ok(Some(response)) => token_of(name, response),
                Ok(None) | Err(_) => {
                    sce_rust_runtime::sce_log_info!(
                        "credential {name}: the token endpoint did not answer"
                    );
                    None
                }
            }
        });
    let Some(token) = token else {
        let release = OutboundWrite {
            secrets: None,
            expires_ms,
            claimed_until_ms: 0,
        };
        let _ = host.outbound.write_outbound(name, claimed, &release);
        return Redeemed::Refused;
    };
    let now_ms = host
        .clock
        .read()
        .and_then(|reading| u64::try_from(reading.utc_ms).ok())
        .unwrap_or(0);
    let expires_ms = token.expires_in_s.map_or(LATEST_MOMENT, |seconds| {
        now_ms.saturating_add(seconds.saturating_mul(1_000))
    });
    let kept = Held {
        provisioned: held.provisioned,
        refresh: token.refresh.or(held.refresh),
        access: Some(token.access.clone()),
        given: held.given,
    };
    let mut write = OutboundWrite {
        secrets: Some(kept.encoded().to_vec()),
        expires_ms,
        claimed_until_ms: 0,
    };
    let written = host.outbound.write_outbound(name, claimed, &write);
    if let Some(secrets) = write.secrets.as_mut() {
        secrets.zeroize();
    }
    match written {
        Ok(OutboundWritten::Written { .. }) => Redeemed::Token(token.access),
        Ok(OutboundWritten::Moved(_)) => Redeemed::Lost,
        Ok(OutboundWritten::Gone) => Redeemed::Refused,
        Err(why) => {
            sce_rust_runtime::sce_log_info!(
                "credential {name}: the refresh was not written, {why}"
            );
            Redeemed::Refused
        }
    }
}

/// The form a token request of `kind` sends (RFC 6749 sections 4.4.2 and 6),
/// `refresh` the refresh token it redeems; `None` for a refresh with no token
/// or one that is not text.
fn grant(kind: &CredentialKind, refresh: Option<&Secret>) -> Option<Zeroizing<String>> {
    match kind {
        CredentialKind::ClientCredentials {
            scope, resource, ..
        } => {
            let mut form = String::from("grant_type=client_credentials");
            if let Some(scope) = scope {
                form.push_str("&scope=");
                form.push_str(&url_encode(scope));
            }
            if let Some(resource) = resource {
                form.push_str("&resource=");
                form.push_str(&url_encode(resource));
            }
            Some(Zeroizing::new(form))
        }
        CredentialKind::Refresh { .. } => {
            let token = Zeroizing::new(url_encode(refresh?.text()?));
            Some(Zeroizing::new(format!(
                "grant_type=refresh_token&refresh_token={}",
                token.as_str()
            )))
        }
        _ => None,
    }
}

/// The code a token endpoint refuses by (RFC 6749 section 5.2, RFC 8707
/// section 2), or that it gave none of them: what an endpoint writes in its
/// place may repeat the secret it was sent, and is logged nowhere.
fn refusal_code(error: Option<&Value>) -> &'static str {
    let given = error.and_then(Value::as_str);
    [
        "invalid_request",
        "invalid_client",
        "invalid_grant",
        "unauthorized_client",
        "unsupported_grant_type",
        "invalid_scope",
        "invalid_target",
    ]
    .into_iter()
    .find(|code| given == Some(*code))
    .unwrap_or("and no error code of OAuth 2.0")
}

/// The token a token endpoint's `response` answers: a `200` whose body is a
/// JSON object with an `access_token`, a `token_type` of `Bearer`, and an
/// `expires_in` and a `refresh_token` when it gives them; `None` for any
/// other answer, `invalid_grant` among them (RFC 6749 section 5.2).
fn token_of(name: &str, mut response: HttpResponse) -> Option<Token> {
    let parsed = serde_json::from_slice::<Value>(&response.body);
    response.body.zeroize();
    let Ok(Value::Object(mut members)) = parsed else {
        sce_rust_runtime::sce_log_info!(
            "credential {name}: the token endpoint answered {} and no JSON object",
            response.status
        );
        return None;
    };
    if response.status != 200 {
        sce_rust_runtime::sce_log_info!(
            "credential {name}: the token endpoint answered {} {}",
            response.status,
            refusal_code(members.get("error"))
        );
        return None;
    }
    let secret = |value: Option<Value>| match value {
        Some(Value::String(text)) => Some(Secret::new(text.into_bytes())),
        _ => None,
    };
    let access = secret(members.remove("access_token"));
    let refresh = secret(members.remove("refresh_token"));
    let bearer = members
        .get("token_type")
        .and_then(Value::as_str)
        .is_some_and(|kind| kind.eq_ignore_ascii_case("bearer"));
    let expires_in_s = match members.get("expires_in") {
        None => None,
        Some(seconds) => Some(seconds.as_u64()?),
    };
    match access {
        Some(access) if bearer => Some(Token {
            access,
            expires_in_s,
            refresh,
        }),
        _ => {
            sce_rust_runtime::sce_log_info!(
                "credential {name}: the token endpoint answered no bearer token"
            );
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Red if a default port were not the scheme's, a host's case were kept,
    /// or a user's part of the authority were read as the host.
    #[test]
    fn an_origin_is_a_scheme_a_host_and_a_port() {
        let origin = |scheme: &str, host: &str, port: u16| {
            Some(Origin {
                scheme: scheme.to_string(),
                host: host.to_string(),
                port,
            })
        };
        assert_eq!(
            origin_of("https://API.example.com/orders?x=1"),
            origin("https", "api.example.com", 443)
        );
        assert_eq!(
            origin_of("http://api.example.com:8000"),
            origin("http", "api.example.com", 8000)
        );
        assert_eq!(
            origin_of("https://user@evil.example.com@api.example.com/"),
            origin("https", "api.example.com", 443)
        );
        assert_eq!(
            origin_of("https://[2001:db8::1]:8443/x"),
            origin("https", "[2001:db8::1]", 8443)
        );
        for text in [
            "ftp://api.example.com",
            "https://",
            "https://host:port",
            "api.example.com",
        ] {
            assert_eq!(origin_of(text), None, "{text}");
        }
    }

    /// Red if a secret were left out of the kept bytes, or bytes that keep
    /// none were read as some.
    #[test]
    fn what_the_store_keeps_reads_back_as_itself() {
        let held = Held {
            provisioned: Secret::new(b"client secret".to_vec()),
            refresh: None,
            access: Some(Secret::new(b"access".to_vec())),
            given: None,
        };
        let bytes = held.encoded();
        let read = Held::decoded(&bytes).expect("the kept bytes");
        assert_eq!(read.provisioned.expose(), b"client secret");
        assert!(read.refresh.is_none());
        assert_eq!(read.access.expect("an access token").expose(), b"access");
        assert!(read.given.is_none());
        let kept = Held {
            given: Some(Secret::new(b"r1".to_vec())),
            ..Held::decoded(&bytes).expect("the kept bytes")
        };
        let longer = kept.encoded();
        assert_eq!(
            longer[..bytes.len()],
            bytes[..],
            "the first three as before"
        );
        let read = Held::decoded(&longer).expect("the kept bytes");
        assert_eq!(read.given.expect("the given token").expose(), b"r1");
        assert!(Held::decoded(&[&longer[..], &[0]].concat()).is_none());
        assert!(Held::decoded(&[1, 0, 0, 0, 9, b'x']).is_none());
        assert!(Held::decoded(&[0, 0, 0]).is_none(), "no provisioned secret");
        assert!(Held::decoded(&[]).is_none());
    }

    /// Red if a `Debug` wrote the secret's bytes.
    #[test]
    fn a_secret_is_written_as_sce_secret() {
        assert_eq!(
            format!("{:?}", Secret::new(b"hunter2".to_vec())),
            "sce-secret"
        );
    }

    /// Red if another challenge's `invalid_token`, or a status other than
    /// `401`, were read as a rejected token.
    #[test]
    fn a_401_with_invalid_token_rejects_the_token() {
        let answered = |status: u16, challenge: &str| HttpResponse {
            status,
            headers: vec![("WWW-Authenticate".to_string(), challenge.to_string())],
            body: Vec::new(),
        };
        assert!(rejects_the_token(&answered(
            401,
            r#"Bearer realm="api", error="invalid_token""#
        )));
        assert!(rejects_the_token(&answered(
            401,
            r#"Basic realm="api", Bearer error="invalid_token""#
        )));
        assert!(!rejects_the_token(&answered(
            401,
            r#"Bearer realm="api", error="insufficient_scope""#
        )));
        assert!(!rejects_the_token(&answered(
            403,
            r#"Bearer error="invalid_token""#
        )));
        assert!(!rejects_the_token(&answered(401, r#"Basic realm="api""#)));
    }
}
