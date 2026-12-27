// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The members of open machines (ADR 0113, D4) and the person each incarnation acts for (ADR
//! 0116, D1), sealed (ADR 0109, D8; ADR 0116, D7).
//!
//! - A member and its offer are kept under the entry of its name (ADR 0113, D4), the name its
//!   binding gives the pair (machine, instance), so the medium holds no instance's name; a write's
//!   incarnations name it by the same entry (module `sessions`, `Write::under`), and a member
//!   that ran out or was revoked is answered by it ([`MembershipStore::member_entry`]), which a
//!   host matches the members it knows by. The credential its name is held by is the entry of that
//!   credential ([`MembershipStore::credential_entry`]), which a store compares. Its incarnation, its mark, its lease, its delegation's
//!   `until` and the nonce of the join an offer answers (a value the instance drew, which names
//!   no one) are the wrapped store's, which compares them.
//! - The person an incarnation acts for is the record of the payload `[issuer, subject,
//!   proved_ms, method, sealed]`, sealed for [`STORE_MEMBERS`] and the member's entry,
//!   a colon and the incarnation in decimal, so a person moved to another incarnation, or to
//!   another member, does not open. In the wrapped store the person's subject is the entry of the
//!   person's key, by which a revocation or a renewal finds them, its issuer and its method are
//!   empty, and its moment is 0. How an address names the person there is kept as it is given, for
//!   the wrapped store to compare with an envelope's (ADR 0116, the amendment of 2026-12-28): it is
//!   a keyed digest already, under a secret this store seals, and tells who reads the medium no
//!   more than the person's entry does.
//! - The secret such names are made under is the record of its bytes, sealed for
//!   [`STORE_ADDRESS_SECRET`] with an empty entry, as the naming key of a key store is.

use sce_forge_runtime::cbor::{
    read_bytes, read_text, read_uint, write_array_head, write_bytes, write_text, write_uint,
};
use sce_rust_session_store::{
    moment, AddressSecret, Admission, Delegation, Ended, Exchange, Failure, Join, Joined, Judging,
    Member, Membership, MembershipStore, Person, PersonKey, Renewal, Revocation, RevokedMember,
    Settlement, Settling, Terms,
};
use zeroize::Zeroizing;

use super::{decoded, encoded, expect_items, Reseal, Resealed, SealError, Sealed};
use crate::cose::put;

/// The name the persons of a `MembershipStore` are sealed for.
pub const STORE_MEMBERS: &str = "member_delegations";

/// The name the secret for the addresses of a `MembershipStore` is sealed for.
pub const STORE_ADDRESS_SECRET: &str = "address_secret";

/// The entry of the one row that keeps the secret for addresses.
const SECRET_ENTRY: &[u8] = &[];

/// How many members one page of a re-seal pass lists.
const PAGE: usize = 256;

/// The payload of `delegation`'s person and of the bytes kept with it, its moment as a store
/// keeps it.
fn payload(delegation: &Delegation) -> Zeroizing<Vec<u8>> {
    let person = &delegation.person;
    let lengths =
        person.issuer.len() + person.subject.len() + person.method.len() + delegation.sealed.len();
    encoded(lengths + 45, |w| {
        put(write_array_head(w, 5));
        put(write_text(w, &person.issuer));
        put(write_text(w, &person.subject));
        put(write_uint(w, moment(person.proved_ms)));
        put(write_text(w, &person.method));
        put(write_bytes(w, &delegation.sealed));
    })
}

/// The person and the bytes kept with it that a delegation's payload holds.
fn person_of(plaintext: &[u8]) -> Result<(Person, Vec<u8>), SealError> {
    decoded(plaintext, |c| {
        expect_items(c, 5)?;
        let issuer = read_text(c, None)?.to_string();
        let subject = read_text(c, None)?.to_string();
        let proved_ms = read_uint(c)?;
        let method = read_text(c, None)?.to_string();
        let sealed = read_bytes(c, None)?.to_vec();
        Ok((
            Person {
                issuer,
                subject,
                proved_ms,
                method,
            },
            sealed,
        ))
    })
}

/// The entry the delegation of the member kept under `entry` under `incarnation` is sealed for.
fn delegation_entry(entry: &str, incarnation: u64) -> String {
    format!("{entry}:{incarnation}")
}

/// The person whose entry is `entry` ([`Sealed::person_entry`]), as the wrapped store finds them.
pub(super) fn person_named(entry: &str) -> PersonKey<'_> {
    PersonKey {
        issuer: "",
        subject: entry,
    }
}

impl<S> Sealed<S> {
    /// The entry the person of `key` is found by: the entry of the issuer's length in bytes in
    /// decimal, a colon, the issuer and the subject, which the length keeps apart.
    pub(super) fn person_entry(&self, key: PersonKey<'_>) -> String {
        self.digest_of(&format!(
            "{}:{}{}",
            key.issuer.len(),
            key.issuer,
            key.subject
        ))
    }

    /// `delegation` of the member kept under `member` (its entry) under `incarnation`, as the
    /// wrapped store keeps it.
    fn seal_delegation(
        &self,
        member: &str,
        incarnation: u64,
        delegation: &Delegation,
    ) -> Result<Delegation, Failure> {
        let record = self.seal(
            STORE_MEMBERS,
            delegation_entry(member, incarnation).as_bytes(),
            &payload(delegation),
        )?;
        Ok(Delegation {
            person: Person {
                issuer: String::new(),
                subject: self.person_entry(delegation.person.key()),
                proved_ms: 0,
                method: String::new(),
            },
            until_ms: delegation.until_ms,
            sealed: record,
            tag: delegation.tag,
        })
    }

    /// The delegation the wrapped store keeps as `held` for the member kept under `member` (its
    /// entry) under `incarnation`, opened, and refused when its person is not the one the wrapped
    /// store finds it by.
    fn open_delegation(
        &self,
        member: &str,
        incarnation: u64,
        held: &Delegation,
    ) -> Result<Delegation, Failure> {
        let plaintext = self.open(
            STORE_MEMBERS,
            delegation_entry(member, incarnation).as_bytes(),
            &held.sealed,
        )?;
        let (person, sealed) = person_of(&plaintext)?;
        if self.person_entry(person.key()) != held.person.subject {
            return Err(SealError::Refused.into());
        }
        Ok(Delegation {
            person,
            until_ms: held.until_ms,
            sealed,
            tag: held.tag,
        })
    }

    /// `ended`, the members a write of the wrapped store removed, what the outbox of each still owed
    /// opened, named by its client's name.
    fn opened_ended(&self, ended: Vec<Ended>) -> Vec<Ended> {
        ended
            .into_iter()
            .map(|gone| Ended {
                undelivered: gone
                    .undelivered
                    .into_iter()
                    .map(|expired| self.opened_let_go(expired))
                    .collect(),
                ..gone
            })
            .collect()
    }

    /// `member`, as the wrapped store keeps it under the entry `name`, its delegation opened.
    fn opened_member(&self, name: &str, member: Member) -> Result<Member, Failure> {
        let delegation = member
            .delegation
            .as_ref()
            .map(|held| self.open_delegation(name, member.incarnation, held))
            .transpose()?;
        Ok(Member {
            delegation,
            ..member
        })
    }
}

impl<S: MembershipStore> Sealed<S> {
    /// Write every person sealed under a key other than the active one again under the active
    /// one, each by the wrapped store's replacement from the bytes the pass read: one whose member
    /// changed or ended in between is left, and needs no later pass if it ended. One that does
    /// not open is counted and left. The secret for addresses is sealed again with them.
    pub fn reseal_members(&self) -> Result<Resealed, Failure> {
        let mut resealed = Resealed::default();
        let mut after: Option<String> = None;
        loop {
            let page = self.inner.delegated_after(after.as_deref(), PAGE)?;
            let Some(last) = page.last().cloned() else {
                break;
            };
            for name in &page {
                let Some(member) = self.inner.membership(name)?.member else {
                    continue;
                };
                let Some(held) = member.delegation else {
                    continue;
                };
                let entry = delegation_entry(name, member.incarnation);
                match self.reseal_record(STORE_MEMBERS, entry.as_bytes(), &held.sealed)? {
                    Reseal::Current => {}
                    Reseal::Refused => resealed.refused += 1,
                    Reseal::Record(record) => resealed.count(self.inner.reseal_delegation(
                        name,
                        member.incarnation,
                        &held.sealed,
                        &record,
                    )?),
                }
            }
            after = Some(last);
        }
        if let Some(held) = self.inner.address_secret()? {
            match self.reseal_record(STORE_ADDRESS_SECRET, SECRET_ENTRY, &held)? {
                Reseal::Current => {}
                Reseal::Refused => resealed.refused += 1,
                Reseal::Record(record) => {
                    resealed.count(self.inner.reseal_address_secret(&held, &record)?);
                }
            }
        }
        Ok(resealed)
    }
}

impl<S: MembershipStore> MembershipStore for Sealed<S> {
    fn offer_as(
        &self,
        member: &str,
        join: &Join<'_>,
        ttl_ms: u64,
        now_ms: u64,
    ) -> Result<Joined, Failure> {
        let credential = join.credential.map(|credential| self.digest_of(credential));
        let join = Join {
            credential: credential.as_deref(),
            ..*join
        };
        self.inner
            .offer_as(&self.digest_of(member), &join, ttl_ms, now_ms)
    }

    /// The person sealed for the incarnation it would bind, so that it opens for no other; the
    /// wrapped store decides whether it binds it.
    fn admit_as(
        &self,
        member: &str,
        exchange: &Exchange<'_>,
        terms: Terms,
        now_ms: u64,
    ) -> Result<Admission, Failure> {
        let entry = self.digest_of(member);
        let sealed = exchange
            .delegation
            .map(|delegation| self.seal_delegation(&entry, exchange.incarnation, delegation))
            .transpose()?;
        let credential = exchange
            .credential
            .map(|credential| self.digest_of(credential));
        let exchange = Exchange {
            credential: credential.as_deref(),
            delegation: sealed.as_ref(),
            ..*exchange
        };
        self.inner.admit_as(&entry, &exchange, terms, now_ms)
    }

    fn judge_offer(
        &self,
        member: &str,
        incarnation: u64,
        most: u32,
        now_ms: u64,
    ) -> Result<Judging, Failure> {
        self.inner
            .judge_offer(&self.digest_of(member), incarnation, most, now_ms)
    }

    fn membership(&self, member: &str) -> Result<Membership, Failure> {
        let entry = self.digest_of(member);
        let held = self.inner.membership(&entry)?;
        Ok(Membership {
            member: held
                .member
                .map(|kept| self.opened_member(&entry, kept))
                .transpose()?,
            offer: held.offer,
        })
    }

    /// The members the wrapped store removed, each by the entry it kept it under, the wrapped
    /// store's entry of the member's digest ([`Self::member_entry`]), with what its outbox still
    /// owed opened.
    fn end_expired(&self, before_ms: u64, limit: usize) -> Result<Vec<Ended>, Failure> {
        let ended = self.inner.end_expired(before_ms, limit)?;
        Ok(self.opened_ended(ended))
    }

    /// A person's revocation by the entry the wrapped store finds them by, and an instance's or an
    /// incarnation's by the entry of the member's name.
    fn end_revoked(&self, revocation: Revocation<'_>) -> Result<Vec<RevokedMember>, Failure> {
        match revocation {
            Revocation::Person(person) => {
                let entry = self.person_entry(person);
                self.inner
                    .end_revoked(Revocation::Person(person_named(&entry)))
            }
            Revocation::Instance(member) => self
                .inner
                .end_revoked(Revocation::Instance(&self.digest_of(member))),
            Revocation::Incarnation {
                member,
                incarnation,
            } => self.inner.end_revoked(Revocation::Incarnation {
                member: &self.digest_of(member),
                incarnation,
            }),
        }
    }

    fn renew_delegation(
        &self,
        member: &str,
        incarnation: u64,
        person: PersonKey<'_>,
        until_ms: u64,
        now_ms: u64,
    ) -> Result<Renewal, Failure> {
        let entry = self.person_entry(person);
        self.inner.renew_delegation(
            &self.digest_of(member),
            incarnation,
            person_named(&entry),
            until_ms,
            now_ms,
        )
    }

    /// The members that act for a person, by the entries the wrapped store keeps them under.
    fn delegated_after(&self, after: Option<&str>, limit: usize) -> Result<Vec<String>, Failure> {
        self.inner.delegated_after(after, limit)
    }

    /// The person of `member` under `incarnation`, opened and held to `held`, sealed again with
    /// `sealed`.
    fn reseal_delegation(
        &self,
        member: &str,
        incarnation: u64,
        held: &[u8],
        sealed: &[u8],
    ) -> Result<bool, Failure> {
        let entry = self.digest_of(member);
        let member = entry.as_str();
        let Some(kept) = self
            .inner
            .membership(member)?
            .member
            .filter(|kept| kept.incarnation == incarnation)
        else {
            return Ok(false);
        };
        let Some(stored) = kept.delegation else {
            return Ok(false);
        };
        let opened = self.open_delegation(member, incarnation, &stored)?;
        if opened.sealed != held {
            return Ok(false);
        }
        let replacement = self.seal(
            STORE_MEMBERS,
            delegation_entry(member, incarnation).as_bytes(),
            &payload(&Delegation {
                sealed: sealed.to_vec(),
                ..opened
            }),
        )?;
        self.inner
            .reseal_delegation(member, incarnation, &stored.sealed, &replacement)
    }

    fn member_entry(&self, member: &str) -> String {
        self.inner.member_entry(&self.digest_of(member))
    }

    /// The wrapped store's entry of the credential's keyed digest: whose key or secret a name is
    /// held by is read by no one who reads the medium.
    fn credential_entry(&self, credential: &str) -> String {
        self.inner.credential_entry(&self.digest_of(credential))
    }

    /// The values as they are given: each is the deployment's, which names no person, and is said
    /// back to an operator. A machine is named twice, as its sessions are kept and by the entry its
    /// stream of the journal is kept under, since the wrapped store finds each by its own name.
    fn settle(&self, settling: &[Settling<'_>]) -> Result<Settlement, Failure> {
        let entries: Vec<Vec<String>> = settling
            .iter()
            .map(|settling| {
                let entries = settling.machines.iter().map(|name| self.digest_of(name));
                entries.collect()
            })
            .collect();
        let machines: Vec<Vec<&str>> = settling
            .iter()
            .zip(&entries)
            .map(|(settling, entries)| {
                let entries = entries.iter().map(String::as_str);
                settling.machines.iter().copied().chain(entries).collect()
            })
            .collect();
        let settling: Vec<Settling<'_>> = settling
            .iter()
            .zip(&machines)
            .map(|(settling, machines)| Settling {
                machines,
                ..*settling
            })
            .collect();
        self.inner.settle(&settling)
    }

    fn keep_address_secret(&self, drawn: &[u8]) -> Result<AddressSecret, Failure> {
        let record = self.seal(STORE_ADDRESS_SECRET, SECRET_ENTRY, drawn)?;
        let kept = self.inner.keep_address_secret(&record)?;
        Ok(AddressSecret {
            secret: self
                .open(STORE_ADDRESS_SECRET, SECRET_ENTRY, &kept.secret)?
                .to_vec(),
            ended: kept.ended,
        })
    }

    fn address_secret(&self) -> Result<Option<Vec<u8>>, Failure> {
        let Some(record) = self.inner.address_secret()? else {
            return Ok(None);
        };
        let secret = self.open(STORE_ADDRESS_SECRET, SECRET_ENTRY, &record)?;
        Ok(Some(secret.to_vec()))
    }

    /// The secret, opened and held to `held`, `sealed` sealed in its place.
    fn reseal_address_secret(&self, held: &[u8], sealed: &[u8]) -> Result<bool, Failure> {
        let Some(record) = self.inner.address_secret()? else {
            return Ok(false);
        };
        let opened = self.open(STORE_ADDRESS_SECRET, SECRET_ENTRY, &record)?;
        if opened.as_slice() != held {
            return Ok(false);
        }
        let replacement = self.seal(STORE_ADDRESS_SECRET, SECRET_ENTRY, sealed)?;
        self.inner.reseal_address_secret(&record, &replacement)
    }
}
