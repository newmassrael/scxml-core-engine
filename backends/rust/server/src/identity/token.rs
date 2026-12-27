// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! An ID token as a provider answers it (OpenID Connect Core 1.0, section 2): a compact JWS, and
//! what of its claims is judged (section 3.1.3.7).

use base64ct::{Base64UrlUnpadded, Encoding as _};
use sce_rust_mesh::https::principal::{Awaited, ProofRefused};
use sce_rust_runtime::json::{self, Value};
use sce_rust_session_store::Person;

use super::keys::Algorithm;
use super::{Fault, Lacking};

/// How far the provider's clock and the server's may stand apart.
pub(super) const SKEW_MS: u64 = 60_000;

/// The most containers and values a token's two parts are read to.
const DEPTH_MOST: usize = 8;
const VALUES_MOST: usize = 1024;

/// The most bytes of a method that is kept: a longer one is said as the protocol's own name.
const METHOD_MOST: usize = 64;

/// A token taken apart, its signature not yet judged.
pub(super) struct Token<'a> {
    pub(super) algorithm: Algorithm,
    pub(super) key: Option<String>,
    /// What the signature is over: the first two parts as they came.
    pub(super) signed: &'a str,
    pub(super) signature: Vec<u8>,
    claims: Value,
}

/// What a token is judged by.
pub(super) struct Expected<'a> {
    pub(super) issuer: &'a str,
    pub(super) client_id: &'a str,
    pub(super) nonce: &'a str,
    pub(super) awaited: &'a Awaited<'a>,
    pub(super) max_age_ms: u64,
    /// The claim that is the person's subject.
    pub(super) subject: &'a str,
}

impl<'a> Token<'a> {
    /// Take `text` apart. What is wrong here is the provider's: a client chooses a code, and never
    /// a byte of the token the provider answers it with.
    pub(super) fn read(text: &'a str) -> Result<Self, Lacking> {
        let (signed, signature) = text.rsplit_once('.').ok_or(Lacking::Token)?;
        let (header, claims) = signed.split_once('.').ok_or(Lacking::Token)?;
        let header = part(header)?;
        // RFC 7515, section 4.1.11: what a header says must be understood, and is not, is refused.
        if header.member("crit").is_some() {
            return Err(Lacking::Token);
        }
        let Some(Value::Text(algorithm)) = header.member("alg") else {
            return Err(Lacking::Token);
        };
        Ok(Self {
            algorithm: Algorithm::named(algorithm).ok_or(Lacking::Algorithm)?,
            key: text_of(&header, "kid").map(str::to_string),
            signed,
            signature: Base64UrlUnpadded::decode_vec(signature).map_err(|_| Lacking::Token)?,
            claims: part(claims)?,
        })
    }

    /// The person the token names, when its claims are the ones `expected` at `now_ms`. Its
    /// signature is judged before.
    pub(super) fn person(&self, expected: &Expected<'_>, now_ms: u64) -> Result<Person, Fault> {
        let claim = |name: &str| text_of(&self.claims, name);
        if claim("iss") != Some(expected.issuer) {
            return Err(ProofRefused::Issuer.into());
        }
        let client = Value::Text(expected.client_id.to_string());
        let ours = |audience: &Value| *audience == client;
        let for_this_client = match self.claims.member("aud") {
            Some(Value::Array(audiences)) => audiences.len() == 1 && audiences.iter().all(ours),
            Some(audience) => ours(audience),
            None => false,
        };
        let party = self.claims.member("azp");
        if !for_this_client || !party.is_none_or(ours) {
            return Err(ProofRefused::Audience.into());
        }
        if claim("nonce") != Some(expected.nonce) {
            return Err(ProofRefused::Challenge.into());
        }
        let expires_ms = self.moment("exp")?.ok_or(Lacking::Token)?;
        let issued_ms = self.moment("iat")?.ok_or(Lacking::Token)?;
        let from_ms = self.moment("nbf")?.unwrap_or(0);
        // OpenID Connect Core 1.0, section 3.1.2.1: a token answered to a request that said
        // `max_age` must state it. A provider that does not would have everyone refused.
        let proved_ms = self.moment("auth_time")?.ok_or(Lacking::AuthTime)?;
        let latest_ms = now_ms.saturating_add(SKEW_MS);
        if now_ms >= expires_ms.saturating_add(SKEW_MS)
            || [issued_ms, from_ms, proved_ms]
                .iter()
                .any(|moment_ms| *moment_ms > latest_ms)
        {
            return Err(ProofRefused::Time.into());
        }
        let subject = claim(expected.subject)
            .filter(|subject| (1..=255).contains(&subject.len()))
            .ok_or(Lacking::Subject)?;
        // Last: a proof that is of too old an authentication is told apart only where it is good.
        if !expected
            .awaited
            .takes(proved_ms, expected.max_age_ms, SKEW_MS, now_ms)
        {
            return Err(ProofRefused::NotFresh.into());
        }
        Ok(Person {
            issuer: expected.issuer.to_string(),
            subject: subject.to_string(),
            proved_ms,
            method: self.method().to_string(),
        })
    }

    /// How the person was authenticated: the first of `amr` (RFC 8176), or the protocol's name.
    fn method(&self) -> &str {
        match self.claims.member("amr") {
            Some(Value::Array(methods)) => match methods.first() {
                Some(Value::Text(method)) if (1..=METHOD_MOST).contains(&method.len()) => method,
                _ => "oidc",
            },
            _ => "oidc",
        }
    }

    /// The moment the claim `name` states, in milliseconds: a number of seconds since the epoch,
    /// which may have a fraction (RFC 7519, section 2, `NumericDate`).
    fn moment(&self, name: &str) -> Result<Option<u64>, Lacking> {
        /// The seconds of a moment some hundred thousand years on, which a millisecond of still
        /// fits a number exactly.
        const LATEST_S: f64 = 4_000_000_000_000.0;
        let Some(value) = self.claims.member(name) else {
            return Ok(None);
        };
        let Value::Number(spelled) = value else {
            return Err(Lacking::Token);
        };
        spelled
            .parse::<f64>()
            .ok()
            .filter(|seconds| (0.0..=LATEST_S).contains(seconds))
            .map(|seconds| Some((seconds * 1000.0) as u64))
            .ok_or(Lacking::Token)
    }
}

fn part(text: &str) -> Result<Value, Lacking> {
    let bytes = Base64UrlUnpadded::decode_vec(text).map_err(|_| Lacking::Token)?;
    let text = std::str::from_utf8(&bytes).map_err(|_| Lacking::Token)?;
    match json::parse_within(text, DEPTH_MOST, VALUES_MOST) {
        Ok(value @ Value::Object(_)) => Ok(value),
        _ => Err(Lacking::Token),
    }
}

fn text_of<'v>(object: &'v Value, name: &str) -> Option<&'v str> {
    match object.member(name) {
        Some(Value::Text(text)) => Some(text),
        _ => None,
    }
}
