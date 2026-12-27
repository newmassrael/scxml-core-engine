// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The person behind an instance (docs/adr/0116, D2; docs/formal/Principals.tla): the challenge a
//! proof of a person is made for, the port that judges a proof, and the edge's judgement of a join
//! that says a proof follows and of the exchange that confirms it with one.
//!
//! * **A join says that a proof will follow** ([`Edge::join`]). The server offers an incarnation
//!   as for any join (docs/adr/0113, D4), and the offer waits `login_ms` for its proof, no
//!   default; only an exchange that carries a person confirms it. The incarnation the instance
//!   has meanwhile goes on.
//! * **The challenge is not drawn; it is computed** ([`Challenge::of`]): a hash, under a name of
//!   its own, of the server machine, the instance, the thumbprint of the key its exchanges are
//!   signed by and the offered incarnation. The server keeps nothing for it, and what a challenge
//!   must be (chosen by the server, for one instance and one key, of use once) is what an offered
//!   incarnation already is: an offer is confirmed once. OpenID Connect Core 1.0, section
//!   15.5.2, names the form, a `nonce` that is a hash of a value of the session.
//! * **The host's port judges the proof** ([`IdentityProof`]) against the challenge of the offer the
//!   exchange names, made with the key that signed the exchange, and the edge binds the person it
//!   answers to that incarnation in the one write of the confirmation, until `person_ttl_ms` from
//!   that moment ([`Edge::confirm`]). So a proof stolen without the key, replayed, or made for
//!   another instance or another incarnation is refused, and the offer stands until `login_ms` for
//!   a good one. No later exchange carries a proof or a token: the key's signature is enough.
//! * **A refusal is a judgement of the proof; a provider that did not answer is none**
//!   (docs/adr/0116, D8, amended 2026-11-28). A port that could not judge a proof, since the
//!   identity provider it asks did not answer, says so ([`ProofError::Unavailable`]), and the
//!   server answers the exchange as load it cannot take now. Nothing is written either way, and the
//!   offer stands until `login_ms`.
//!
//! The proof travels in the body of the exchange that confirms the offer, which the instance's key
//! signs with `if-match` (SCE_MESH.md section 22.9); the dialing side computes the same challenge
//! from the offer it was given ([`Challenge::of`]) and gives it to its identity provider.

use alloc::string::String;
use alloc::vec::Vec;
use core::fmt;

use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine as _;
use sha2::{Digest, Sha256};

use sce_rust_crypto::mac::hmac_sha256;
use sce_rust_crypto::random::RandomSource;
use sce_rust_crypto::Zeroizing;
#[cfg(feature = "https")]
use sce_rust_runtime::json;
use sce_rust_session_store::{
    Admission, Delegation, Exchange, Failure, Join, Joined, Joining, Judging, MembershipStore,
    Person, PersonTag, RevokedMember, Terms,
};

use crate::peers::instance_peer;
/// deploy.yaml's word for whether an instance may act for nobody, which the peer table of its
/// machine carries too.
pub use crate::peers::PersonProof;

/// The name the challenge is a hash under, so that no hash of the same values made for another
/// purpose is one.
pub const CHALLENGE_NAME: &str = "sce-mesh-principal-challenge-1";

/// The bytes of a challenge: SHA-256's.
pub const CHALLENGE_BYTES: usize = 32;

/// The offer a proof of a person is made for: the server machine it was offered by, the instance
/// it was offered to, the key that instance's exchanges are signed by, and the incarnation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Offering<'a> {
    /// The server machine the instance joins.
    pub server: &'a str,
    /// The open machine the instance is an instance of.
    pub machine: &'a str,
    /// The instance id (docs/adr/0113, D1).
    pub instance: &'a str,
    /// The thumbprint of the key the instance's exchanges are signed by: the `keyid` of its
    /// request signatures (SCE_MESH.md section 22.9; RFC 9679).
    pub key: &'a str,
    /// The incarnation it was offered.
    pub incarnation: u64,
}

/// What a proof of a person carries for one offer ([`Challenge::of`]): an OpenID Connect ID Token
/// as its `nonce`, a WebAuthn assertion as its `challenge`.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Challenge([u8; CHALLENGE_BYTES]);

impl Challenge {
    /// The challenge of `offering`: the SHA-256 of [`CHALLENGE_NAME`], the server machine, the
    /// machine, the instance and the key's thumbprint, each after its length in eight bytes, most
    /// significant first, and the incarnation in eight bytes, most significant first. A change of
    /// any part is another challenge.
    pub fn of(offering: &Offering<'_>) -> Self {
        let mut hash = Sha256::new();
        for part in [
            CHALLENGE_NAME,
            offering.server,
            offering.machine,
            offering.instance,
            offering.key,
        ] {
            hash.update((part.len() as u64).to_be_bytes());
            hash.update(part.as_bytes());
        }
        hash.update(offering.incarnation.to_be_bytes());
        Self(hash.finalize().into())
    }

    /// Its bytes.
    pub fn bytes(&self) -> &[u8; CHALLENGE_BYTES] {
        &self.0
    }

    /// Its text, as a proof carries it: base64url without padding.
    pub fn text(&self) -> String {
        URL_SAFE_NO_PAD.encode(self.0)
    }
}

/// What an offer that waits for a proof of a person takes: what a port judges the proof for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Awaited<'a> {
    /// The challenge the proof was made for.
    pub challenge: &'a Challenge,
    /// When the offer was made, by the server's clock.
    pub offered_ms: u64,
    /// Whether the join announced a new authentication (`fresh-proof`, docs/adr/0117, point 9 of
    /// the amendment of 2026-12-27).
    pub fresh: bool,
}

impl Awaited<'_> {
    /// Whether an authentication made at `proved_ms` is new enough at `now_ms` for a port that
    /// takes one of `max_age_ms` at most, its issuer's clock and the server's at most `skew_ms`
    /// apart. One that is not from before the offer always is, however long the person took over
    /// it; one from before it is where the age allows it and no new one was announced.
    pub fn takes(&self, proved_ms: u64, max_age_ms: u64, skew_ms: u64, now_ms: u64) -> bool {
        let since_the_offer = proved_ms.saturating_add(skew_ms) >= self.offered_ms;
        let oldest_ms = max_age_ms.saturating_add(skew_ms);
        since_the_offer || (!self.fresh && now_ms < proved_ms.saturating_add(oldest_ms))
    }
}

impl fmt::Debug for Challenge {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Challenge({})", self.text())
    }
}

/// Why a port refused a proof. Nothing was written: the offer stands, until it runs out, for a
/// good one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProofRefused {
    /// The bytes are no proof the port reads.
    Malformed,
    /// It was made for another challenge: another offer, server, instance, key or incarnation.
    Challenge,
    /// It is not signed by a key the port trusts for its issuer.
    Signature,
    /// It was made for another audience than this server.
    Audience,
    /// Its issuer is not one the port trusts.
    Issuer,
    /// It is not good at the moment it was judged: made later, or no longer good.
    Time,
    /// It is good, and of an authentication from before the one that was asked for
    /// ([`Awaited::takes`]). The one reason whoever sent the proof is told, as `not_fresh`: it is
    /// said only of a proof that is good for the offer they hold.
    NotFresh,
    /// The identity provider did not redeem the code it carries: spent, run out, or never given.
    Code,
}

impl fmt::Display for ProofRefused {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Malformed => "the bytes are no proof of a person",
            Self::Challenge => "the proof was made for another challenge",
            Self::Signature => "the proof is not signed by a key trusted for its issuer",
            Self::Audience => "the proof was made for another audience",
            Self::Issuer => "the proof's issuer is not trusted",
            Self::Time => "the proof is not good at this moment",
            Self::NotFresh => "the proof is of an older authentication than was asked for",
            Self::Code => "the identity provider did not redeem the proof's code",
        })
    }
}

impl std::error::Error for ProofRefused {}

/// Why a port judged no proof (docs/adr/0116, the amendment of 2026-12-27). None says anything of
/// the proof, and all but [`Self::Busy`] are for the operator to mend.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unjudged {
    /// The port judges as many proofs as it may at once, or this very one.
    Busy,
    /// The identity provider did not answer.
    Unreachable,
    /// The identity provider refused the server's own credentials.
    ClientRefused,
    /// The identity provider cannot do what the port asks of it, or its answer is not the
    /// protocol's.
    ProviderInvalid,
}

impl fmt::Display for Unjudged {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Busy => "it judges as many proofs as it may at once",
            Self::Unreachable => "its identity provider did not answer",
            Self::ClientRefused => "its identity provider refused the server's credentials",
            Self::ProviderInvalid => "its identity provider does not do what is asked of it",
        })
    }
}

/// Why a port answered no person for a proof (docs/adr/0116, D8): it judged the proof and refused
/// it, or it could not judge it. Nothing is written either way: the offer stands, until it runs
/// out, for a proof judged good.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProofError {
    /// The port judged the proof and refused it.
    Refused(ProofRefused),
    /// The port could not judge the proof, and why. This is no judgement of the proof, and the
    /// exchange is answered as load the server cannot take now.
    Unavailable(Unjudged),
}

impl From<ProofRefused> for ProofError {
    fn from(refused: ProofRefused) -> Self {
        Self::Refused(refused)
    }
}

impl fmt::Display for ProofError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Refused(_) => f.write_str("the port refused the proof"),
            Self::Unavailable(why) => write!(f, "the port could not judge the proof: {why}"),
        }
    }
}

impl std::error::Error for ProofError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Refused(refused) => Some(refused),
            Self::Unavailable(_) => None,
        }
    }
}

/// What a page sends a person to their identity provider with (docs/adr/0116, the amendment of
/// 2026-12-27), beside what is its own: the `nonce`, which is the text of the offer's
/// [`Challenge`], and with OpenID Connect the `state` and the `code_challenge`. None of it is a
/// secret, and whoever asks is given it. The server adds how long an offer waits for its proof and
/// how long a person then stands ([`Login`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SignIn {
    /// Where the person is sent.
    pub authorization_endpoint: String,
    /// The parameters of the request, each what the port judges the proof by.
    pub parameters: Vec<(&'static str, String)>,
    /// The address that signs the person out at the identity provider, with every application of
    /// their browser, whole as a page goes there (docs/adr/0117, point 9 of the amendment of
    /// 2026-12-27); `None` where the provider publishes none.
    pub logout: Option<String>,
}

impl SignIn {
    /// Its JSON text, as the server answers it for a machine held to `login`:
    /// `authorization_endpoint`, `parameters`, an object of a text for each, `logout`, an address or
    /// null, and in milliseconds `offer_ms` and `person_ms`.
    #[cfg(feature = "https")]
    pub(crate) fn to_json(&self, login: &Login) -> String {
        let parameters: Vec<String> = self
            .parameters
            .iter()
            .map(|(name, value)| alloc::format!("{}:{}", json::quote(name), json::quote(value)))
            .collect();
        alloc::format!(
            "{{\"authorization_endpoint\":{},\"parameters\":{{{}}},\"logout\":{},\"offer_ms\":{},\"person_ms\":{}}}",
            json::quote(&self.authorization_endpoint),
            parameters.join(","),
            self.logout
                .as_deref()
                .map_or_else(|| String::from("null"), json::quote),
            login.login_ms,
            login.person_ttl_ms,
        )
    }
}

/// The host's port of proofs of a person (docs/adr/0116, D2 and D8): the identity providers and
/// their adapters are the application's, and each adapter is held to the kit of module
/// `principal_conformance`. With OpenID Connect the server's program is the confidential client
/// and exchanges the code, so a browser holds no token of the identity provider.
pub trait IdentityProof: Send + Sync {
    /// The person `proof` proves, when it is a proof the port trusts, made for the challenge of
    /// `awaited` and for this server's audience, good at `now_ms`, and of an authentication as new
    /// as `awaited` asks ([`Awaited::takes`]): their issuer and subject, when and how they proved
    /// it. Otherwise why it answers none: [`ProofError::Refused`] when it judged the proof and
    /// refused it, and [`ProofError::Unavailable`] only when it could not judge it, as when the
    /// identity provider it exchanges a code with does not answer.
    fn verify(
        &self,
        proof: &[u8],
        awaited: &Awaited<'_>,
        now_ms: u64,
    ) -> Result<Person, ProofError>;

    /// What a page signs a person in with, as this port knows it at `now_ms`; `None` for a port
    /// that leaves that to the application, whose server then answers nothing there. `Err` when it
    /// could not learn it, as when the identity provider did not answer.
    fn sign_in(&self, _now_ms: u64) -> Result<Option<SignIn>, Unjudged> {
        Ok(None)
    }
}

/// What a deployment holds the people behind its instances to (docs/adr/0116, D2 and D6). Neither
/// number has a default.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Login {
    /// `login_ms`: how long an offer waits for its proof.
    pub login_ms: u64,
    /// `person_ttl_ms`: how long an incarnation acts for its person after the proof, or after the
    /// last renewal (`MembershipStore::renew_delegation`).
    pub person_ttl_ms: u64,
    /// Whether every instance acts for a person.
    pub proof: PersonProof,
}

/// The exchange that confirms an offer with a proof of a person: who sent it, the key that signed
/// it, the incarnation it names in `if-match`, its low-water mark, and the proof its body carries.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Confirming<'a> {
    pub machine: &'a str,
    pub instance: &'a str,
    /// The thumbprint of the key whose signature over the exchange the server verified.
    pub key: &'a str,
    pub incarnation: u64,
    pub mark: u64,
    /// What the membership holds the instance's name by, as its join brought it
    /// ([`Join::credential`]).
    pub credential: Option<&'a str>,
    pub proof: &'a [u8],
}

/// How the edge judged an exchange that confirms an offer with a proof ([`Edge::confirm`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Proved {
    /// The port judged the proof good for the offer the exchange names, and the store judged the
    /// exchange: [`Admission::Confirmed`] when it bound the person to the incarnation.
    Judged(Admission),
    /// The port refused the proof: nothing was written, and the offer stands, until it runs out,
    /// for a good one.
    Refused(ProofRefused),
    /// The port could not judge the proof (docs/adr/0116, D8), and why. Nothing was written, and
    /// the offer stands, until it runs out, for a proof judged good.
    Unavailable(Unjudged),
}

/// How many proofs are judged for one offer (docs/adr/0116, the amendment of 2026-12-27). Each has
/// the port ask its identity provider with the server's own credentials, so whoever holds an offer
/// could have it ask on and on; the next one ends the offer.
pub const PROOFS_AN_OFFER: u32 = 5;

/// The name the tag of a person in an address is an HMAC under, so that no tag of the same values
/// made for another purpose is one.
pub const ADDRESS_NAME: &str = "sce-mesh-person-address-1";

/// The bytes of the secret the tags of addresses are made under.
pub const ADDRESS_SECRET_BYTES: usize = 32;

/// What the tag of a person in the address of an instance is made with (docs/adr/0116, the
/// amendment of 2026-12-28): the secret the server's store keeps. Without it no tag can be made,
/// and none tells whose it is by a guess.
#[derive(Clone)]
pub struct AddressKey(Zeroizing<[u8; ADDRESS_SECRET_BYTES]>);

impl fmt::Debug for AddressKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("AddressKey(..)")
    }
}

impl AddressKey {
    /// The key of the secret `store` keeps, of one `random` draws where it keeps none, and the
    /// members the first secret ended ([`MembershipStore::keep_address_secret`]): each instance
    /// joins again, and each person signs in again. A server asks it once, when nothing refuses its
    /// start any more and before it answers an exchange.
    pub fn keep<S: MembershipStore + ?Sized>(
        store: &S,
        random: &mut impl RandomSource,
    ) -> Result<(Self, Vec<RevokedMember>), Failure> {
        let mut drawn = Zeroizing::new([0u8; ADDRESS_SECRET_BYTES]);
        if !random.fill(&mut drawn[..]) {
            return Err(Failure::refused(
                "the random source drew no secret for the addresses of instances",
            ));
        }
        let kept = store.keep_address_secret(&drawn[..])?;
        let mut secret = Zeroizing::new([0u8; ADDRESS_SECRET_BYTES]);
        if kept.secret.len() != ADDRESS_SECRET_BYTES {
            return Err(Failure::refused(format!(
                "the store keeps {} bytes as the secret of the addresses of instances, which is \
                 {ADDRESS_SECRET_BYTES}",
                kept.secret.len()
            )));
        }
        secret.copy_from_slice(&kept.secret);
        Ok((Self(secret), kept.ended))
    }

    /// The tag of `person` at `instance` of `machine`: the first bytes of an HMAC-SHA-256 over the
    /// instance's name, the issuer and the subject, each after its length, and [`ADDRESS_NAME`]
    /// before them. One person has one tag at an instance, signed in again or not, and at two
    /// instances two that nobody without the secret can tell are of one.
    pub fn tag(&self, machine: &str, instance: &str, person: &Person) -> PersonTag {
        let named = instance_peer(machine, instance);
        let mut said = Vec::new();
        for part in [ADDRESS_NAME, &named, &person.issuer, &person.subject] {
            said.extend_from_slice(&(part.len() as u64).to_be_bytes());
            said.extend_from_slice(part.as_bytes());
        }
        let whole = hmac_sha256(&self.0[..], &said);
        let mut tag = [0u8; PersonTag::BYTES];
        tag.copy_from_slice(&whole[..PersonTag::BYTES]);
        PersonTag(tag)
    }
}

/// The edge of a server machine whose open machine's instances act for people: the store its
/// members are kept in, the port its proofs are judged by, and the terms of both.
pub struct Edge<'a, S: ?Sized, P: ?Sized> {
    pub store: &'a S,
    pub port: &'a P,
    /// The server machine the instances join: the first part of every challenge.
    pub server: &'a str,
    pub terms: Terms,
    pub login: Login,
    /// What the address of an instance says a person by.
    pub addresses: &'a AddressKey,
}

impl<S: MembershipStore + ?Sized, P: IdentityProof + ?Sized> Edge<'_, S, P> {
    /// Answer a join of `instance` of `machine` that carries `nonce`, says a proof follows, of a new
    /// authentication where `fresh`, and brings `credential` ([`Join::credential`]), at `now_ms`: an
    /// offer that waits `login_ms` for the exchange that carries one, offered again to a repeat of the join while it stands; or that
    /// another credential holds the instance's name ([`Joined::Held`]).
    pub fn join(
        &self,
        machine: &str,
        instance: &str,
        nonce: &str,
        fresh: bool,
        credential: Option<&str>,
        now_ms: u64,
    ) -> Result<Joined, Failure> {
        let join = Join {
            nonce,
            joining: if fresh {
                Joining::FreshProof
            } else {
                Joining::Proof
            },
            credential,
        };
        self.store.offer_as(
            &instance_peer(machine, instance),
            &join,
            self.login.login_ms,
            now_ms,
        )
    }

    /// How the store judges `exchange` at `now_ms`, binding `delegation` where it confirms an offer.
    fn admitted(
        &self,
        exchange: &Confirming<'_>,
        delegation: Option<&Delegation>,
        now_ms: u64,
    ) -> Result<Admission, Failure> {
        self.store.admit_as(
            &instance_peer(exchange.machine, exchange.instance),
            &Exchange {
                incarnation: exchange.incarnation,
                mark: exchange.mark,
                credential: exchange.credential,
                delegation,
            },
            self.terms,
            now_ms,
        )
    }

    /// Judge `exchange` at `now_ms`: the port judges its proof against the challenge of the offer it
    /// names, made with the key that signed it, and refuses it, answers that it could not judge it
    /// (D8), or answers the person; the store then judges the exchange, binding that person to the
    /// incarnation it confirms until `person_ttl_ms` from `now_ms` (docs/adr/0116, D2 and D6). An
    /// exchange that names the member's own incarnation, a confirmation repeated, is an exchange
    /// under it, which changes whom it acts for in nothing.
    ///
    /// The store is asked before the port, so an exchange repeated because its answer was lost
    /// judges nothing, and [`PROOFS_AN_OFFER`] proofs are judged for one offer, each counted in the
    /// store before it is: one past them ends the offer, and is answered as an exchange under an
    /// incarnation that does not stand.
    pub fn confirm(&self, exchange: &Confirming<'_>, now_ms: u64) -> Result<Proved, Failure> {
        if exchange.proof.is_empty() {
            return self.admitted(exchange, None, now_ms).map(Proved::Judged);
        }
        let (offered_ms, fresh) = match self.store.judge_offer(
            &instance_peer(exchange.machine, exchange.instance),
            exchange.incarnation,
            PROOFS_AN_OFFER,
            now_ms,
        )? {
            Judging::Counted {
                offered_ms, fresh, ..
            } => (offered_ms, fresh),
            Judging::Nothing => {
                return self.admitted(exchange, None, now_ms).map(Proved::Judged);
            }
        };
        let challenge = Challenge::of(&Offering {
            server: self.server,
            machine: exchange.machine,
            instance: exchange.instance,
            key: exchange.key,
            incarnation: exchange.incarnation,
        });
        let awaited = Awaited {
            challenge: &challenge,
            offered_ms,
            fresh,
        };
        let person = match self.port.verify(exchange.proof, &awaited, now_ms) {
            Ok(person) => person,
            // A code is redeemed once: another server of the store that was asked the same may have
            // redeemed it, and bound its person, while this one was refused it.
            Err(ProofError::Refused(ProofRefused::Code)) => {
                return Ok(match self.admitted(exchange, None, now_ms)? {
                    Admission::Unproved => Proved::Refused(ProofRefused::Code),
                    judged => Proved::Judged(judged),
                });
            }
            Err(ProofError::Refused(refused)) => return Ok(Proved::Refused(refused)),
            Err(ProofError::Unavailable(why)) => return Ok(Proved::Unavailable(why)),
        };
        let tag = self
            .addresses
            .tag(exchange.machine, exchange.instance, &person);
        let delegation = Delegation {
            person,
            until_ms: now_ms.saturating_add(self.login.person_ttl_ms),
            sealed: Vec::new(),
            tag: Some(tag),
        };
        self.admitted(exchange, Some(&delegation), now_ms)
            .map(Proved::Judged)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::https::principal_conformance::TestProof;
    use core::sync::atomic::{AtomicU32, Ordering};
    use sce_rust_session_store::{
        Conflict, MemoryStore, Offered, SessionStore, Under, Write, WriteError,
    };

    const SERVER: &str = "server";
    const ISSUER: &str = "https://id.example";
    const KEY: [u8; 32] = [7; 32];
    const TERMS: Terms = Terms {
        lease_ms: 10_000,
        provisional_ms: 1_000,
        max_members: 4,
        proof_required: false,
    };
    const LOGIN: Login = Login {
        login_ms: 30_000,
        person_ttl_ms: 5_000,
        proof: PersonProof::Accepted,
    };

    fn port() -> TestProof {
        TestProof::new(KEY, ISSUER, SERVER, 60_000)
    }

    fn offering(key: &'static str, incarnation: u64) -> Offering<'static> {
        Offering {
            server: SERVER,
            machine: "phone",
            instance: "a1",
            key,
            incarnation,
        }
    }

    /// The exchange of `phone/a1`, signed by `key-a`, that names `incarnation` and carries `proof`.
    fn confirming(incarnation: u64, proof: &[u8]) -> Confirming<'_> {
        Confirming {
            machine: "phone",
            instance: "a1",
            key: "key-a",
            incarnation,
            mark: 1,
            credential: Some("key-a"),
            proof,
        }
    }

    /// What `edge` offered the join of `phone/a1` at `now_ms`, its name held by `key-a`.
    fn joined<P: IdentityProof>(edge: &Edge<'_, MemoryStore, P>, now_ms: u64) -> Offered {
        match edge
            .join("phone", "a1", "n1", false, Some("key-a"), now_ms)
            .expect("a join")
        {
            Joined::Offered(offered) => offered,
            Joined::Held => panic!("nobody else holds the name"),
        }
    }

    /// A proof of `subject` the provider the port trusts made at `made_ms` for `offering`.
    fn proof(subject: &str, offering: &Offering<'_>, made_ms: u64) -> Vec<u8> {
        TestProof::make(
            &KEY,
            ISSUER,
            SERVER,
            subject,
            &Challenge::of(offering),
            made_ms,
        )
    }

    /// docs/formal/Principals.tla, `without_bound_instance` and `without_bound_incarnation`: the
    /// challenge names the server, the instance, its key and the incarnation, so a proof made for
    /// one of them is no proof for another. Red if any part is left out of the hash.
    #[test]
    fn a_challenge_is_bound_to_its_server_instance_key_and_incarnation() {
        let one = offering("key-a", 7);
        assert_eq!(Challenge::of(&one), Challenge::of(&one), "it is computed");
        for other in [
            Offering {
                server: "elsewhere",
                ..one
            },
            Offering {
                machine: "tablet",
                ..one
            },
            Offering {
                instance: "b2",
                ..one
            },
            Offering {
                key: "key-b",
                ..one
            },
            Offering {
                incarnation: 8,
                ..one
            },
        ] {
            assert_ne!(Challenge::of(&one), Challenge::of(&other), "{other:?}");
        }
        assert_ne!(
            Challenge::of(&Offering {
                machine: "ph",
                instance: "onea1",
                ..one
            }),
            Challenge::of(&one),
            "each part is kept apart from the next by its length"
        );
        assert_eq!(
            Challenge::of(&one).text().len(),
            43,
            "base64url of 32 bytes"
        );
    }

    /// The key every edge of these tests makes the tags of addresses with.
    fn addresses() -> AddressKey {
        AddressKey(Zeroizing::new([7; ADDRESS_SECRET_BYTES]))
    }

    /// A random source that draws `0` alone, or nothing.
    struct Drawing(bool);

    impl RandomSource for Drawing {
        fn fill(&mut self, bytes: &mut [u8]) -> bool {
            bytes.fill(0);
            self.0
        }
    }

    /// docs/adr/0116, the amendment of 2026-12-28: a person has one tag at an instance, whenever
    /// they proved who they are, and another at every other instance, under another secret, and from
    /// another issuer; no two of its parts run together. Red if any of the values is left out.
    #[test]
    fn a_tag_is_of_one_person_at_one_instance_under_one_secret() {
        let person = |issuer: &str, subject: &str, proved_ms| Person {
            issuer: issuer.to_string(),
            subject: subject.to_string(),
            proved_ms,
            method: "pwd".to_string(),
        };
        let alice = person(ISSUER, "alice", 1);
        let key = addresses();
        let tag = key.tag("phone", "a1", &alice);
        assert_eq!(tag, key.tag("phone", "a1", &person(ISSUER, "alice", 2)));
        for other in [
            key.tag("phone", "a2", &alice),
            key.tag("tablet", "a1", &alice),
            key.tag("phone", "a1", &person(ISSUER, "bob", 1)),
            key.tag("phone", "a1", &person("https://b.example", "alice", 1)),
            key.tag(
                "phone",
                "a1",
                &person(&ISSUER[..ISSUER.len() - 1], "ealice", 1),
            ),
            AddressKey(Zeroizing::new([8; ADDRESS_SECRET_BYTES])).tag("phone", "a1", &alice),
        ] {
            assert_ne!(tag, other);
        }
        assert_eq!(
            format!("{key:?}"),
            "AddressKey(..)",
            "a log tells no secret"
        );
    }

    /// A store's first key is of what was drawn, one more start is given it again, and a source that
    /// draws nothing keeps nothing. Red if a key is of the bytes a failed draw left.
    #[test]
    fn a_key_is_kept_once_and_only_of_what_was_drawn() {
        let store = MemoryStore::new();
        assert!(AddressKey::keep(&store, &mut Drawing(false)).is_err());
        assert_eq!(store.address_secret().expect("read"), None);
        let (first, _) = AddressKey::keep(&store, &mut Drawing(true)).expect("a key");
        assert_eq!(first.0[..], [0; ADDRESS_SECRET_BYTES]);
        let (again, _) =
            AddressKey::keep(&store, &mut sce_rust_crypto::random::SystemRandom).expect("a key");
        assert_eq!(again.0[..], first.0[..]);

        let short = MemoryStore::new();
        short.keep_address_secret(b"short").expect("kept");
        assert!(AddressKey::keep(&short, &mut Drawing(true)).is_err());
    }

    /// docs/adr/0116, D2: a join that says a proof follows waits `login_ms`; an exchange without a
    /// proof does not confirm it, nor one whose proof was made for another incarnation or another
    /// key (a proof given by another device), and the offer stands; the exchange whose proof was
    /// made for it binds the person until `person_ttl_ms` from that moment. Red if the edge judges a
    /// proof against any challenge but the offer's own.
    #[test]
    fn only_a_proof_made_for_the_offer_confirms_it() {
        let store = MemoryStore::new();
        let port = port();
        let edge = Edge {
            store: &store,
            port: &port,
            server: SERVER,
            terms: TERMS,
            login: LOGIN,
            addresses: &addresses(),
        };
        let offered = joined(&edge, 100);
        assert_eq!(offered.expires_ms, 30_100, "the offer waits login_ms");
        assert_eq!(
            store
                .admit("phone/a1", offered.incarnation, 1, TERMS, 200)
                .expect("an exchange"),
            Admission::Unproved
        );
        let earlier = proof("alice", &offering("key-a", offered.incarnation - 1), 300);
        assert_eq!(
            edge.confirm(&confirming(offered.incarnation, &earlier), 400)
                .expect("judged"),
            Proved::Refused(ProofRefused::Challenge),
            "a proof of who was there before"
        );
        let thiefs = proof("mallory", &offering("key-t", offered.incarnation), 300);
        assert_eq!(
            edge.confirm(&confirming(offered.incarnation, &thiefs), 400)
                .expect("judged"),
            Proved::Refused(ProofRefused::Challenge),
            "a proof made for another device's key"
        );
        assert!(
            store
                .membership("phone/a1")
                .expect("reading")
                .offer
                .is_some(),
            "a refused proof leaves the offer standing"
        );
        let good = proof("alice", &offering("key-a", offered.incarnation), 20_000);
        assert_eq!(
            edge.confirm(&confirming(offered.incarnation, &good), 20_000)
                .expect("judged"),
            Proved::Judged(Admission::Confirmed {
                mark: 1,
                ended: None,
                undelivered: 0,
            })
        );
        let delegation = store
            .membership("phone/a1")
            .expect("reading")
            .member
            .and_then(|member| member.delegation)
            .expect("the person the proof names");
        assert_eq!(
            (
                delegation.person.issuer.as_str(),
                delegation.person.subject.as_str()
            ),
            (ISSUER, "alice")
        );
        assert_eq!(delegation.until_ms, 25_000, "person_ttl_ms from the proof");
        assert_eq!(
            delegation.tag,
            Some(addresses().tag("phone", "a1", &delegation.person)),
            "what an address of theirs names them by"
        );
    }

    /// A port whose identity provider does not answer: it judges no proof.
    struct Unanswered;

    impl IdentityProof for Unanswered {
        fn verify(&self, _: &[u8], _: &Awaited<'_>, _: u64) -> Result<Person, ProofError> {
            Err(ProofError::Unavailable(Unjudged::Unreachable))
        }
    }

    /// docs/adr/0116, D8, amended 2026-11-28: a proof the port could not judge is no refusal of
    /// it. The edge answers that the port could not judge it and writes nothing, and the offer
    /// stands for a proof judged good. Red if the edge reads a port's `Unavailable` as a
    /// refusal, or binds anyone on it.
    #[test]
    fn a_proof_the_port_could_not_judge_writes_nothing_and_the_offer_stands() {
        let store = MemoryStore::new();
        let unanswered = Edge {
            store: &store,
            port: &Unanswered,
            server: SERVER,
            terms: TERMS,
            login: LOGIN,
            addresses: &addresses(),
        };
        let offered = joined(&unanswered, 100);
        let good = proof("alice", &offering("key-a", offered.incarnation), 200);
        assert_eq!(
            unanswered
                .confirm(&confirming(offered.incarnation, &good), 200)
                .expect("judged"),
            Proved::Unavailable(Unjudged::Unreachable)
        );
        let membership = store.membership("phone/a1").expect("reading");
        assert!(membership.member.is_none(), "nothing was written");
        assert!(membership.offer.is_some(), "the offer stands");

        let port = port();
        let answering = Edge {
            store: &store,
            port: &port,
            server: SERVER,
            terms: TERMS,
            login: LOGIN,
            addresses: &addresses(),
        };
        assert_eq!(
            answering
                .confirm(&confirming(offered.incarnation, &good), 300)
                .expect("judged"),
            Proved::Judged(Admission::Confirmed {
                mark: 1,
                ended: None,
                undelivered: 0,
            }),
            "the offer stood for the proof once the port could judge it"
        );
    }

    /// docs/adr/0116, D6 (docs/formal/Principals.tla, `without_condition`): a run whose write comes
    /// at or after the incarnation's `until` keeps nothing, however long the member's lease. Red
    /// if the edge binds a person with no `until` the write reads.
    #[test]
    fn a_run_written_after_the_persons_until_keeps_nothing() {
        let store = MemoryStore::new();
        let port = port();
        let edge = Edge {
            store: &store,
            port: &port,
            server: SERVER,
            terms: TERMS,
            login: LOGIN,
            addresses: &addresses(),
        };
        let offered = joined(&edge, 0);
        let made = proof("alice", &offering("key-a", offered.incarnation), 100);
        assert!(matches!(
            edge.confirm(&confirming(offered.incarnation, &made), 100),
            Ok(Proved::Judged(Admission::Confirmed { .. }))
        ));
        let lease = store.acquire("room", "a", 60_000, 0).expect("a lease");
        let under = [Under {
            member: "phone/a1",
            incarnation: offered.incarnation,
        }];
        let written = store
            .write(
                "room",
                &Write {
                    now_ms: 600,
                    under: &under,
                    ..Write::put(b"kept", None, 0, lease.fence)
                },
            )
            .expect("a run kept while the person stands");
        assert!(matches!(
            store.write(
                "room",
                &Write {
                    now_ms: 5_100,
                    under: &under,
                    ..Write::put(b"late", None, written.version, lease.fence)
                },
            ),
            Err(WriteError::Conflict(Conflict::Incarnation {
                current: None,
                ..
            }))
        ));
    }

    /// A port that is refused every code, and is asked while another server of the store may judge
    /// the same proof (`elsewhere`), as a provider redeems a code for the first that asks.
    struct Refusing<'a> {
        elsewhere: Option<&'a MemoryStore>,
        asked: AtomicU32,
    }

    impl IdentityProof for Refusing<'_> {
        fn verify(&self, proof: &[u8], _: &Awaited<'_>, now_ms: u64) -> Result<Person, ProofError> {
            self.asked.fetch_add(1, Ordering::Relaxed);
            if let Some(store) = self.elsewhere {
                let port = port();
                let edge = Edge {
                    store,
                    port: &port,
                    server: SERVER,
                    terms: TERMS,
                    login: LOGIN,
                    addresses: &addresses(),
                };
                let offer = store
                    .membership("phone/a1")
                    .expect("reading")
                    .offer
                    .expect("the offer both are asked for");
                assert!(matches!(
                    edge.confirm(&confirming(offer.incarnation, proof), now_ms),
                    Ok(Proved::Judged(Admission::Confirmed { .. }))
                ));
            }
            Err(ProofRefused::Code.into())
        }
    }

    /// docs/adr/0116, the amendment of 2026-12-27: a code refused because another server of the
    /// store redeemed it meanwhile is answered as what the store then holds, and one refused by the
    /// provider alone as a refusal. Red if a person whose login went through is told it did not.
    #[test]
    fn a_code_another_server_redeemed_is_answered_from_the_store() {
        for elsewhere in [true, false] {
            let store = MemoryStore::new();
            let port = Refusing {
                elsewhere: elsewhere.then_some(&store),
                asked: AtomicU32::new(0),
            };
            let edge = Edge {
                store: &store,
                port: &port,
                server: SERVER,
                terms: TERMS,
                login: LOGIN,
                addresses: &addresses(),
            };
            let offered = joined(&edge, 100);
            let good = proof("alice", &offering("key-a", offered.incarnation), 200);
            let expected = if elsewhere {
                Proved::Judged(Admission::Current { mark: 1 })
            } else {
                Proved::Refused(ProofRefused::Code)
            };
            let exchange = confirming(offered.incarnation, &good);
            assert_eq!(edge.confirm(&exchange, 300).expect("judged"), expected);
            assert_eq!(
                store
                    .membership("phone/a1")
                    .expect("reading")
                    .member
                    .is_some(),
                elsewhere
            );
        }
    }

    /// docs/adr/0116, the amendment of 2026-12-27: the port is asked [`PROOFS_AN_OFFER`] times for
    /// one offer and never for a member that stands, and an exchange that carries no proof asks
    /// nothing and counts for none. Red if whoever holds an offer can have the port asked on and on.
    #[test]
    fn the_port_is_asked_a_bounded_number_of_times_for_one_offer() {
        let store = MemoryStore::new();
        let port = Refusing {
            elsewhere: None,
            asked: AtomicU32::new(0),
        };
        let edge = Edge {
            store: &store,
            port: &port,
            server: SERVER,
            terms: TERMS,
            login: LOGIN,
            addresses: &addresses(),
        };
        let offered = joined(&edge, 100);
        for asked in 1..=PROOFS_AN_OFFER {
            assert_eq!(
                edge.confirm(&confirming(offered.incarnation, b"code"), 200)
                    .expect("judged"),
                Proved::Refused(ProofRefused::Code)
            );
            assert_eq!(
                edge.confirm(&confirming(offered.incarnation, b""), 200)
                    .expect("judged"),
                Proved::Judged(Admission::Unproved)
            );
            assert_eq!(port.asked.load(Ordering::Relaxed), asked);
        }
        for _ in 0..2 {
            assert_eq!(
                edge.confirm(&confirming(offered.incarnation, b"code"), 200)
                    .expect("judged"),
                Proved::Judged(Admission::Fenced { current: None })
            );
        }
        assert_eq!(port.asked.load(Ordering::Relaxed), PROOFS_AN_OFFER);

        let next = joined(&edge, 300);
        let answering = Edge {
            store: &store,
            port: &self::port(),
            server: SERVER,
            terms: TERMS,
            login: LOGIN,
            addresses: &addresses(),
        };
        let good = proof("alice", &offering("key-a", next.incarnation), 300);
        assert!(matches!(
            answering.confirm(&confirming(next.incarnation, &good), 400),
            Ok(Proved::Judged(Admission::Confirmed { .. }))
        ));
        assert_eq!(
            edge.confirm(&confirming(next.incarnation, &good), 500)
                .expect("judged"),
            Proved::Judged(Admission::Current { mark: 1 }),
            "a confirmation repeated"
        );
        assert_eq!(port.asked.load(Ordering::Relaxed), PROOFS_AN_OFFER);
    }
}
