// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The proof of a person, judged by OpenID Connect (docs/adr/0116, the amendment of 2026-12-27).
//!
//! [`OpenIdConnect`] is an adapter of the port `IdentityProof`. The page of an application sends a
//! person to its identity provider with the challenge of the offer it was given as the `nonce`, and
//! what comes back, an authorization code, is the proof the exchange carries with its PKCE verifier:
//! a JSON object of `code` and `code_verifier`, and `iss` where the provider answered it. The server
//! redeems the code as the confidential client, judges the ID token (OpenID Connect Core 1.0,
//! section 3.1.3.7), and keeps none of the provider's tokens.
//!
//! The keys are the ones the provider publishes. Only the issuer's address and those its own
//! document names are reached, over TLS, and no redirect is followed.

mod keys;
mod network;
mod provider;
#[cfg(test)]
mod tests;
mod token;

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::sync::{Arc, Mutex, PoisonError};

use sce_rust_crypto::Zeroizing;
use sce_rust_host_features::destination::IpNetwork;
use sce_rust_mesh::https::principal::{
    Awaited, IdentityProof, ProofError, ProofRefused, SignIn, Unjudged,
};
use sce_rust_runtime::json::{self, Value};
use sce_rust_session_store::Person;
use sce_rust_tls::CryptoProvider;
use sha2::{Digest, Sha256};

use keys::Key;
use network::{origin, Network, Reach};
use provider::{Provider, Published};
use token::{Expected, Token};

/// The most calls to the provider under way at once in one server.
const UNDER_WAY_MOST: usize = 16;

/// The most bytes of a code, and of the proof that carries one.
const CODE_MOST: usize = 4096;
const PROOF_MOST: usize = 8192;

/// How often one fault of the provider is said.
const SAID_EVERY_MS: u64 = 60_000;

/// The application as its identity provider knows it, and what the server asks of a login.
pub struct Settings {
    /// The provider's issuer, as it spells it: what every token must name.
    pub issuer: String,
    pub client_id: String,
    pub client_secret: Zeroizing<String>,
    /// The address the provider sends the person back to, as the page gave it.
    pub redirect: String,
    /// The address the provider sends a person to who signed out there, as it is registered;
    /// `None` leaves them where the provider does.
    pub signed_out: Option<String>,
    /// The oldest authentication taken, in seconds, of one from before the offer it is brought for:
    /// one made since is taken however long the person took. With 0 everyone authenticates anew.
    pub max_age_s: u64,
    /// The claim that is the person's subject: `sub`, or another the provider never gives to a
    /// second person.
    pub subject: String,
    /// Authorities, each a DER certificate, believed beside the operating system's.
    pub authorities: Vec<Vec<u8>>,
    /// The networks beside the public internet the provider may stand in.
    pub reaching: Vec<IpNetwork>,
}

/// Why no verifier is made of a [`Settings`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SettingsError {
    /// The issuer is no `https` address without a query and a fragment.
    Issuer,
    /// The setting of this name is empty.
    Empty(&'static str),
    /// The redirect address is no absolute one without a fragment.
    Redirect,
    /// The address a person is sent to who signed out is none.
    SignedOut,
    /// The TLS towards the provider cannot be set up, as with an authority that is no certificate.
    Transport(String),
}

impl fmt::Display for SettingsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Issuer => {
                f.write_str("the issuer is no https address without a query and a fragment")
            }
            Self::Empty(name) => write!(f, "{name} is empty"),
            Self::Redirect => f.write_str("the redirect is no absolute address without a fragment"),
            Self::SignedOut => f.write_str("signed_out is no absolute address without a fragment"),
            Self::Transport(why) => write!(f, "the provider cannot be reached over TLS: {why}"),
        }
    }
}

impl std::error::Error for SettingsError {}

impl Settings {
    /// The host and the port of the issuer, when every setting can be one.
    fn judged(&self) -> Result<(String, u16), SettingsError> {
        for (name, value) in [
            ("client_id", self.client_id.as_str()),
            ("client_secret", self.client_secret.as_str()),
            ("subject", self.subject.as_str()),
        ] {
            if value.is_empty() {
                return Err(SettingsError::Empty(name));
            }
        }
        let absolute = |address: &str| {
            !address.contains('#')
                && address.split_once(':').is_some_and(|(scheme, rest)| {
                    scheme.starts_with(|first: char| first.is_ascii_alphabetic())
                        && !rest.is_empty()
                })
        };
        if !absolute(&self.redirect) {
            return Err(SettingsError::Redirect);
        }
        if !self.signed_out.as_deref().is_none_or(absolute) {
            return Err(SettingsError::SignedOut);
        }
        origin(&self.issuer)
            .filter(|_| !self.issuer.contains('?'))
            .ok_or(SettingsError::Issuer)
    }
}

/// What a provider lacks that the verifier asks of it, or what of its answers is not the
/// protocol's: each a fault its operator mends, said in the server's log and never to a client.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Lacking {
    Document,
    Issuer,
    Address,
    Reachable,
    Challenge,
    Algorithm,
    Authentication,
    Answer,
    Token,
    AuthTime,
    Subject,
}

impl Lacking {
    fn says(self) -> &'static str {
        match self {
            Self::Document => "its document or its keys are not what a provider publishes",
            Self::Issuer => "its document names another issuer than the configuration",
            Self::Address => "its document names an address that is not https, or lacks one",
            Self::Reachable => {
                "its address is in no network the configuration names, nor of the public internet"
            }
            Self::Challenge => "it takes no PKCE challenge of the method S256",
            Self::Algorithm => "it signs with none of RS256, PS256, ES256 and EdDSA",
            Self::Authentication => {
                "it takes the client by neither client_secret_basic nor client_secret_post"
            }
            Self::Answer => "its token endpoint refused the request for a reason of its own",
            Self::Token => "it answered no ID token that can be read",
            Self::AuthTime => {
                "its ID token states no auth_time, though max_age was asked for: the provider must \
                 be set up to state it for this client"
            }
            Self::Subject => {
                "its ID token lacks the claim the configuration takes the subject from"
            }
        }
    }
}

/// Why no person is answered for a proof.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Fault {
    Refused(ProofRefused),
    Unjudged(Unjudged),
    Lacking(Lacking),
}

impl From<ProofRefused> for Fault {
    fn from(refused: ProofRefused) -> Self {
        Self::Refused(refused)
    }
}

impl From<Unjudged> for Fault {
    fn from(why: Unjudged) -> Self {
        Self::Unjudged(why)
    }
}

impl From<Lacking> for Fault {
    fn from(lacking: Lacking) -> Self {
        Self::Lacking(lacking)
    }
}

/// What a proof carries.
struct Carried {
    code: String,
    verifier: String,
    issuer: Option<String>,
}

impl Carried {
    /// `None` for anything but an object of the members a proof has, each of its form: judged with
    /// no call to the provider.
    fn read(proof: &[u8]) -> Option<Self> {
        if proof.len() > PROOF_MOST {
            return None;
        }
        let object = json::parse_within(std::str::from_utf8(proof).ok()?, 1, 4).ok()?;
        let Value::Object(members) = object else {
            return None;
        };
        let (mut code, mut verifier, mut issuer) = (None, None, None);
        for (name, value) in members {
            let Value::Text(text) = value else {
                return None;
            };
            match name.as_str() {
                "code" => code = Some(text),
                "code_verifier" => verifier = Some(text),
                "iss" => issuer = Some(text),
                _ => return None,
            }
        }
        // RFC 7636, section 4.1.
        let unreserved = |byte: u8| byte.is_ascii_alphanumeric() || b"-._~".contains(&byte);
        Some(Self {
            code: code.filter(|code| (1..=CODE_MOST).contains(&code.len()))?,
            verifier: verifier.filter(|verifier| {
                (43..=128).contains(&verifier.len()) && verifier.bytes().all(unreserved)
            })?,
            issuer,
        })
    }
}

/// What is asked of the provider at this moment: each code by its digest.
#[derive(Default)]
struct UnderWay(Mutex<BTreeSet<[u8; 32]>>);

/// One of [`UnderWay`], until it is dropped.
struct Turn<'a> {
    of: &'a UnderWay,
    asked: [u8; 32],
}

impl UnderWay {
    /// `None` when as many are under way as may be, or this one is.
    fn take(&self, asked: [u8; 32]) -> Option<Turn<'_>> {
        let mut under_way = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        (under_way.len() < UNDER_WAY_MOST && under_way.insert(asked))
            .then(|| Turn { of: self, asked })
    }
}

impl Drop for Turn<'_> {
    fn drop(&mut self) {
        self.of
            .0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .remove(&self.asked);
    }
}

/// Where a fault of the provider is said.
type Say = Box<dyn Fn(&str) + Send + Sync>;

/// The verifier of proofs by OpenID Connect.
pub struct OpenIdConnect {
    settings: Settings,
    provider: Provider,
    under_way: UnderWay,
    say: Say,
    /// When each fault was last said.
    said_ms: Mutex<BTreeMap<&'static str, u64>>,
}

impl OpenIdConnect {
    /// The verifier of `settings`, whose TLS and whose signatures run on `crypto`. Nothing is asked
    /// of the provider yet: one that is away stops no server. `say` is told each fault an operator
    /// is to mend, one of a kind at most once a minute, with no secret, code or token in it.
    pub fn new(
        settings: Settings,
        crypto: Arc<CryptoProvider>,
        say: impl Fn(&str) + Send + Sync + 'static,
    ) -> Result<Self, SettingsError> {
        let network = Network::new(
            settings.judged()?,
            settings.authorities.clone(),
            settings.reaching.clone(),
            Arc::clone(&crypto),
        )
        .map_err(|error| SettingsError::Transport(format!("{error:?}")))?;
        Ok(Self::over(
            settings,
            Box::new(network),
            crypto,
            Box::new(say),
        ))
    }

    fn over(
        settings: Settings,
        reach: Box<dyn Reach>,
        crypto: Arc<CryptoProvider>,
        say: Say,
    ) -> Self {
        Self {
            provider: Provider::new(&settings.issuer, reach, crypto),
            settings,
            under_way: UnderWay::default(),
            say,
            said_ms: Mutex::new(BTreeMap::new()),
        }
    }

    /// What a page is given to send a person to the provider with: the parameters the token is judged
    /// by, to which it adds its `nonce`, `state` and `code_challenge`.
    fn page(&self, now_ms: u64) -> Result<SignIn, Unjudged> {
        let published = match self.provider.held(now_ms) {
            Some(held) => held,
            None => {
                // Whoever asks may do so without a credential, so one of them asks the provider.
                let _turn = self.under_way.take([0; 32]).ok_or(Unjudged::Busy)?;
                self.provider
                    .published(now_ms)
                    .map_err(|fault| match self.told(fault, now_ms) {
                        ProofError::Unavailable(why) => why,
                        ProofError::Refused(_) => Unjudged::ProviderInvalid,
                    })?
            }
        };
        Ok(SignIn {
            authorization_endpoint: published.authorization_endpoint.clone(),
            logout: published.logout(&self.settings),
            parameters: vec![
                ("response_type", "code".to_string()),
                ("client_id", self.settings.client_id.clone()),
                ("redirect_uri", self.settings.redirect.clone()),
                ("scope", "openid".to_string()),
                ("max_age", self.settings.max_age_s.to_string()),
                ("code_challenge_method", "S256".to_string()),
            ],
        })
    }

    fn judge(&self, proof: &[u8], awaited: &Awaited<'_>, now_ms: u64) -> Result<Person, Fault> {
        let carried = Carried::read(proof).ok_or(ProofRefused::Malformed)?;
        let issuer = self.settings.issuer.as_str();
        if carried.issuer.as_deref().is_some_and(|said| said != issuer) {
            return Err(ProofRefused::Issuer.into());
        }
        let _turn = self
            .under_way
            .take(Sha256::digest(carried.code.as_bytes()).into())
            .ok_or(Unjudged::Busy)?;
        let published = self.provider.published(now_ms)?;
        // RFC 9207, section 2.4: a provider that says it states its issuer always does.
        if published.states_issuer && carried.issuer.is_none() {
            return Err(ProofRefused::Issuer.into());
        }
        let text = self.provider.redeem(&published, &self.settings, &carried)?;
        let token = Token::read(&text)?;
        self.signed(&published, &token, now_ms)?;
        token.person(
            &Expected {
                issuer,
                client_id: &self.settings.client_id,
                nonce: &awaited.challenge.text(),
                awaited,
                max_age_ms: self.settings.max_age_s.saturating_mul(1000),
                subject: &self.settings.subject,
            },
            now_ms,
        )
    }

    /// Judge the signature of `token` by the keys of `published`, read again for one it lacks.
    fn signed(
        &self,
        published: &Arc<Published>,
        token: &Token<'_>,
        now_ms: u64,
    ) -> Result<(), Fault> {
        if !published.algorithms.contains(&token.algorithm) {
            return Err(Lacking::Algorithm.into());
        }
        let good = |key: &Key| {
            token.algorithm.verifies(
                self.provider.crypto(),
                key,
                token.signed.as_bytes(),
                &token.signature,
            )
        };
        let verified = match key_of(&published.keys, token) {
            Some(key) => good(key),
            None => self
                .provider
                .published_since(published, now_ms)?
                .is_some_and(|again| key_of(&again.keys, token).is_some_and(good)),
        };
        if verified {
            Ok(())
        } else {
            Err(ProofRefused::Signature.into())
        }
    }

    /// `fault` as the port answers it, said where an operator reads it when it is theirs.
    fn told(&self, fault: Fault, now_ms: u64) -> ProofError {
        let (answer, says) = match fault {
            Fault::Refused(refused) => {
                // The person is refused, and only an operator can have the provider ask again.
                if refused == ProofRefused::NotFresh {
                    self.say_once_a_minute(
                        "it answered for an authentication older than it was asked for, and asked \
                         the person nothing",
                        now_ms,
                    );
                }
                return ProofError::Refused(refused);
            }
            Fault::Unjudged(Unjudged::Busy) => return ProofError::Unavailable(Unjudged::Busy),
            Fault::Unjudged(Unjudged::Unreachable) => (Unjudged::Unreachable, "it did not answer"),
            Fault::Unjudged(Unjudged::ClientRefused) => (
                Unjudged::ClientRefused,
                "it refused the client's id or secret",
            ),
            Fault::Unjudged(Unjudged::ProviderInvalid) => (
                Unjudged::ProviderInvalid,
                "it does not do what is asked of it",
            ),
            Fault::Lacking(lacking) => (Unjudged::ProviderInvalid, lacking.says()),
        };
        self.say_once_a_minute(says, now_ms);
        ProofError::Unavailable(answer)
    }

    /// Say why the provider had no proof bind a person, `says` at most once a minute.
    fn say_once_a_minute(&self, says: &'static str, now_ms: u64) {
        let due = {
            let mut said_ms = self.said_ms.lock().unwrap_or_else(PoisonError::into_inner);
            let due = said_ms.get(says).is_none_or(|last_ms| {
                !(*last_ms..last_ms.saturating_add(SAID_EVERY_MS)).contains(&now_ms)
            });
            if due {
                said_ms.insert(says, now_ms);
            }
            due
        };
        if due {
            (self.say)(&format!(
                "no person signs in by the identity provider {}: {says}",
                self.settings.issuer
            ));
        }
    }
}

/// The key `token` is judged by: the one of the identifier it names and of its algorithm's kind,
/// or, where it names none, the only one of that kind (OpenID Connect Core 1.0, section 10.1).
fn key_of<'k>(keys: &'k [Key], token: &Token<'_>) -> Option<&'k Key> {
    let mut suited = keys.iter().filter(|key| token.algorithm.suits(key));
    match &token.key {
        Some(named) => suited.find(|key| key.id.as_ref() == Some(named)),
        None => suited.next().filter(|_| suited.next().is_none()),
    }
}

impl IdentityProof for OpenIdConnect {
    fn verify(
        &self,
        proof: &[u8],
        awaited: &Awaited<'_>,
        now_ms: u64,
    ) -> Result<Person, ProofError> {
        self.judge(proof, awaited, now_ms)
            .map_err(|fault| self.told(fault, now_ms))
    }

    fn sign_in(&self, now_ms: u64) -> Result<Option<SignIn>, Unjudged> {
        self.page(now_ms).map(Some)
    }
}
