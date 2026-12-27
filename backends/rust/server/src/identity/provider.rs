// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The identity provider a verifier is configured for: what it publishes (OpenID Connect
//! Discovery 1.0), held as long as it says, and its token endpoint (RFC 6749, section 4.1.3).

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use base64ct::{Base64, Encoding as _};
use sce_rust_host_features::{HttpRequest, HttpResponse, TransportFailure};
use sce_rust_mesh::https::principal::{ProofRefused, Unjudged};
use sce_rust_runtime::json::{self, Value};
use sce_rust_tls::CryptoProvider;

use super::keys::{self, Algorithm, Key};
use super::network::{origin, Reach};
use super::{Carried, Fault, Lacking, Settings};

/// The least and the most a published answer is held, whatever its `max-age`, and what one that
/// states none is held.
const HELD_LEAST_MS: u64 = 60_000;
const HELD_MOST_MS: u64 = 86_400_000;
const HELD_UNSAID_MS: u64 = 3_600_000;

/// How often the keys are read again for a token that names one nobody published.
const AGAIN_MS: u64 = 60_000;

/// The most containers and values an answer of the provider is read to.
const DEPTH_MOST: usize = 16;
const VALUES_MOST: usize = 8192;

/// What the provider publishes, as it was read.
#[derive(Debug, Clone)]
pub(super) struct Published {
    pub(super) authorization_endpoint: String,
    /// Where a person's session with the provider is ended (OpenID Connect RP-Initiated Logout
    /// 1.0, section 2.1), where it publishes an address that is one.
    end_session_endpoint: Option<String>,
    token_endpoint: String,
    keys_at: String,
    /// Whether an authorization answer states its issuer (RFC 9207, section 3).
    pub(super) states_issuer: bool,
    /// Whether the client's secret goes in the body of a request, and not in its `Authorization`.
    posts_secret: bool,
    pub(super) algorithms: Vec<Algorithm>,
    pub(super) keys: Vec<Key>,
    /// The moments it is held between: when it was read, and until when.
    from_ms: u64,
    until_ms: u64,
}

pub(super) struct Provider {
    issuer: String,
    reach: Box<dyn Reach>,
    crypto: Arc<CryptoProvider>,
    held: Mutex<Option<Arc<Published>>>,
    /// Held by whoever reads what is published, so that one does and the others take what it read;
    /// and when the keys were last asked for.
    asked_ms: Mutex<Option<u64>>,
}

fn lock<T>(held: &Mutex<T>) -> MutexGuard<'_, T> {
    held.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Provider {
    pub(super) fn new(issuer: &str, reach: Box<dyn Reach>, crypto: Arc<CryptoProvider>) -> Self {
        Self {
            issuer: issuer.to_string(),
            reach,
            crypto,
            held: Mutex::new(None),
            asked_ms: Mutex::new(None),
        }
    }

    pub(super) fn crypto(&self) -> &CryptoProvider {
        &self.crypto
    }

    /// What was read and may still be held at `now_ms`.
    pub(super) fn held(&self, now_ms: u64) -> Option<Arc<Published>> {
        lock(&self.held)
            .as_ref()
            .filter(|published| (published.from_ms..published.until_ms).contains(&now_ms))
            .map(Arc::clone)
    }

    /// What the provider publishes: as it is held, or read now.
    pub(super) fn published(&self, now_ms: u64) -> Result<Arc<Published>, Fault> {
        if let Some(held) = self.held(now_ms) {
            return Ok(held);
        }
        let mut asked_ms = lock(&self.asked_ms);
        if let Some(held) = self.held(now_ms) {
            return Ok(held);
        }
        let published = Arc::new(self.read(now_ms)?);
        *asked_ms = Some(now_ms);
        *lock(&self.held) = Some(Arc::clone(&published));
        Ok(published)
    }

    /// What the provider publishes now, for a token that names a key `seen` does not hold: `None`
    /// when the keys were asked for less than a minute ago and nothing was read since `seen`.
    pub(super) fn published_since(
        &self,
        seen: &Arc<Published>,
        now_ms: u64,
    ) -> Result<Option<Arc<Published>>, Fault> {
        let mut asked_ms = lock(&self.asked_ms);
        if let Some(held) = self
            .held(now_ms)
            .filter(|published| !Arc::ptr_eq(published, seen))
        {
            return Ok(Some(held));
        }
        let lately = asked_ms.is_some_and(|asked_ms| {
            (asked_ms..asked_ms.saturating_add(AGAIN_MS)).contains(&now_ms)
        });
        if lately {
            return Ok(None);
        }
        // Before the answer: a provider that does not answer is not asked by each token either.
        *asked_ms = Some(now_ms);
        let (keys, held_ms) = self.keys(&seen.keys_at)?;
        let published = Arc::new(Published {
            keys,
            from_ms: now_ms,
            until_ms: seen.until_ms.min(now_ms.saturating_add(held_ms)),
            ..Published::clone(seen)
        });
        *lock(&self.held) = Some(Arc::clone(&published));
        Ok(Some(published))
    }

    /// Read the provider's document and its keys, and judge what it can do.
    fn read(&self, now_ms: u64) -> Result<Published, Fault> {
        let at = format!(
            "{}/.well-known/openid-configuration",
            self.issuer.strip_suffix('/').unwrap_or(&self.issuer)
        );
        let (document, held_ms) = self.get(&at)?;
        let text = |name: &str| match document.member(name) {
            Some(Value::Text(text)) => Some(text.as_str()),
            _ => None,
        };
        let names = |name: &str, said: &str| match document.member(name) {
            Some(Value::Array(names)) => Some(names.contains(&Value::Text(said.to_string()))),
            _ => None,
        };
        // OpenID Connect Discovery 1.0, section 4.3: the document is the issuer's own.
        if text("issuer") != Some(self.issuer.as_str()) {
            return Err(Lacking::Issuer.into());
        }
        let address = |name: &str| {
            text(name)
                .filter(|url| origin(url).is_some())
                .map(str::to_string)
                .ok_or(Lacking::Address)
        };
        // RFC 8414, section 2: one that states none may take it all the same.
        if names("code_challenge_methods_supported", "S256") == Some(false) {
            return Err(Lacking::Challenge.into());
        }
        let algorithms: Vec<Algorithm> = Algorithm::ALL
            .into_iter()
            .filter(|algorithm| {
                names("id_token_signing_alg_values_supported", algorithm.name()) == Some(true)
                    && algorithm.verified_by(&self.crypto)
            })
            .collect();
        if algorithms.is_empty() {
            return Err(Lacking::Algorithm.into());
        }
        // OpenID Connect Discovery 1.0, section 3: `client_secret_basic` where none is stated.
        let offers = |way: &str| names("token_endpoint_auth_methods_supported", way);
        let posts_secret = match (offers("client_secret_basic"), offers("client_secret_post")) {
            (None | Some(true), _) => false,
            (Some(false), Some(true)) => true,
            (Some(false), _) => return Err(Lacking::Authentication.into()),
        };
        let keys_at = address("jwks_uri")?;
        let (keys, keys_held_ms) = self.keys(&keys_at)?;
        Ok(Published {
            authorization_endpoint: address("authorization_endpoint")?,
            // Nothing signs in or fails to by it, so one that is no address is as none.
            end_session_endpoint: address("end_session_endpoint").ok(),
            token_endpoint: address("token_endpoint")?,
            keys_at,
            states_issuer: document.member("authorization_response_iss_parameter_supported")
                == Some(&Value::Bool(true)),
            posts_secret,
            algorithms,
            keys,
            from_ms: now_ms,
            until_ms: now_ms.saturating_add(held_ms.min(keys_held_ms)),
        })
    }

    fn keys(&self, at: &str) -> Result<(Vec<Key>, u64), Fault> {
        let (set, held_ms) = self.get(at)?;
        let keys = keys::published(&set).ok_or(Lacking::Document)?;
        Ok((keys, held_ms))
    }

    /// The JSON published at `url`, and how long it is held.
    fn get(&self, url: &str) -> Result<(Value, u64), Fault> {
        let answer = self.exchange(&HttpRequest {
            method: "GET".to_string(),
            url: url.to_string(),
            headers: vec![accepting_json()],
            body: String::new(),
        })?;
        if answer.status != 200 {
            return Err(Lacking::Document.into());
        }
        let value = read_json(&answer.body).ok_or(Lacking::Document)?;
        Ok((value, held_ms(&answer.headers)))
    }

    /// An answer of the provider that is one: what a server says that cannot take a request now is
    /// none.
    fn exchange(&self, request: &HttpRequest) -> Result<HttpResponse, Fault> {
        match self.reach.exchange(request) {
            Ok(answer) if answer.status == 429 || answer.status >= 500 => {
                Err(Unjudged::Unreachable.into())
            }
            Ok(answer) => Ok(answer),
            Err(TransportFailure::Network) => Err(Unjudged::Unreachable.into()),
            Err(TransportFailure::DestinationRefused) => Err(Lacking::Reachable.into()),
            Err(TransportFailure::ResponseTooLarge) => Err(Lacking::Document.into()),
        }
    }

    /// The ID token the provider answers for the code `carried` carries, redeemed as the client
    /// `settings` names.
    pub(super) fn redeem(
        &self,
        published: &Published,
        settings: &Settings,
        carried: &Carried,
    ) -> Result<String, Fault> {
        let mut form = vec![
            ("grant_type", "authorization_code"),
            ("code", carried.code.as_str()),
            ("redirect_uri", settings.redirect.as_str()),
            ("code_verifier", carried.verifier.as_str()),
        ];
        let mut headers = vec![
            accepting_json(),
            (
                "content-type".to_string(),
                "application/x-www-form-urlencoded".to_string(),
            ),
        ];
        if published.posts_secret {
            form.push(("client_id", settings.client_id.as_str()));
            form.push(("client_secret", settings.client_secret.as_str()));
        } else {
            // RFC 6749, section 2.3.1: each is encoded as in a form before the two are joined.
            let credentials = format!(
                "{}:{}",
                form_encoded(&settings.client_id),
                form_encoded(&settings.client_secret)
            );
            headers.push((
                "authorization".to_string(),
                format!("Basic {}", Base64::encode_string(credentials.as_bytes())),
            ));
        }
        let body = form
            .into_iter()
            .map(|(name, value)| format!("{name}={}", form_encoded(value)))
            .collect::<Vec<_>>()
            .join("&");
        let answer = self.exchange(&HttpRequest {
            method: "POST".to_string(),
            url: published.token_endpoint.clone(),
            headers,
            body,
        })?;
        let said = read_json(&answer.body);
        let text = |name: &str| match said.as_ref().and_then(|said| said.member(name)) {
            Some(Value::Text(text)) => Some(text.as_str()),
            _ => None,
        };
        if answer.status == 200 {
            return text("id_token")
                .map(str::to_string)
                .ok_or_else(|| Lacking::Token.into());
        }
        // RFC 6749, section 5.2. The code and its verifier are all a client chose of the request,
        // so a request the provider finds wrong is a proof it finds wrong.
        Err(match (text("error"), answer.status) {
            (Some("invalid_grant" | "invalid_request"), _) => ProofRefused::Code.into(),
            (Some("invalid_client" | "unauthorized_client"), _) | (_, 401) => {
                Unjudged::ClientRefused.into()
            }
            _ => Lacking::Answer.into(),
        })
    }
}

impl Published {
    /// The address that signs a person out at the provider, for the client `settings` names, back
    /// to the address it names if it names one (OpenID Connect RP-Initiated Logout 1.0, section 2).
    /// It carries no `id_token_hint`, which no browser holds, so the provider may ask the person.
    pub(super) fn logout(&self, settings: &Settings) -> Option<String> {
        let endpoint = self.end_session_endpoint.as_deref()?;
        // Section 2.1: the address may have a query of its own, which is kept.
        let joined = if endpoint.contains('?') { '&' } else { '?' };
        let mut address = format!(
            "{endpoint}{joined}client_id={}",
            form_encoded(&settings.client_id)
        );
        if let Some(back) = &settings.signed_out {
            address.push_str("&post_logout_redirect_uri=");
            address.push_str(&form_encoded(back));
        }
        Some(address)
    }
}

fn accepting_json() -> (String, String) {
    ("accept".to_string(), "application/json".to_string())
}

fn read_json(body: &[u8]) -> Option<Value> {
    json::parse_within(std::str::from_utf8(body).ok()?, DEPTH_MOST, VALUES_MOST).ok()
}

/// How long an answer with `headers` is held (RFC 9111, section 5.2.2).
fn held_ms(headers: &[(String, String)]) -> u64 {
    let mut stated = None;
    for directive in headers
        .iter()
        .filter(|(name, _)| name.eq_ignore_ascii_case("cache-control"))
        .flat_map(|(_, value)| value.split(','))
    {
        let (name, value) = match directive.split_once('=') {
            Some((name, value)) => (name.trim(), value.trim().trim_matches('"')),
            None => (directive.trim(), ""),
        };
        let ms = if name.eq_ignore_ascii_case("max-age") {
            // One that is no number is stale (RFC 9111, section 4.2.1).
            value.parse::<u64>().unwrap_or(0).saturating_mul(1000)
        } else if ["no-store", "no-cache"]
            .iter()
            .any(|unheld| name.eq_ignore_ascii_case(unheld))
        {
            0
        } else {
            continue;
        };
        stated = Some(stated.map_or(ms, |least: u64| least.min(ms)));
    }
    stated.map_or(HELD_UNSAID_MS, |ms| ms.clamp(HELD_LEAST_MS, HELD_MOST_MS))
}

/// `text` as a value of `application/x-www-form-urlencoded`.
fn form_encoded(text: &str) -> String {
    const DIGITS: &[u8; 16] = b"0123456789ABCDEF";
    let mut encoded = String::with_capacity(text.len());
    for byte in text.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'*' | b'-' | b'.' | b'_' => {
                encoded.push(char::from(byte));
            }
            b' ' => encoded.push('+'),
            _ => {
                encoded.push('%');
                encoded.push(char::from(DIGITS[usize::from(byte >> 4)]));
                encoded.push(char::from(DIGITS[usize::from(byte & 15)]));
            }
        }
    }
    encoded
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Red if a key is held past the day, or less than the minute that bounds how often the
    /// provider is asked, or if `max-age` is read as milliseconds.
    #[test]
    fn an_answer_is_held_as_long_as_it_says_within_a_minute_and_a_day() {
        let held = |value: &str| held_ms(&[("Cache-Control".to_string(), value.to_string())]);
        assert_eq!(held("public, max-age=7200, must-revalidate"), 7_200_000);
        assert_eq!(held("max-age=5"), HELD_LEAST_MS);
        assert_eq!(held("max-age=604800"), HELD_MOST_MS);
        assert_eq!(held("max-age=soon"), HELD_LEAST_MS);
        assert_eq!(held("no-store, max-age=7200"), HELD_LEAST_MS);
        assert_eq!(held("private"), HELD_UNSAID_MS);
        assert_eq!(held_ms(&[]), HELD_UNSAID_MS);
    }

    /// Red if a secret with a colon, a plus or a letter outside ASCII is sent as it is written: the
    /// provider then reads another one.
    #[test]
    fn a_form_value_is_encoded_byte_by_byte() {
        assert_eq!(form_encoded("aZ9*-._"), "aZ9*-._");
        assert_eq!(form_encoded("a b+c:d~&=%"), "a+b%2Bc%3Ad%7E%26%3D%25");
        assert_eq!(form_encoded("\u{e9}"), "%C3%A9");
    }
}
