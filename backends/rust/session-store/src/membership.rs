// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The members of an open machine, as a server holds them (ADR 0113, D4 and D5;
//! docs/formal/OpenInstances.tla).
//!
//! A machine of a deployment may run as an open set of instances, each a sender of its own that
//! no deployment lists. A server binds each as it arrives, and holds what it binds by these rules:
//!
//! * **A join offers.** An exchange that names no incarnation is answered with an incarnation the
//!   store draws from its one counter, so none is given twice, across a restart either
//!   ([`MembershipStore::offer`]). The offer is kept for the join's nonce: a join repeated while
//!   its offer stands is offered the same incarnation again, so an answer lost and asked for again
//!   changes nothing. An offer replaces the one before it, and puts no member out.
//! * **An exchange confirms.** The first exchange that names the offer makes the instance a member
//!   under it, in one write, and ends the incarnation it had before ([`MembershipStore::admit`]),
//!   and the outbox kept under the member's name with it: what was sent to one incarnation is never
//!   given to the next, which may act for another person (ADR 0116, D1). A join that arrives late
//!   only offers, so it puts no live member out: the three-way handshake of RFC 9293 section 3.5.
//! * **A member is leased.** Each exchange renews its lease. A member whose messages no session
//!   kept lives `provisional_ms` past its last exchange; once a write keeps a run made under it
//!   (`Write::under`) it lives `lease_ms` ([`Terms`]). What has run out is a member no longer,
//!   whether or not [`MembershipStore::end_expired`] has removed it yet. The write that removes it
//!   ends the outbox kept under its name, as the one that confirms another incarnation does, so
//!   whichever comes first leaves the other nothing to end.
//! * **An incarnation the store does not hold is fenced** ([`Admission::Fenced`]): the exchange
//!   takes nothing in, and its instance learns that what it waited on has an unknown outcome.
//! * **No member is taken past the bound** ([`Admission::Full`]): a member whose lease ran out
//!   does not count, and none that stands is put out for a new one.
//! * **A member may act for a person** (ADR 0116, D1 and D6; docs/formal/Principals.tla): the
//!   person a proof bound for the offered incarnation, kept with the member the exchange that
//!   carried it confirmed ([`MembershipStore::admit_as`]), until a moment no exchange moves
//!   ([`Delegation`]). An incarnation acts for at most one person, from its confirmation to its
//!   end, and for nobody when none was bound; no later exchange under it changes either. Past its
//!   `until` the member stands no more, as past its lease, so no write made under it keeps
//!   anything. A renewal moves `until` alone, and only for the same person
//!   ([`MembershipStore::renew_delegation`]); a revocation ends, in one write, every incarnation it
//!   names, by a call of the host ([`MembershipStore::end_revoked`]) or, for a person, by a
//!   session's own write with the state that says so ([`Write::revoked`], ADR 0238, step 8). A
//!   member ended so stands at no moment ([`Member::revoked`]), and stays until
//!   [`MembershipStore::end_expired`] removes it and tells the host, as it does of every one that
//!   ran out: a member removed by another's write would be an end that no host that holds something
//!   of it hears of.
//! * **A name is held by the credential it was joined with** ([`Join::credential`]), for a server
//!   that proves a name by whatever its first exchange brought (trust on first use): while an offer
//!   or a member of the name stands, no join and no exchange that brings another credential is
//!   answered or taken in ([`Joined::Held`], [`Admission::Held`]). The credential is kept with the
//!   offer and with the member and nowhere else, so it is forgotten with them: a name whose join
//!   nothing confirmed is free again once the offer ran out, and one whose member ended is free
//!   from then on.
//! * **An envelope says who it was addressed to** ([`Addressee`]; ADR 0116, the amendment of
//!   2026-12-28): the name of an instance is the same for whoever signs in there, so an address
//!   given for one of them would reach the next. The address therefore says who stood behind the
//!   incarnation it was given for ([`Behind`]): nobody, or a person, by a tag of them that the edge
//!   made under a secret of the store ([`PersonTag`], [`MembershipStore::keep_address_secret`]). A
//!   delegation keeps the tag beside its person, and the outbox of the member takes an envelope
//!   only while the one it names is the one behind it ([`Append::addressed`]). The store makes no
//!   tag: it keeps the secret, and compares.
//! * **The low-water mark** of a member is the lowest number of its incarnation whose answer it
//!   has not: it only rises, and a session drops the completion records below the one the store
//!   holds, never below one a process saw and a crash may take back.
//!
//! A member is named by text the store does not read: the name its binding gives the pair
//! (machine, instance), as an outbox's client is named. An incarnation is a number of the store's
//! counter, so it names one member alone.
//!
//! [`Append::addressed`]: crate::Append::addressed
//! [`Write::under`]: crate::Write::under
//! [`Write::revoked`]: crate::Write::revoked

use std::error::Error;
use std::fmt;

use crate::outbox::Expired;
use crate::settled::{Settlement, Settling};
use crate::{Failure, SessionStore};

/// What a deployment holds the members of an open machine to (ADR 0113, D4 and D6). No number of
/// it has a default: each is the deployment's, as a lease's length is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Terms {
    /// `lease_ms`: how long a member a session kept a message of stays one past its last exchange.
    pub lease_ms: u64,
    /// `provisional_ms`: how long a member no session kept a message of stays one past its last
    /// exchange, and how long an offer stands, unless the offer waits for a proof that takes
    /// longer (ADR 0116, D2).
    pub provisional_ms: u64,
    /// `max_instances`: the most members that stand at once.
    pub max_members: u64,
    /// Whether every member acts for a person (ADR 0116, the amendment of 2026-12-27): one that acts
    /// for nobody, made before it was asked, is renewed no more, and an offer that waits for no
    /// proof makes no member.
    pub proof_required: bool,
}

/// The incarnation a join was offered, and when the offer stops standing unless an exchange
/// confirms it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Offered {
    pub incarnation: u64,
    pub expires_ms: u64,
}

/// What a join brings ([`MembershipStore::offer_as`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Join<'a> {
    /// The nonce a repeat of the join carries again.
    pub nonce: &'a str,
    /// What it says follows its offer.
    pub joining: Joining,
    /// What names the credential the join proved the name with, a text the store compares and never
    /// reads: the thumbprint of a key, the digest of a secret. `None` where the name is proved by
    /// something the membership does not hold (a token issued for it, a certificate, a key an
    /// operator registered), which nothing here judges.
    pub credential: Option<&'a str>,
}

/// What an exchange that names an incarnation brings ([`MembershipStore::admit_as`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Exchange<'a> {
    /// The incarnation it names.
    pub incarnation: u64,
    /// Its low-water mark.
    pub mark: u64,
    /// What names the credential it proved the name with, as [`Join::credential`] does.
    pub credential: Option<&'a str>,
    /// The delegation a proof of a person it carries binds, one the host judged good for the
    /// incarnation it names (ADR 0116, D2).
    pub delegation: Option<&'a Delegation>,
}

/// How the store answered a join ([`MembershipStore::offer_as`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Joined {
    /// The incarnation it was offered.
    Offered(Offered),
    /// The name is held by another credential, of a member or an offer that stands: nothing was
    /// written.
    Held,
}

/// How the store judged an exchange that names an incarnation ([`MembershipStore::admit_as`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Admission {
    /// The member's own incarnation: its lease was renewed, and `mark` is its low-water mark as
    /// the store now holds it, the larger of the one held and the one the exchange carried.
    Current { mark: u64 },
    /// The offer it names was confirmed by this write: the instance is a member under it, `mark`
    /// is its low-water mark, and `ended` the incarnation it held before, which the same write
    /// ended, and the outbox kept under its name with it: `undelivered` counts the envelopes that
    /// outbox still owed.
    Confirmed {
        mark: u64,
        ended: Option<u64>,
        undelivered: u64,
    },
    /// The store holds no such incarnation for the member: the exchange took nothing in.
    /// `current` is the member's incarnation, `None` when no member stands.
    Fenced { current: Option<u64> },
    /// The offer stands, and as many members stand as the bound allows: nothing was taken, and
    /// the exchange may be made again.
    Full,
    /// The offer it names waits for a proof of a person (ADR 0116, D2), and the exchange carried
    /// none the host judged good: nothing was taken, and the offer stands until it runs out for an
    /// exchange that carries one.
    Unproved,
    /// The name is held by another credential than the exchange proved it with, of a member or an
    /// offer that stands: nothing was taken, whatever incarnation the exchange names.
    Held,
}

/// What a join says follows its offer (ADR 0116, D2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Joining {
    /// The next exchange that names the offer confirms it.
    Exchange,
    /// The exchange that confirms the offer carries a proof of a person, made for it: the offer
    /// waits for one, `login_ms` and no longer, and no exchange without one confirms it.
    Proof,
    /// As [`Self::Proof`], and the person proves who they are anew: a proof of an authentication
    /// from before the offer is none for it (docs/adr/0117, point 9 of the amendment of 2026-12-27).
    /// Whether it is so is the port's to judge; the store keeps what was said, and when the offer
    /// was made ([`Judging::Counted`]).
    FreshProof,
}

impl Joining {
    /// Whether the offer waits for a proof of a person.
    pub fn awaits_a_proof(self) -> bool {
        match self {
            Self::Exchange => false,
            Self::Proof | Self::FreshProof => true,
        }
    }
}

/// A person as an identity provider proved them (ADR 0116, D2 and D3): what the host's port of
/// proofs answers for a proof it judged good, and what a document reads of the person an instance
/// acts for. No display name, address or group is among its fields: those are the application's
/// data, and facts of a stream (D5).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Person {
    /// Who proved them: the identity provider's issuer (OpenID Connect's `iss`).
    pub issuer: String,
    /// Who they are to their issuer (`sub`): unique within the issuer alone, so the two are one
    /// key ([`PersonKey`]).
    pub subject: String,
    /// When they proved it (`auth_time`), in milliseconds since the Unix epoch.
    pub proved_ms: u64,
    /// How they proved it, as the port that judged the proof names it.
    pub method: String,
}

impl Person {
    /// The key the person is found by: their issuer and their subject.
    pub fn key(&self) -> PersonKey<'_> {
        PersonKey {
            issuer: &self.issuer,
            subject: &self.subject,
        }
    }
}

/// Who a person is, as a store finds them: a subject is unique only within its issuer, so the two
/// are one key (OpenID Connect Core 1.0, section 2, `sub`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PersonKey<'a> {
    pub issuer: &'a str,
    pub subject: &'a str,
}

/// The person an incarnation acts for, and until when (ADR 0116, D1 and D6): a part of the
/// membership, written by the confirmation that bound it and ended with the incarnation, never a
/// record with a life of its own.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Delegation {
    pub person: Person,
    /// `until`: the moment the incarnation stops acting for the person, and so ends, in
    /// milliseconds since the Unix epoch: `person_ttl_ms` after the proof or the last renewal. No
    /// exchange moves it, and a renewal moves it alone ([`MembershipStore::renew_delegation`]).
    pub until_ms: u64,
    /// Bytes kept with the delegation that the store never reads: empty in one the edge writes. A
    /// store that wraps another and seals what it keeps (ADR 0109, D8) keeps the person's sealed
    /// record here in the one it wraps, and of the person in that one's other fields only the
    /// entry it finds them by.
    pub sealed: Vec<u8>,
    /// How an address names the person at this member ([`PersonTag`]). `None` for a delegation the
    /// store kept before addresses said for whom they were given: no address names it, so none
    /// reaches it.
    pub tag: Option<PersonTag>,
}

/// A person at one instance, as an address of the instance names them (ADR 0116, the amendment of
/// 2026-12-28): a keyed digest of the member's name, their issuer and their subject under the
/// store's secret for addresses ([`MembershipStore::keep_address_secret`]). It is the same whenever
/// the same person signs in at the same instance, another at every other instance, and tells whoever
/// reads an address nothing about who they are. The store never makes one: it keeps it with the
/// delegation and compares it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct PersonTag(pub [u8; PersonTag::BYTES]);

impl PersonTag {
    /// How many bytes a tag is.
    pub const BYTES: usize = 16;
}

/// Who stands behind an incarnation, as an address says it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Behind {
    /// Nobody: the incarnation acts for no person.
    Nobody,
    /// The person of this tag.
    Person(PersonTag),
}

/// Whom an envelope was addressed to, beside the incarnation it was written for
/// ([`Append::under`](crate::Append::under)).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Addressee {
    /// The incarnation alone: a client whose machine's members act for no person, or an envelope
    /// that answers one the incarnation itself sent.
    Incarnation,
    /// An instance whose members may act for persons, and not which of them: an address that says
    /// for whom it was given of nobody. Nobody receives it, since the one it was meant for is not
    /// known.
    Unsaid,
    /// Whoever is `Behind`: a member they stand behind, and no other.
    Behind(Behind),
}

impl Addressee {
    /// Whether an envelope addressed so is for the one `behind` a member, who is not known while it
    /// is `None`.
    pub fn reaches(self, behind: Option<Behind>) -> bool {
        match self {
            Addressee::Incarnation => true,
            Addressee::Unsaid => false,
            Addressee::Behind(meant) => behind == Some(meant),
        }
    }
}

/// The secret a store keeps for the tags of its addresses
/// ([`MembershipStore::keep_address_secret`]).
#[derive(Clone, PartialEq, Eq)]
pub struct AddressSecret {
    /// The secret the store holds from now on: the one that was drawn, or the one it held before.
    pub secret: Vec<u8>,
    /// The members the write that kept it ended, each by the entry the store keeps it under, in the
    /// order of those entries' UTF-8 bytes: none where the store held a secret already.
    pub ended: Vec<RevokedMember>,
}

impl fmt::Debug for AddressSecret {
    /// The members alone: a secret is written into no log.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AddressSecret")
            .field("ended", &self.ended)
            .finish_non_exhaustive()
    }
}

/// A member as the store holds it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Member {
    /// The incarnation it is a member under.
    pub incarnation: u64,
    /// Its low-water mark: every number of its incarnation below this has its answer.
    pub mark: u64,
    /// When its lease runs out unless an exchange renews it, in milliseconds since the Unix epoch.
    /// It stops being a member then, or at its delegation's `until` when that comes first
    /// ([`Member::ends_ms`]).
    pub expires_ms: u64,
    /// Whether a write kept a run made under it (`Write::under`).
    ///
    /// [`Write::under`]: crate::Write::under
    pub kept: bool,
    /// The lease it is renewed to once a write kept a run of it: the `lease_ms` of the terms it
    /// was last admitted under.
    pub lease_ms: u64,
    /// The person its incarnation acts for, or `None` when it acts for nobody (ADR 0116, D1):
    /// bound by the exchange that confirmed it, and never by a later one.
    pub delegation: Option<Delegation>,
    /// The credential the name is held by while the member stands ([`Join::credential`]), as the
    /// store keeps it ([`MembershipStore::credential_entry`]). `None` when no exchange of the member
    /// brought one: the next that does is the one it is held by.
    pub credential: Option<String>,
}

impl Member {
    /// When it stops being a member unless an exchange renews it: the end of its lease, or its
    /// delegation's `until` when that comes first, which no exchange moves.
    pub fn ends_ms(&self) -> u64 {
        self.delegation
            .as_ref()
            .map_or(self.expires_ms, |delegation| {
                self.expires_ms.min(delegation.until_ms)
            })
    }

    /// Whether a revocation ended it ([`MembershipStore::end_revoked`], [`Write::revoked`]): it
    /// stands at no moment, whatever a clock is set to, and waits for the sweep that removes it.
    ///
    /// [`Write::revoked`]: crate::Write::revoked
    pub fn revoked(&self) -> bool {
        self.ends_ms() == 0
    }

    /// Who stands behind it, as an address says it: nobody, or the person of its delegation by their
    /// tag. `None` for a person whose tag the store does not hold ([`Delegation::tag`]), whom no
    /// address names.
    pub fn behind(&self) -> Option<Behind> {
        match &self.delegation {
            None => Some(Behind::Nobody),
            Some(delegation) => delegation.tag.map(Behind::Person),
        }
    }
}

/// An offer that waits for the exchange that confirms it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Offer {
    pub incarnation: u64,
    /// The nonce of the join it answers.
    pub nonce: String,
    pub expires_ms: u64,
    /// When it was made, by the host's clock. A repeat of the join is answered by the offer and
    /// moves it in nothing. One kept before this was has the latest moment a store holds, which no
    /// authentication is after.
    pub offered_ms: u64,
    /// What the join said follows it: an exchange, or an exchange with a proof of a person.
    pub joining: Joining,
    /// The credential the name is held by while the offer stands ([`Join::credential`]), as the
    /// store keeps it ([`MembershipStore::credential_entry`]).
    pub credential: Option<String>,
    /// How many proofs of a person were judged for it ([`MembershipStore::judge_offer`]).
    pub judged: u32,
}

/// Whether an offer is to be judged by one more proof ([`MembershipStore::judge_offer`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Judging {
    /// It waits for one, and this is the `number`-th judged for it, kept before it is judged. It
    /// was made at `offered_ms` ([`Offer::offered_ms`]), and `fresh` says whether its join
    /// announced a new authentication ([`Joining::FreshProof`]).
    Counted {
        number: u32,
        offered_ms: u64,
        fresh: bool,
    },
    /// No offer of that incarnation waits for a proof, now that this was asked: there is nothing to
    /// judge.
    Nothing,
}

/// What the store holds of one member's name: the member, and an offer, each when it holds one.
/// Either may have run out and not yet been removed ([`MembershipStore::end_expired`]).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Membership {
    pub member: Option<Member>,
    pub offer: Option<Offer>,
}

/// Who holds a member's name at one moment ([`Membership::holder`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Holder<'a> {
    /// Nobody: no member and no offer of the name stands.
    Nobody,
    /// A member or an offer that stands, neither of which any exchange proved with a credential the
    /// membership holds.
    Unnamed,
    /// The credential of the member that stands, or of the offer that does, as the store keeps it
    /// ([`MembershipStore::credential_entry`]).
    Credential(&'a str),
}

impl Membership {
    /// Who holds the name at `now_ms`.
    pub fn holder(&self, now_ms: u64) -> Holder<'_> {
        judge::holder(self.member.as_ref(), self.offer.as_ref(), now_ms)
    }
}

/// An incarnation a write was made under ([`Write::under`]): the write keeps nothing unless the
/// store holds it.
///
/// [`Write::under`]: crate::Write::under
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Under<'a> {
    /// The member's name.
    pub member: &'a str,
    pub incarnation: u64,
}

/// A member [`MembershipStore::end_expired`] removed: what a host held for it ends with it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ended {
    /// The entry the store kept the member under ([`MembershipStore::member_entry`]): its name,
    /// for a store that keeps names as they are given.
    pub member: String,
    pub incarnation: u64,
    /// The envelopes the outbox of a client of the member's name still owed, oldest first, let go
    /// by the write that removed the member as an expiry lets one go ([`SessionStore::expire`]):
    /// each was noted for the session that sent it, when the store holds that session, and each
    /// names its client as the exchanges name it.
    pub undelivered: Vec<Expired>,
}

/// A member whose incarnation [`MembershipStore::end_revoked`] ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RevokedMember {
    /// The entry the store keeps the member under ([`MembershipStore::member_entry`]): its name,
    /// for a store that keeps names as they are given.
    pub member: String,
    pub incarnation: u64,
}

/// What a revocation names (ADR 0116, D6). Every incarnation it names ends, in one write, by the
/// one way an incarnation ends: it stands no more, so an exchange under it is fenced and a write
/// made under it keeps nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Revocation<'a> {
    /// Every incarnation that acts for the person: what an operator, or the adapter of an identity
    /// provider that tells (back-channel logout), ends.
    Person(PersonKey<'a>),
    /// The incarnation the member of this name is a member under, whoever it acts for.
    Instance(&'a str),
    /// The incarnation `incarnation` of the member `member`, when it is the one it is a member
    /// under, or the one its offer waits to be confirmed under: what an instance that gives its
    /// incarnation up ends (docs/adr/0117, point 9 of the amendment of 2026-12-27). An offer named
    /// so is withdrawn, so that an exchange under it that arrives later confirms nobody.
    Incarnation { member: &'a str, incarnation: u64 },
}

/// How the store judged a renewal of a delegation ([`MembershipStore::renew_delegation`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Renewal {
    /// The delegation stands until `until_ms`, the later of the one held and the one given.
    Renewed { until_ms: u64 },
    /// The store holds no such incarnation standing for the member: nothing was written.
    /// `current` is the member's incarnation, `None` when no member stands.
    Fenced { current: Option<u64> },
    /// The incarnation acts for nobody, or for another person: nothing was written. A proof of
    /// another person renews nothing; it is a join (ADR 0116, D6).
    Refused,
}

/// The members of open machines, kept beside the sessions whose writes are made under them (ADR
/// 0113, D4 and D5), with the person each incarnation acts for (ADR 0116, D1). Every method is
/// one transaction.
pub trait MembershipStore: SessionStore {
    /// [`MembershipStore::offer_as`] for a join that says no proof follows it
    /// ([`Joining::Exchange`]) and brings no credential, which none that holds the name refuses.
    fn offer(
        &self,
        member: &str,
        nonce: &str,
        ttl_ms: u64,
        now_ms: u64,
    ) -> Result<Offered, Failure> {
        let join = Join {
            nonce,
            joining: Joining::Exchange,
            credential: None,
        };
        match self.offer_as(member, &join, ttl_ms, now_ms)? {
            Joined::Offered(offered) => Ok(offered),
            Joined::Held => Err(Failure::refused(
                "the store refused a join that brings no credential for the credential it brings",
            )),
        }
    }

    /// Answer `join` of `member` at `now_ms`:
    ///
    /// * when it brings a credential and the name is held by another one, of the member or the offer
    ///   that stands: [`Joined::Held`], nothing written;
    /// * the offer that stands for the same nonce and the same `joining`, as it stands;
    /// * or else an incarnation drawn from the store's counter, offered until `now_ms + ttl_ms` in
    ///   place of any offer before it, and kept with the credential the join brought, or the one
    ///   the name was held by when it brought none.
    ///
    /// The member, if one stands, is not touched. An offer for a proof is given `login_ms` as
    /// `ttl_ms` (ADR 0116, D2).
    fn offer_as(
        &self,
        member: &str,
        join: &Join<'_>,
        ttl_ms: u64,
        now_ms: u64,
    ) -> Result<Joined, Failure>;

    /// [`MembershipStore::admit_as`] for an exchange that carries no proof of a person and brings no
    /// credential: an offer it confirms makes a member that acts for nobody.
    fn admit(
        &self,
        member: &str,
        incarnation: u64,
        mark: u64,
        terms: Terms,
        now_ms: u64,
    ) -> Result<Admission, Failure> {
        let exchange = Exchange {
            incarnation,
            mark,
            credential: None,
            delegation: None,
        };
        self.admit_as(member, &exchange, terms, now_ms)
    }

    /// Judge `exchange` of `member` at `now_ms`, under `terms`, and write what it takes in:
    ///
    /// * when it brings a credential and the name is held by another one, of the member or the offer
    ///   that stands: [`Admission::Held`], nothing written, whatever incarnation it names;
    /// * the member's own incarnation, standing (its lease and its delegation's `until` both after
    ///   `now_ms`): its lease renewed from `now_ms` (`lease_ms` once a write kept a run of it,
    ///   `provisional_ms` before), its mark raised to the exchange's when that is above it, and
    ///   the person it acts for, or its acting for nobody, as it was: the exchange's `delegation` is
    ///   not read ([`Admission::Current`]); a member held by no credential is held by the
    ///   exchange's from then on;
    /// * the offer that stands for it, when it waits for a proof and the exchange carries none:
    ///   [`Admission::Unproved`], nothing written;
    /// * the offer that stands for it: unless as many other members stand as
    ///   [`Terms::max_members`] ([`Admission::Full`], nothing written), the instance is a member
    ///   under it with the exchange's mark (at least 1) and a provisional lease, acting for its
    ///   delegation's person until its `until`, or for nobody without one, and held by the
    ///   exchange's credential, or by the offer's when it brings none; the offer is taken,
    ///   and the member it had before is ended, with the outbox the store keeps for a client of its
    ///   name: what was sent to one incarnation is never given to the next (ADR 0116, D1). Every
    ///   envelope the outbox still owes is let go as an expiry lets one go
    ///   ([`SessionStore::expire`]), noted for the session that sent it, and the outbox is closed
    ///   ([`Admission::Confirmed`]);
    /// * anything else: [`Admission::Fenced`], nothing written.
    fn admit_as(
        &self,
        member: &str,
        exchange: &Exchange<'_>,
        terms: Terms,
        now_ms: u64,
    ) -> Result<Admission, Failure>;

    /// Count, at `now_ms`, one more proof about to be judged for the offer `incarnation` of
    /// `member` (ADR 0116, the amendment of 2026-12-27): when it stands, waits for a proof and fewer
    /// than `most` were judged for it, [`Judging::Counted`]. One that `most` were judged for is
    /// ended by this, and of it as of an incarnation no offer that waits has, the answer is
    /// [`Judging::Nothing`]. The count is kept before the proof is judged, so neither a process that
    /// ends nor another of the store gives a judgement back.
    fn judge_offer(
        &self,
        member: &str,
        incarnation: u64,
        most: u32,
        now_ms: u64,
    ) -> Result<Judging, Failure>;

    /// What the store holds of `member`.
    fn membership(&self, member: &str) -> Result<Membership, Failure>;

    /// Remove at most `limit` members and at most `limit` offers that ran out at or before
    /// `before_ms` (a member at the end of its lease or of its delegation, [`Member::ends_ms`]),
    /// those that ran out first first, and answer the members removed, in that order: what a host
    /// held for each ends with it. Each is named by the entry the store kept it under
    /// ([`Self::member_entry`]).
    ///
    /// The outbox the store keeps for a client of a removed member's name ends in the same write,
    /// what it still owes let go and answered with the member ([`Ended::undelivered`]) and the outbox
    /// closed, so that nothing of it stands once another incarnation of the member can be
    /// confirmed (ADR 0116, D1). So do the grants a client of that name has of blobs, in a store that
    /// keeps them (ADR 0153, D4). No further member is removed once the members removed owed
    /// `limit` envelopes between them: a later call removes the rest.
    fn end_expired(&self, before_ms: u64, limit: usize) -> Result<Vec<Ended>, Failure>;

    /// End every incarnation `revocation` names, standing or run out and not yet removed, in one
    /// write, and answer the members whose incarnations it ended, each by the entry the store keeps
    /// it under ([`Self::member_entry`]), in the order of those entries' UTF-8 bytes; one a
    /// revocation ended before is not answered again. An offer is no incarnation yet, and stays,
    /// unless its own incarnation is the one named ([`Revocation::Incarnation`]): it is then removed
    /// in the same write, and nothing is answered for it.
    ///
    /// Each stands at no moment from this write on ([`Member::revoked`]), as one a session's write
    /// revoked, and is not removed by it: the next [`Self::end_expired`] finds it first, ends its
    /// outbox and tells the host, which has the sessions that hold something of the member let go of
    /// it.
    fn end_revoked(&self, revocation: Revocation<'_>) -> Result<Vec<RevokedMember>, Failure>;

    /// Renew the delegation of `member` under `incarnation` for `person` until `until_ms`, at
    /// `now_ms` (ADR 0116, D6): a proof of the same person, or the host's answer that the identity
    /// provider's session stands. When the member stands under the incarnation and acts for that
    /// person, its `until` is moved to `until_ms` unless it is later already, and nothing else is
    /// moved: the person's `proved_ms` and `method` stay those of the proof that bound them, and
    /// the lease is the exchanges' ([`Renewal::Renewed`]). Otherwise nothing is written
    /// ([`Renewal::Fenced`], [`Renewal::Refused`]).
    fn renew_delegation(
        &self,
        member: &str,
        incarnation: u64,
        person: PersonKey<'_>,
        until_ms: u64,
        now_ms: u64,
    ) -> Result<Renewal, Failure>;

    /// At most `limit` of the members that act for a person, standing or run out and not yet
    /// removed, each by the entry the store keeps it under ([`Self::member_entry`]), in the order
    /// of their UTF-8 bytes, each after `after` when it is given. A pass over every delegation (the
    /// re-seal of ADR 0109, D8) reads them a page at a time, each page after the last entry of the
    /// one before.
    fn delegated_after(&self, after: Option<&str>, limit: usize) -> Result<Vec<String>, Failure>;

    /// Replace the [`Delegation::sealed`] bytes of the member `member` under `incarnation` with
    /// `sealed` when they are `held`, every other field kept, and answer whether it did: `false`,
    /// writing nothing, when the store holds no such member, it acts for nobody, or its bytes are
    /// others. This is how a store that seals what it keeps seals a person again under its active
    /// key (ADR 0109, D8).
    fn reseal_delegation(
        &self,
        member: &str,
        incarnation: u64,
        held: &[u8],
        sealed: &[u8],
    ) -> Result<bool, Failure>;

    /// The entry the store keeps the member named `member` under, as [`Self::end_expired`],
    /// [`Self::end_revoked`] and [`Self::delegated_after`] name it: the name itself for a store
    /// that keeps names as they are given; a store that keeps each as a keyed digest (ADR 0109, D8)
    /// answers the digest, which a host matches the members it knows by, as it matches a session by
    /// `SessionStore::indexed`.
    fn member_entry(&self, member: &str) -> String {
        member.to_string()
    }

    /// `credential` as the store keeps it with a member and with an offer ([`Member::credential`]):
    /// the text itself for a store that keeps it as it is given; a store that keeps each as a keyed
    /// digest (ADR 0109, D8) answers the digest, which a host compares with the one that holds a
    /// name ([`Membership::holder`]). A store that wraps another answers what that one does: no
    /// text is given here, since one that left it out would refuse every holder of a name.
    fn credential_entry(&self, credential: &str) -> String;

    /// Hold the store to `settling`, the values a server starts under, each of a name of its own
    /// (module [`settled`](crate::settled); ADR 0116, the amendment of 2026-12-27). Each is judged by
    /// what the store holds before the call. All are kept, or none:
    ///
    /// * a name the store holds nothing under keeps the value, and one it holds the same under keeps
    ///   its machines too;
    /// * another value is kept in place of the one held while nothing relies on it: the call speaks
    ///   for every machine it was settled for, the store holds no session and no entry of the
    ///   journal of any of them, and no member acts for a person;
    /// * past that it is kept only when it changes on purpose and the value held is the one it
    ///   replaces ([`Changes::OnPurpose`](crate::Changes::OnPurpose)), and every incarnation that
    ///   acts for a person ends in the same write, as [`Self::end_revoked`] ends one;
    /// * one that changes upwards ([`Changes::Upwards`](crate::Changes::Upwards)) relies on the
    ///   sessions of its machines alone, and is kept past that when it is the greater number;
    /// * or else [`Settlement::Refused`], nothing written.
    fn settle(&self, settling: &[Settling<'_>]) -> Result<Settlement, Failure>;

    /// Keep `drawn` as the secret the tags of addresses are made under ([`PersonTag`]) unless the
    /// store holds one already, and answer the one it holds from then on, so that every process of
    /// a store makes the same tags (ADR 0116, the amendment of 2026-12-28).
    ///
    /// The write that keeps the first one ends every member, whoever it acts for, as
    /// [`Self::end_revoked`] ends one: what the store held for them was addressed by a build whose
    /// addresses did not say for whom, so each instance joins again, and each person proves who they
    /// are again, before anything is sent to them. Members a revocation ended before are not
    /// answered.
    fn keep_address_secret(&self, drawn: &[u8]) -> Result<AddressSecret, Failure>;

    /// The secret the tags of addresses are made under, if the store holds one.
    fn address_secret(&self) -> Result<Option<Vec<u8>>, Failure>;

    /// Replace the bytes the secret for addresses is kept as with `sealed` when they are `held`, and
    /// answer whether it did. It ends nobody, since the secret stays the one it was: this is how a
    /// store that seals what it keeps seals it again under its active key (ADR 0109, D8). To give
    /// another secret here would leave members with tags no address will name.
    fn reseal_address_secret(&self, held: &[u8], sealed: &[u8]) -> Result<bool, Failure>;
}

/// The refusal of a store that keeps no members, given a write made under an incarnation: it
/// serves no open machine. Every store of this crate keeps them ([`MembershipStore`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NoMembership;

impl fmt::Display for NoMembership {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(
            "the store keeps no members, so it serves no open machine and keeps no write made \
             under an incarnation (docs/adr/0113, D5)",
        )
    }
}

impl Error for NoMembership {}

/// The decisions of membership, written once for every store, as the crate's rules of the leases
/// are.
pub(crate) mod judge {
    use super::{
        Addressee, Admission, Delegation, Exchange, Holder, Join, Joining, Judging, Member, Offer,
        Offered, Person, PersonKey, Renewal, Revocation, Terms,
    };
    use crate::outbox::Expired;
    use crate::{moment, rules, Conflict};

    /// Whether what runs out at `expires_ms` still stands at `now_ms`: as a lease, it runs out
    /// at that moment.
    pub(crate) fn stands(expires_ms: u64, now_ms: u64) -> bool {
        now_ms < expires_ms
    }

    /// Whether `member` still stands at `now_ms`: neither its lease nor its delegation ran out.
    pub(crate) fn member_stands(member: &Member, now_ms: u64) -> bool {
        stands(member.ends_ms(), now_ms)
    }

    /// Who holds the name of the member `held` and the offer `offered` at `now_ms`: the credential
    /// of the member while it stands, or of the offer while that does. The two are never of two
    /// credentials, since neither is written under one while the other stands under another.
    pub(crate) fn holder<'a>(
        held: Option<&'a Member>,
        offered: Option<&'a Offer>,
        now_ms: u64,
    ) -> Holder<'a> {
        let member = held.filter(|member| member_stands(member, now_ms));
        let offer = offered.filter(|offer| stands(offer.expires_ms, now_ms));
        if member.is_none() && offer.is_none() {
            return Holder::Nobody;
        }
        member
            .and_then(|member| member.credential.as_deref())
            .or_else(|| offer.and_then(|offer| offer.credential.as_deref()))
            .map_or(Holder::Unnamed, Holder::Credential)
    }

    /// Whether `holder` refuses an exchange that brings `credential`: another one holds the name.
    fn refuses(holder: Holder<'_>, credential: Option<&str>) -> bool {
        match (holder, credential) {
            (Holder::Credential(held), Some(credential)) => held != credential,
            (Holder::Credential(_), None) | (Holder::Nobody | Holder::Unnamed, _) => false,
        }
    }

    /// How a join is to be answered, decided before anything is written.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub(crate) enum JoinJudged {
        /// By the offer that stands, as it stands.
        Again(Offered),
        /// By a new offer, kept with this credential.
        Offer { credential: Option<String> },
        /// By a refusal: another credential holds the name.
        Held,
    }

    /// Judge `join` at `now_ms` over the member `held` and the offer `offered` of its name
    /// (standing or not).
    pub(crate) fn join(
        held: Option<&Member>,
        offered: Option<&Offer>,
        join: &Join<'_>,
        now_ms: u64,
    ) -> JoinJudged {
        let holder = holder(held, offered, now_ms);
        if refuses(holder, join.credential) {
            return JoinJudged::Held;
        }
        let kept = match holder {
            Holder::Credential(credential) => Some(credential),
            Holder::Nobody | Holder::Unnamed => join.credential,
        };
        // It stands, and it answers a join of the same nonce that said the same. One that stands
        // under no credential is made again for a join that brings one, so that it is held.
        let again = offered.filter(|offer| {
            offer.nonce == join.nonce
                && offer.joining == join.joining
                && offer.credential.as_deref() == kept
                && stands(offer.expires_ms, now_ms)
        });
        match again {
            Some(offer) => JoinJudged::Again(Offered {
                incarnation: offer.incarnation,
                expires_ms: offer.expires_ms,
            }),
            None => JoinJudged::Offer {
                credential: kept.map(str::to_string),
            },
        }
    }

    /// What an exchange is to write, decided before anything is written.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub(crate) enum Judged {
        /// The member stands under the incarnation: write it as `member`.
        Renew { member: Member },
        /// The offer is confirmed: `member` takes the member's place and the offer is taken.
        Confirm { member: Member, ended: Option<u64> },
        /// Nothing is written.
        Refuse(Admission),
    }

    impl Judged {
        /// What the exchange is answered, a confirmation once the outbox of the member before it
        /// ended with `undelivered` envelopes still in it.
        pub(crate) fn admission(&self, undelivered: &[Expired]) -> Admission {
            match self {
                Judged::Renew { member } => Admission::Current { mark: member.mark },
                Judged::Confirm { member, ended } => Admission::Confirmed {
                    mark: member.mark,
                    ended: *ended,
                    undelivered: u64::try_from(undelivered.len()).unwrap_or(u64::MAX),
                },
                Judged::Refuse(admission) => *admission,
            }
        }
    }

    /// Judge `exchange` at `now_ms`, over the member `held` and the offer `offered` of its name
    /// (standing or not), with `others` the members of other names that stand at `now_ms`.
    pub(crate) fn admit(
        held: Option<&Member>,
        offered: Option<&Offer>,
        others: u64,
        exchange: &Exchange<'_>,
        terms: Terms,
        now_ms: u64,
    ) -> Judged {
        if refuses(holder(held, offered, now_ms), exchange.credential) {
            return Judged::Refuse(Admission::Held);
        }
        let credential = |held: Option<&str>| held.or(exchange.credential).map(str::to_string);
        // A number a store keeps is at most the largest signed 64-bit one, as a moment is: no
        // instance numbers that many requests in one incarnation, and no lease is that long.
        let mark = exchange.mark.min(crate::LATEST_MOMENT);
        let lease_ms = terms.lease_ms.min(crate::LATEST_MOMENT);
        let standing = held.filter(|member| member_stands(member, now_ms));
        let fenced = Judged::Refuse(Admission::Fenced {
            current: standing.map(|member| member.incarnation),
        });
        if let Some(member) = standing.filter(|member| member.incarnation == exchange.incarnation) {
            if terms.proof_required && member.delegation.is_none() {
                return fenced;
            }
            let lease = if member.kept {
                terms.lease_ms
            } else {
                terms.provisional_ms
            };
            // ADR 0116, D1: an exchange under an incarnation changes neither whom it acts for nor
            // until when, whatever proof it carries.
            return Judged::Renew {
                member: Member {
                    mark: member.mark.max(mark),
                    expires_ms: rules::expiry(now_ms, lease),
                    lease_ms,
                    credential: credential(member.credential.as_deref()),
                    ..member.clone()
                },
            };
        }
        let Some(offer) = offered.filter(|offer| {
            offer.incarnation == exchange.incarnation
                && stands(offer.expires_ms, now_ms)
                && (offer.joining.awaits_a_proof() || !terms.proof_required)
        }) else {
            return fenced;
        };
        // ADR 0116, D2: an offer made for a proof is confirmed by the exchange that carries one,
        // and by no other, so that an incarnation never acts for nobody before its person.
        if offer.joining.awaits_a_proof() && exchange.delegation.is_none() {
            return Judged::Refuse(Admission::Unproved);
        }
        if others >= terms.max_members {
            return Judged::Refuse(Admission::Full);
        }
        Judged::Confirm {
            member: Member {
                incarnation: exchange.incarnation,
                mark: mark.max(1),
                expires_ms: rules::expiry(now_ms, terms.provisional_ms),
                kept: false,
                lease_ms,
                delegation: exchange.delegation.map(kept_delegation),
                credential: credential(offer.credential.as_deref()),
            },
            ended: held.map(|member| member.incarnation),
        }
    }

    /// What counting one more proof for an offer writes.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub(crate) enum OfferJudged {
        /// The count, and what the offer says of the proof that is judged.
        Count {
            number: u32,
            offered_ms: u64,
            fresh: bool,
        },
        /// The offer is ended: as many were judged for it as may be.
        End,
        /// Nothing.
        Nothing,
    }

    impl OfferJudged {
        pub(crate) fn judging(self) -> Judging {
            match self {
                Self::Count {
                    number,
                    offered_ms,
                    fresh,
                } => Judging::Counted {
                    number,
                    offered_ms,
                    fresh,
                },
                Self::End | Self::Nothing => Judging::Nothing,
            }
        }
    }

    /// Judge one more proof for the offer `incarnation`, of at most `most`, at `now_ms`, over the
    /// offer `offered` of the name (standing or not).
    pub(crate) fn one_more_proof(
        offered: Option<&Offer>,
        incarnation: u64,
        most: u32,
        now_ms: u64,
    ) -> OfferJudged {
        match offered.filter(|offer| {
            offer.incarnation == incarnation
                && offer.joining.awaits_a_proof()
                && stands(offer.expires_ms, now_ms)
        }) {
            Some(offer) if offer.judged < most => OfferJudged::Count {
                number: offer.judged + 1,
                offered_ms: offer.offered_ms,
                fresh: offer.joining == Joining::FreshProof,
            },
            Some(_) => OfferJudged::End,
            None => OfferJudged::Nothing,
        }
    }

    /// `delegation` as a store keeps it: no moment of it later than the latest a store holds.
    fn kept_delegation(delegation: &Delegation) -> Delegation {
        Delegation {
            person: Person {
                proved_ms: moment(delegation.person.proved_ms),
                ..delegation.person.clone()
            },
            until_ms: moment(delegation.until_ms),
            sealed: delegation.sealed.clone(),
            tag: delegation.tag,
        }
    }

    /// Whether a write made under `incarnation` may keep anything, over the member `held` of the
    /// name it gives, at the write's moment `now_ms`: only while the member stands under it, its
    /// lease and its delegation's `until` both read against that moment.
    pub(crate) fn admit_under(
        held: Option<&Member>,
        incarnation: u64,
        now_ms: u64,
    ) -> Result<(), Conflict> {
        let current = held
            .filter(|member| member_stands(member, now_ms))
            .map(|member| member.incarnation);
        if current == Some(incarnation) {
            Ok(())
        } else {
            Err(Conflict::Incarnation {
                presented: incarnation,
                current,
            })
        }
    }

    /// Whether the outbox of a client the store holds as `held` takes an envelope written for the
    /// incarnation `under` ([`crate::Append::under`]) and addressed to `addressed`
    /// ([`crate::Append::addressed`]): the client is a member under that incarnation, or the envelope
    /// is for one that is no member; and the one it was addressed to stands behind the member. An
    /// envelope that names no incarnation is held to its addressee all the same. A member whose lease or
    /// delegation ran out and that no sweep removed yet still takes it: its outbox is the ended
    /// incarnation's own, and the write that removes the member lets go of all of it.
    pub(crate) fn receives(
        held: Option<&Member>,
        under: Option<u64>,
        addressed: Addressee,
    ) -> bool {
        let of_the_incarnation =
            under.is_none_or(|under| held.is_some_and(|member| member.incarnation == under));
        of_the_incarnation && addressed.reaches(held.and_then(Member::behind))
    }

    /// `member` once a write at `now_ms` kept a run made under it: kept, and leased for its
    /// `lease_ms` from the write, unless it already stands longer. Its delegation is not moved.
    pub(crate) fn kept(member: &Member, now_ms: u64) -> Member {
        Member {
            kept: true,
            expires_ms: member
                .expires_ms
                .max(rules::expiry(now_ms, member.lease_ms)),
            ..member.clone()
        }
    }

    /// The member `held` of the name `name` once `revocation` ended it, or `None` where the
    /// revocation names another or one ended it before. Its lease and the delegation it holds end
    /// before any moment, so it stands at none, whatever a clock is set to, and the sweep of what
    /// ran out finds it first. No exchange and no renewal moves either again, since each asks a
    /// member that stands.
    pub(crate) fn revoke(revocation: &Revocation<'_>, name: &str, held: &Member) -> Option<Member> {
        (revokes(revocation, name, held) && !held.revoked()).then(|| revoked(held))
    }

    /// `member`, whoever it acts for or nobody, as a revocation leaves it.
    pub(crate) fn revoked(member: &Member) -> Member {
        Member {
            expires_ms: 0,
            delegation: member.delegation.as_ref().map(|delegation| Delegation {
                until_ms: 0,
                ..delegation.clone()
            }),
            ..member.clone()
        }
    }

    /// The member `held` once the value its person was proved under was replaced ([`crate::settled`]):
    /// ended as a revocation ends one, or `None` where it acts for nobody or one ended it before.
    pub(crate) fn proved_under_another(held: &Member) -> Option<Member> {
        (held.delegation.is_some() && !held.revoked()).then(|| revoked(held))
    }

    /// The member `held` once the store keeps its first secret for addresses
    /// ([`super::MembershipStore::keep_address_secret`]): ended as a revocation ends one, or `None`
    /// where one ended it before.
    pub(crate) fn addressed_before(held: &Member) -> Option<Member> {
        (!held.revoked()).then(|| revoked(held))
    }

    /// What a renewal of the delegation of `incarnation` for `person` until `until_ms`, at
    /// `now_ms`, makes of the member `held`: how it is answered, and the member to write when it
    /// renews.
    pub(crate) fn renew(
        held: Option<&Member>,
        incarnation: u64,
        person: PersonKey<'_>,
        until_ms: u64,
        now_ms: u64,
    ) -> (Renewal, Option<Member>) {
        let standing = held.filter(|member| member_stands(member, now_ms));
        let Some(member) = standing.filter(|member| member.incarnation == incarnation) else {
            return (
                Renewal::Fenced {
                    current: standing.map(|member| member.incarnation),
                },
                None,
            );
        };
        match &member.delegation {
            Some(delegation) if delegation.person.key() == person => {
                let until_ms = delegation.until_ms.max(moment(until_ms));
                let renewed = Member {
                    delegation: Some(Delegation {
                        until_ms,
                        ..delegation.clone()
                    }),
                    ..member.clone()
                };
                (Renewal::Renewed { until_ms }, Some(renewed))
            }
            _ => (Renewal::Refused, None),
        }
    }

    /// Whether `revocation` names the member `held` of the name `name`.
    pub(crate) fn revokes(revocation: &Revocation<'_>, name: &str, held: &Member) -> bool {
        match *revocation {
            Revocation::Person(person) => held
                .delegation
                .as_ref()
                .is_some_and(|delegation| delegation.person.key() == person),
            Revocation::Instance(member) => member == name,
            Revocation::Incarnation {
                member,
                incarnation,
            } => member == name && held.incarnation == incarnation,
        }
    }

    /// Whether `revocation` withdraws the offer `held` of the name `name`: only one that names
    /// its incarnation does.
    pub(crate) fn withdraws(revocation: &Revocation<'_>, name: &str, held: &Offer) -> bool {
        match *revocation {
            Revocation::Person(_) | Revocation::Instance(_) => false,
            Revocation::Incarnation {
                member,
                incarnation,
            } => member == name && held.incarnation == incarnation,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::judge::{
        admit, admit_under, join, kept, one_more_proof, receives, renew, revoke, revoked, revokes,
        withdraws, JoinJudged, Judged, OfferJudged,
    };
    use super::*;
    use crate::outbox::OutboxEntry;
    use crate::Conflict;

    const TERMS: Terms = Terms {
        lease_ms: 1_000,
        provisional_ms: 100,
        max_members: 2,
        proof_required: false,
    };

    fn member(incarnation: u64, expires_ms: u64) -> Member {
        Member {
            incarnation,
            mark: 3,
            expires_ms,
            kept: false,
            lease_ms: TERMS.lease_ms,
            delegation: None,
            credential: None,
        }
    }

    fn offer(incarnation: u64, expires_ms: u64) -> Offer {
        Offer {
            incarnation,
            nonce: "n1".to_string(),
            expires_ms,
            offered_ms: 40,
            joining: Joining::Exchange,
            credential: None,
            judged: 0,
        }
    }

    /// An exchange that names `incarnation` with the mark `mark` and carries no proof.
    fn exchange(incarnation: u64, mark: u64) -> Exchange<'static> {
        Exchange {
            incarnation,
            mark,
            credential: None,
            delegation: None,
        }
    }

    /// The entry `number` an outbox still owed as the write that ended it let it go.
    fn owed(number: u64) -> Expired {
        Expired {
            client: "phone/a1".to_string(),
            entry: OutboxEntry {
                number,
                at_ms: 0,
                sender: None,
                envelope: Vec::new(),
            },
        }
    }

    /// The delegation to the person `subject` of one issuer, proved at 10, until `until_ms`.
    fn delegation(subject: &str, until_ms: u64) -> Delegation {
        Delegation {
            person: Person {
                issuer: "https://id.example".to_string(),
                subject: subject.to_string(),
                proved_ms: 10,
                method: "pwd".to_string(),
            },
            until_ms,
            sealed: Vec::new(),
            tag: None,
        }
    }

    /// docs/formal/OpenInstances.tla, `SEdge`: the member's own incarnation renews it and raises
    /// its mark, and never lowers it. Red if the mark is taken as given, or the lease is not
    /// renewed from the exchange.
    #[test]
    fn the_members_own_incarnation_renews_it_and_raises_its_mark() {
        let held = member(7, 500);
        let judged = admit(Some(&held), None, 0, &exchange(7, 9), TERMS, 400);
        assert_eq!(judged.admission(&[]), Admission::Current { mark: 9 });
        assert!(matches!(judged, Judged::Renew { member } if member.expires_ms == 500));
        let lower = admit(Some(&held), None, 0, &exchange(7, 1), TERMS, 400);
        assert_eq!(lower.admission(&[]), Admission::Current { mark: 3 });
        let kept_one = Member { kept: true, ..held };
        assert!(matches!(
            admit(Some(&kept_one), None, 0, &exchange(7, 1), TERMS, 400),
            Judged::Renew { member } if member.expires_ms == 1_400
        ));
    }

    /// The handshake: an offer is confirmed by the exchange that names it, which ends the
    /// incarnation before it; a join alone changes no member. Red if a confirmation keeps the
    /// earlier member, or takes a mark below 1.
    #[test]
    fn an_exchange_that_names_the_offer_confirms_it_and_ends_the_member_before() {
        let held = member(7, 500);
        let offered = offer(9, 450);
        let judged = admit(Some(&held), Some(&offered), 0, &exchange(9, 0), TERMS, 400);
        assert_eq!(
            judged.admission(&[owed(1), owed(2)]),
            Admission::Confirmed {
                mark: 1,
                ended: Some(7),
                undelivered: 2,
            }
        );
        let Judged::Confirm { member, .. } = judged else {
            panic!("a confirmation");
        };
        assert_eq!(member.incarnation, 9);
        assert_eq!(
            member.expires_ms, 500,
            "provisional until a session keeps it"
        );
        assert!(!member.kept);
        assert_eq!(member.delegation, None, "no proof binds nobody's person");
    }

    /// The fence: an incarnation neither the member's nor a standing offer's takes nothing in,
    /// and one that ran out is held no more. Red if a run-out member or offer is taken.
    #[test]
    fn what_the_store_does_not_hold_is_fenced() {
        let held = member(7, 500);
        assert_eq!(
            admit(Some(&held), None, 0, &exchange(6, 1), TERMS, 400).admission(&[]),
            Admission::Fenced { current: Some(7) }
        );
        assert_eq!(
            admit(Some(&held), None, 0, &exchange(7, 1), TERMS, 500).admission(&[]),
            Admission::Fenced { current: None },
            "a lease runs out at its moment"
        );
        assert_eq!(
            admit(None, Some(&offer(9, 450)), 0, &exchange(9, 1), TERMS, 450).admission(&[]),
            Admission::Fenced { current: None },
            "an offer runs out at its moment"
        );
    }

    /// The bound: a new member is not taken while as many others stand; one whose own name
    /// stands is not counted against itself. Red if the bound is not read.
    #[test]
    fn no_member_is_taken_past_the_bound() {
        assert_eq!(
            admit(None, Some(&offer(9, 450)), 2, &exchange(9, 1), TERMS, 400).admission(&[]),
            Admission::Full
        );
        assert!(matches!(
            admit(None, Some(&offer(9, 450)), 1, &exchange(9, 1), TERMS, 400),
            Judged::Confirm { .. }
        ));
    }

    /// A join repeated while its offer stands is offered it again, and no other join is.
    #[test]
    fn a_join_is_offered_again_only_for_its_nonce_while_the_offer_stands() {
        let offered = offer(9, 450);
        let repeated = |offered, nonce, joining, now_ms| {
            let again = Join {
                nonce,
                joining,
                credential: None,
            };
            matches!(
                join(None, offered, &again, now_ms),
                JoinJudged::Again(Offered { incarnation: 9, .. })
            )
        };
        assert!(repeated(Some(&offered), "n1", Joining::Exchange, 449));
        assert!(!repeated(Some(&offered), "n2", Joining::Exchange, 449));
        assert!(!repeated(Some(&offered), "n1", Joining::Exchange, 450));
        assert!(!repeated(None, "n1", Joining::Exchange, 0));
        assert!(
            !repeated(Some(&offered), "n1", Joining::Proof, 449),
            "a join that says a proof follows is another join"
        );
        assert!(
            !repeated(
                Some(&Offer {
                    joining: Joining::Proof,
                    ..offer(9, 450)
                }),
                "n1",
                Joining::FreshProof,
                449
            ),
            "so is one that says a new authentication does"
        );
    }

    /// A join that brings `credential`, of another nonce than [`offer`]'s.
    fn joining(credential: Option<&str>) -> Join<'_> {
        Join {
            nonce: "n2",
            joining: Joining::Exchange,
            credential,
        }
    }

    /// While an offer or a member stands, its credential holds the name against every other, and an
    /// exchange that brings none is judged as if none were asked. Red if a join or an exchange is
    /// answered whatever it brings, or a name is held by what ran out.
    #[test]
    fn a_name_is_held_by_the_credential_of_what_stands_under_it() {
        let held = Member {
            credential: Some("key-a".to_string()),
            ..member(7, 500)
        };
        let offered = Offer {
            credential: Some("key-a".to_string()),
            ..offer(9, 450)
        };
        let brings = |incarnation, credential| Exchange {
            credential,
            ..exchange(incarnation, 1)
        };
        for (member, offer, until) in [
            (Some(&held), None, 500),
            (None, Some(&offered), 450),
            (Some(&held), Some(&offered), 500),
        ] {
            assert_eq!(
                join(member, offer, &joining(Some("key-b")), until - 1),
                JoinJudged::Held
            );
            for incarnation in [7, 9, 11] {
                let other = brings(incarnation, Some("key-b"));
                assert_eq!(
                    admit(member, offer, 0, &other, TERMS, until - 1).admission(&[]),
                    Admission::Held,
                    "whatever incarnation it names"
                );
            }
            for credential in [Some("key-a"), None] {
                assert_eq!(
                    join(member, offer, &joining(credential), until - 1),
                    JoinJudged::Offer {
                        credential: Some("key-a".to_string())
                    },
                    "an offer is held by what held the name before it"
                );
            }
            assert_eq!(
                join(member, offer, &joining(Some("key-b")), until),
                JoinJudged::Offer {
                    credential: Some("key-b".to_string())
                },
                "what ran out holds nothing"
            );
        }
        assert!(matches!(
            admit(Some(&held), None, 0, &brings(7, None), TERMS, 400),
            Judged::Renew { member } if member.credential.as_deref() == Some("key-a")
        ));
    }

    /// A member is held by the credential its exchange brought, or by its offer's; one held by none
    /// takes the first an exchange of it brings, and keeps it. Red if the credential is left out of
    /// what is written.
    #[test]
    fn a_member_is_held_by_the_credential_that_confirmed_or_renewed_it() {
        let brings = |incarnation, credential| Exchange {
            credential,
            ..exchange(incarnation, 1)
        };
        let of_the_offer = Offer {
            credential: Some("key-a".to_string()),
            ..offer(9, 450)
        };
        for (offered, brought) in [
            (&of_the_offer, None),
            (&of_the_offer, Some("key-a")),
            (&offer(9, 450), Some("key-a")),
        ] {
            assert!(matches!(
                admit(None, Some(offered), 0, &brings(9, brought), TERMS, 400),
                Judged::Confirm { member, .. } if member.credential.as_deref() == Some("key-a")
            ));
        }
        let Judged::Renew { member: renewed } = admit(
            Some(&member(7, 500)),
            None,
            0,
            &brings(7, Some("key-a")),
            TERMS,
            400,
        ) else {
            panic!("a member held by no credential is renewed by any");
        };
        assert_eq!(renewed.credential.as_deref(), Some("key-a"));
        assert_eq!(
            admit(
                Some(&renewed),
                None,
                0,
                &brings(7, Some("key-b")),
                TERMS,
                400
            )
            .admission(&[]),
            Admission::Held
        );
        assert_eq!(
            Membership {
                member: Some(member(7, 500)),
                offer: None
            }
            .holder(400),
            Holder::Unnamed
        );
        assert_eq!(Membership::default().holder(400), Holder::Nobody);
    }

    /// The condition of the write: kept only under the incarnation the member stands under at
    /// the write's moment, and a kept member is leased from it. Red if a member that ran out, or
    /// one of another incarnation, admits the write.
    #[test]
    fn a_write_is_kept_only_under_a_standing_incarnation() {
        let held = member(7, 500);
        assert_eq!(admit_under(Some(&held), 7, 499), Ok(()));
        assert_eq!(
            admit_under(Some(&held), 7, 500),
            Err(Conflict::Incarnation {
                presented: 7,
                current: None
            })
        );
        assert_eq!(
            admit_under(Some(&held), 6, 10),
            Err(Conflict::Incarnation {
                presented: 6,
                current: Some(7)
            })
        );
        assert_eq!(
            admit_under(None, 6, 10),
            Err(Conflict::Incarnation {
                presented: 6,
                current: None
            })
        );
        let renewed = kept(&held, 450);
        assert!(renewed.kept);
        assert_eq!(renewed.expires_ms, 1_450);
    }

    /// ADR 0116, D2: the exchange that confirms an offer and carries a proof binds its person,
    /// with its `until`, to the incarnation it confirms. Red if the delegation is not kept.
    #[test]
    fn a_confirmation_binds_the_person_its_proof_names() {
        let bound = delegation("alice", 5_000);
        let judged = admit(
            None,
            Some(&offer(9, 450)),
            0,
            &Exchange {
                incarnation: 9,
                mark: 1,
                credential: None,
                delegation: Some(&bound),
            },
            TERMS,
            400,
        );
        let Judged::Confirm { member, .. } = judged else {
            panic!("a confirmation");
        };
        assert_eq!(member.delegation, Some(bound));
    }

    /// ADR 0116, D1 (docs/formal/Principals.tla, `OnePerson`): an exchange under an incarnation
    /// changes neither the person it acts for nor its `until`, nor binds one to an incarnation that
    /// acts for nobody. Red if a later exchange's delegation is written.
    #[test]
    fn an_exchange_under_an_incarnation_changes_whom_it_acts_for_in_nothing() {
        let alice = Member {
            delegation: Some(delegation("alice", 5_000)),
            ..member(7, 500)
        };
        let bob = delegation("bob", 9_000);
        let carrying = Exchange {
            incarnation: 7,
            mark: 4,
            credential: None,
            delegation: Some(&bob),
        };
        let Judged::Renew { member: renewed } = admit(Some(&alice), None, 0, &carrying, TERMS, 400)
        else {
            panic!("a renewal of the lease");
        };
        assert_eq!(renewed.delegation, alice.delegation);
        let Judged::Renew { member: nobody } =
            admit(Some(&member(7, 500)), None, 0, &carrying, TERMS, 400)
        else {
            panic!("a renewal of the lease");
        };
        assert_eq!(
            nobody.delegation, None,
            "nobody's incarnation stays nobody's"
        );
    }

    /// ADR 0116, D6 (docs/formal/Principals.tla, `NothingAfterEnd`): a member stands no longer
    /// than its delegation's `until`, however long its lease: no exchange is taken in and no write
    /// made under it is kept from that moment. Red if `until` is not read against the write's own
    /// moment.
    #[test]
    fn a_member_ends_at_its_delegations_until() {
        let held = Member {
            delegation: Some(delegation("alice", 450)),
            ..member(7, 500)
        };
        assert_eq!(held.ends_ms(), 450);
        assert_eq!(admit_under(Some(&held), 7, 449), Ok(()));
        assert_eq!(
            admit_under(Some(&held), 7, 450),
            Err(Conflict::Incarnation {
                presented: 7,
                current: None
            })
        );
        assert_eq!(
            admit(Some(&held), None, 0, &exchange(7, 1), TERMS, 450).admission(&[]),
            Admission::Fenced { current: None }
        );
        assert_eq!(
            kept(&held, 449).ends_ms(),
            450,
            "a kept run extends the lease and not the delegation"
        );
    }

    /// ADR 0116, D6; ADR 0238, step 8: a member a revocation ended stands at no moment, the first one
    /// a clock could read among them, whoever it acts for or nobody, and no renewal of its person
    /// makes it stand again; a revocation that names it again ends nothing more. Red if its end is
    /// the moment of the write, which a clock set back would undo, or if only a delegation is
    /// ended, which leaves a member that acts for nobody standing.
    #[test]
    fn a_revoked_member_stands_at_no_moment() {
        let held = Member {
            delegation: Some(delegation("alice", 5_000)),
            ..member(7, 500)
        };
        let ended = revoked(&held);
        assert_eq!(ended.ends_ms(), 0);
        assert_eq!(
            admit_under(Some(&ended), 7, 0),
            Err(Conflict::Incarnation {
                presented: 7,
                current: None
            })
        );
        let alice = delegation("alice", 0).person;
        let (renewal, written) = renew(Some(&ended), 7, alice.key(), 9_000, 0);
        assert_eq!(renewal, Renewal::Fenced { current: None });
        assert_eq!(written, None);
        let named = Revocation::Instance("phone/a1");
        assert_eq!(revoke(&named, "phone/a1", &held), Some(ended.clone()));
        assert_eq!(revoke(&named, "phone/a1", &ended), None);
        assert_eq!(revoke(&named, "phone/b2", &held), None);
        assert_eq!(
            Member {
                expires_ms: held.expires_ms,
                delegation: held.delegation.clone(),
                ..ended
            },
            held,
            "nothing else of the member is moved"
        );

        let nobodys = member(7, 500);
        assert!(!nobodys.revoked());
        assert!(revoked(&nobodys).revoked());
        assert!(admit_under(Some(&revoked(&nobodys)), 7, 0).is_err());
    }

    /// ADR 0116, D6: a renewal moves `until` alone, never back, and only for the person the
    /// incarnation acts for; one of another person, of nobody's incarnation or of an incarnation
    /// that ended renews nothing. Red if a renewal moves the proof's moment, or is taken for
    /// another person.
    #[test]
    fn a_renewal_moves_until_alone_for_the_same_person() {
        let held = Member {
            delegation: Some(delegation("alice", 450)),
            ..member(7, 500)
        };
        let alice = PersonKey {
            issuer: "https://id.example",
            subject: "alice",
        };
        let (renewal, renewed) = renew(Some(&held), 7, alice, 900, 400);
        assert_eq!(renewal, Renewal::Renewed { until_ms: 900 });
        let renewed = renewed.expect("the member to write");
        let kept_delegation = renewed.delegation.expect("still alice's");
        assert_eq!(kept_delegation.until_ms, 900);
        assert_eq!(
            kept_delegation.person.proved_ms, 10,
            "a renewal is not a proof"
        );
        assert_eq!(
            renew(Some(&held), 7, alice, 300, 400).0,
            Renewal::Renewed { until_ms: 450 },
            "a renewal never brings until back"
        );
        let bob = PersonKey {
            issuer: "https://id.example",
            subject: "bob",
        };
        assert_eq!(
            renew(Some(&held), 7, bob, 900, 400),
            (Renewal::Refused, None)
        );
        let other_issuer = PersonKey {
            issuer: "https://other.example",
            subject: "alice",
        };
        assert_eq!(
            renew(Some(&held), 7, other_issuer, 900, 400).0,
            Renewal::Refused,
            "a subject is a person only within its issuer"
        );
        assert_eq!(
            renew(Some(&member(7, 500)), 7, alice, 900, 400).0,
            Renewal::Refused
        );
        assert_eq!(
            renew(Some(&held), 6, alice, 900, 400).0,
            Renewal::Fenced { current: Some(7) }
        );
        assert_eq!(
            renew(Some(&held), 7, alice, 900, 450).0,
            Renewal::Fenced { current: None },
            "an ended delegation is not renewed"
        );
    }

    /// ADR 0116, D6: a revocation names a person, an instance or one incarnation of it. Red if a
    /// person's revocation ends a member that acts for nobody or for another, or if an offer is
    /// withdrawn by what does not name its incarnation.
    #[test]
    fn a_revocation_names_its_person_its_instance_or_its_incarnation() {
        let alice = PersonKey {
            issuer: "https://id.example",
            subject: "alice",
        };
        let hers = Member {
            delegation: Some(delegation("alice", 900)),
            ..member(7, 500)
        };
        let his = Member {
            delegation: Some(delegation("bob", 900)),
            ..member(8, 500)
        };
        let named = |incarnation: u64| Revocation::Incarnation {
            member: "a",
            incarnation,
        };
        let waiting = offer(7, 500);
        assert!(withdraws(&named(7), "a", &waiting));
        assert!(!withdraws(&named(6), "a", &waiting));
        assert!(!withdraws(&named(7), "b", &waiting));
        assert!(!withdraws(&Revocation::Instance("a"), "a", &waiting));
        assert!(!withdraws(&Revocation::Person(alice), "a", &waiting));
        assert!(revokes(&Revocation::Person(alice), "a", &hers));
        assert!(!revokes(&Revocation::Person(alice), "b", &his));
        assert!(!revokes(&Revocation::Person(alice), "c", &member(9, 500)));
        assert!(revokes(&Revocation::Instance("a"), "a", &hers));
        assert!(!revokes(&Revocation::Instance("a"), "b", &his));
        assert!(revokes(
            &Revocation::Incarnation {
                member: "a",
                incarnation: 7
            },
            "a",
            &hers
        ));
        assert!(!revokes(
            &Revocation::Incarnation {
                member: "a",
                incarnation: 6
            },
            "a",
            &hers
        ));
    }

    /// ADR 0116, the amendment of 2026-12-27: an offer that waits for a proof is judged by as many
    /// as may be and ends at the next one; an offer that waits for none, one that ran out, and one
    /// of another incarnation count nothing.
    #[test]
    fn an_offer_is_judged_by_a_bounded_number_of_proofs() {
        let waiting = |judged| Offer {
            joining: Joining::Proof,
            judged,
            ..offer(9, 450)
        };
        let counted = |number, fresh| OfferJudged::Count {
            number,
            offered_ms: 40,
            fresh,
        };
        let at = |offer: &Offer, incarnation, now_ms| {
            one_more_proof(Some(offer), incarnation, 2, now_ms)
        };
        assert_eq!(at(&waiting(0), 9, 449), counted(1, false));
        assert_eq!(at(&waiting(1), 9, 449), counted(2, false));
        let fresh = Offer {
            joining: Joining::FreshProof,
            ..waiting(0)
        };
        assert_eq!(at(&fresh, 9, 449), counted(1, true));
        assert_eq!(at(&waiting(2), 9, 449), OfferJudged::End);
        assert_eq!(at(&waiting(0), 9, 450), OfferJudged::Nothing, "it ran out");
        assert_eq!(at(&waiting(2), 8, 449), OfferJudged::Nothing, "another's");
        assert_eq!(at(&offer(9, 450), 9, 449), OfferJudged::Nothing);
        assert_eq!(one_more_proof(None, 9, 2, 449), OfferJudged::Nothing);
    }

    /// ADR 0116, D2: an offer made for a proof is confirmed only by the exchange that carries
    /// one, and stands meanwhile; one made for an exchange is confirmed by any. Red if an exchange
    /// without a proof confirms an offer that waits for one, and the incarnation acts for nobody
    /// before its person.
    #[test]
    fn an_offer_that_waits_for_a_proof_is_confirmed_by_one_alone() {
        let waiting = Offer {
            joining: Joining::Proof,
            ..offer(9, 450)
        };
        for joining in [Joining::Proof, Joining::FreshProof] {
            let offered = Offer {
                joining,
                ..waiting.clone()
            };
            assert_eq!(
                admit(None, Some(&offered), 0, &exchange(9, 1), TERMS, 400).admission(&[]),
                Admission::Unproved
            );
        }
        let bound = delegation("alice", 5_000);
        let proved = Exchange {
            incarnation: 9,
            mark: 1,
            credential: None,
            delegation: Some(&bound),
        };
        assert!(matches!(
            admit(None, Some(&waiting), 0, &proved, TERMS, 400),
            Judged::Confirm { member, .. } if member.delegation == Some(bound.clone())
        ));
        assert_eq!(
            admit(None, Some(&waiting), 0, &proved, TERMS, 450).admission(&[]),
            Admission::Fenced { current: None },
            "it waits no longer than it was offered for"
        );
        assert!(matches!(
            admit(None, Some(&offer(9, 450)), 0, &proved, TERMS, 400),
            Judged::Confirm { .. }
        ));
    }

    /// ADR 0116, the amendment of 2026-12-28: an outbox takes an envelope only for the one it was
    /// addressed to, whichever incarnation it names or none. Red if a tag is not compared, if nobody
    /// counts as somebody, or if an address that says nobody reaches whoever is there.
    #[test]
    fn an_envelope_is_received_by_the_one_it_was_addressed_to_alone() {
        let alice = PersonTag([1; PersonTag::BYTES]);
        let bob = PersonTag([2; PersonTag::BYTES]);
        let standing_for = |tag| Member {
            delegation: Some(Delegation {
                tag,
                ..delegation("alice", 500)
            }),
            ..member(7, 500)
        };
        let nobodys = member(7, 500);
        let hers = standing_for(Some(alice));
        let untold = standing_for(None);
        let person = |tag| Addressee::Behind(Behind::Person(tag));
        let nobody = Addressee::Behind(Behind::Nobody);
        for under in [Some(7), None] {
            for (held, addressed, taken) in [
                (Some(&hers), person(alice), true),
                (Some(&hers), person(bob), false),
                (Some(&hers), nobody, false),
                (Some(&nobodys), nobody, true),
                (Some(&nobodys), person(alice), false),
                (Some(&untold), person(alice), false),
                (Some(&untold), nobody, false),
                (None, nobody, false),
                (None, person(alice), false),
                (Some(&hers), Addressee::Unsaid, false),
                (Some(&nobodys), Addressee::Unsaid, false),
                (Some(&hers), Addressee::Incarnation, true),
            ] {
                assert_eq!(
                    receives(held, under, addressed),
                    taken,
                    "{addressed:?} under {under:?} at {held:?}"
                );
            }
        }
        assert!(
            !receives(Some(&hers), Some(6), person(alice)),
            "an ended incarnation's"
        );
        assert!(
            receives(None, None, Addressee::Incarnation),
            "no member at all"
        );
    }
}
