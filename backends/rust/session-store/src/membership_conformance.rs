// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! What every implementation of [`MembershipStore`] is held to (ADR 0113, D4 to D6; module
//! [`membership`](crate::membership)).
//!
//! The contract is the documentation of [`MembershipStore`] and of [`Write::under`]; these
//! functions are that documentation as histories with the answers a store must give, and the
//! parts of docs/formal/OpenInstances.tla a store keeps, each named by the configuration of the
//! model that takes it out. The two stores of this crate run them
//! (`tests/every_membership_store_keeps_one_contract.rs`), and a store written elsewhere runs the
//! same functions from its own `#[test]`s, as with [`crate::conformance`].
//!
//! * [`a_join_offers_and_the_exchange_that_names_it_confirms`]: a join makes no member; the
//!   exchange that names its offer does, and takes the offer; the next exchange renews it.
//! * [`a_repeated_join_is_offered_the_same_incarnation`] (`without_same_offer`): a join repeated
//!   while its offer stands is offered it again, and a join of another nonce replaces it.
//! * [`a_late_join_puts_no_live_member_out`] (`without_handshake`, `Undisturbed`): a join that
//!   arrives while a member stands changes nothing of it until an exchange names its offer.
//! * [`what_the_store_does_not_hold_is_fenced`] (`without_fence`): an incarnation neither the
//!   member's nor a standing offer's, or one that ran out, takes nothing in.
//! * [`a_mark_only_rises_and_every_handle_reads_it`] (`without_durable_mark`): the low-water mark
//!   is the store's, the larger of the ones given, and outlives the handle that wrote it.
//! * [`a_write_keeps_a_run_only_under_an_incarnation_the_store_holds`] (`without_recheck`, the
//!   condition of the write): a write made under an incarnation that ended, or ran out, keeps
//!   nothing; one that is kept leases its member for `lease_ms`.
//! * [`no_member_is_taken_past_the_bound`] (`without_limit`, `Bounded`, `with_eviction`): a
//!   new member is not taken while the bound stands, none that stands is put out, and one whose
//!   lease ran out does not count.
//! * [`what_ran_out_is_swept_and_told`]: members and offers that ran out are removed, those that
//!   ran out first first, and the members are told.
//! * [`a_removed_members_outbox_ends_in_the_write_that_removes_it`]: a sweep or a revocation lets
//!   go of what the outbox of a member it removes still owes, answered with the member and noted
//!   for the session that sent it, and closes the outbox, a bounded number of envelopes a sweep.
//! * [`an_envelope_is_kept_for_the_incarnation_it_was_written_for_alone`]: an append written for
//!   an incarnation its client no longer stands under is kept nowhere, answered as such and noted
//!   for the session that sent it.
//! * [`an_incarnation_given_up_is_ended_before_it_is_confirmed_too`]: an offer named by its own
//!   incarnation is withdrawn, and what stands or waits beside it is not touched.
//! * [`an_ended_member_is_ended_to_every_handle`]: a member a sweep removed is no member to
//!   any handle, one a revocation ended stands to none, and one that ran out and was not yet
//!   removed is answered with the end it ran out at, which a host checks a session's bindings by
//!   (ADR 0113, D4 and D6, amended 2026-12-09).
//! * [`a_name_is_held_by_its_credential_while_its_offer_or_its_member_stands`]: a join or an
//!   exchange that brings another credential than the one a name was joined with is refused while
//!   an offer or a member of the name stands, to every handle, and taken once neither does.
//! * [`a_batch_judges_each_write_by_its_own_incarnations`]: a batch keeps each write whose
//!   incarnations stand and refuses each other alone.
//!
//! The values of a deployment the store holds its servers to (ADR 0116, the amendment of
//! 2026-12-27; module [`settled`](crate::settled)):
//!
//! * [`a_settled_value_is_changed_by_its_own_before_it_is_used_and_by_name_after`]: the first start
//!   keeps its values, all or none; another value is refused to every handle, and to its own server
//!   once something was made under it, unless it names the one it replaces, which ends whoever acts
//!   for a person and nobody else.
//! * [`a_settled_value_holds_while_a_fact_was_said_under_it`], for a store that keeps a journal: an
//!   entry of a session that is gone is enough to refuse another value.
//! * [`a_number_settled_as_the_most_shrinks_only_where_no_session_is_kept`]: a number that is the
//!   most a session holds grows unsaid, and a smaller one is refused while a session is kept.
//!
//! The person an incarnation acts for (ADR 0116, D1 and D6), held to docs/formal/Principals.tla,
//! each function named by the configuration of that model that takes its part out:
//!
//! * [`an_offer_for_a_proof_is_confirmed_by_one_alone`]: a join that says a proof follows is
//!   offered an incarnation that waits as long as it was given, and only an exchange that carries
//!   a person confirms it.
//! * [`a_member_acts_for_a_person_where_a_proof_is_required`]: where every member acts for a person,
//!   one that acts for nobody stands no more, and an offer that waits for no proof makes none.
//! * [`an_offer_is_judged_by_as_many_proofs_as_may_be`]: every proof judged for an offer is counted
//!   before it is judged, to every handle, and the one past the bound ends the offer.
//! * [`a_confirmation_binds_its_person_to_its_incarnation_alone`] (`without_one_person`,
//!   `without_one_person_kept`): the exchange that confirms binds the person; no later exchange
//!   under the incarnation changes it, and the next incarnation acts for nobody unless its own
//!   confirmation binds someone.
//! * [`a_confirmation_ends_the_outbox_of_the_incarnation_before`]: what an instance was sent under
//!   one incarnation is let go by the write that confirms the next one, noted for the session that
//!   sent it, and never given to the next.
//! * [`a_delegation_ends_its_incarnation_at_until`] (`without_condition`): from its `until`, read
//!   against the write's own moment, a write made under the incarnation keeps nothing, an exchange
//!   is fenced, and a sweep ends it.
//! * [`a_revocation_ends_what_it_names_in_one_write`] (`without_durable_end`): a person's, an
//!   instance's or an incarnation's revocation ends what it names and nothing else, for every
//!   handle, and a write made under what it ended keeps nothing.
//! * [`a_write_that_revokes_a_person_ends_whom_it_names_with_its_state`] (ADR 0238, step 8): a
//!   session's write that revokes a person ends every delegation of theirs for every handle, which
//!   the sweep then tells, and one the store refuses ends none.
//! * [`a_renewal_moves_until_alone_and_only_for_its_person`]: a renewal moves `until`, never
//!   back, and never the moment or method of the proof; one of another person is refused.
//! * [`a_delegations_bytes_are_replaced_only_from_what_they_hold`]: the members that act for a
//!   person are listed a page at a time, and the bytes a sealing store keeps are replaced only
//!   from the ones read.
//!
//! Whom an envelope was addressed to (ADR 0116, the amendment of 2026-12-28), held to
//! docs/formal/PersonAddresses.tla:
//!
//! * [`an_envelope_is_kept_for_the_one_it_was_addressed_to_alone`]: an outbox takes an envelope
//!   only while the one its address named stands behind the member, one that names no incarnation
//!   too, and nobody is somebody to no address.
//! * [`the_first_secret_for_addresses_ends_every_member_and_stays`]: a store keeps the first
//!   secret it is given for the tags of addresses, answers it to every handle, and ends, in the
//!   write that keeps it, every member whose addresses were made before.
//!
//! Each function needs a harness whose store holds nothing when it starts. The clock is the one
//! the functions give; nothing here waits on time. A failed expectation panics, as a test's does.
//!
//! [`Write::under`]: crate::Write::under

use crate::batch::{Batched, Decided};
use crate::journal::{Fact, FactData, Journal};
use crate::membership::{
    AddressSecret, Addressee, Admission, Behind, Delegation, Ended, Exchange, Holder, Join, Joined,
    Joining, Judging, Member, Membership, MembershipStore, Offer, Offered, Person, PersonKey,
    PersonTag, Renewal, Revocation, RevokedMember, Terms, Under,
};
use crate::outbox::{Append, Appended, Expired, OutboxEntry, Write, Written};
use crate::settled::{Changes, Settlement, Settling};
use crate::{AcquireError, Conflict, Lease, SessionStore, WriteError};

/// What gives the functions of this module their store.
pub trait MembershipHarness {
    type Store: MembershipStore;

    /// Another handle on the one store this harness holds: it sees everything every other handle
    /// wrote. For a store in a database, a connection of its own, as a second process would have.
    fn handle(&self) -> Self::Store;
}

/// The terms the functions hold members to: a member is provisional for a second, and leased for
/// ten once a session kept it; two stand at most.
const TERMS: Terms = Terms {
    lease_ms: 10_000,
    provisional_ms: 1_000,
    max_members: 2,
    proof_required: false,
};

/// The names of three instances of one open machine.
const PHONE: &str = "phone/a1";
const OTHER: &str = "phone/b2";
const THIRD: &str = "phone/c3";

/// The incarnation `member` is a member under once a join with `nonce` at `now_ms` and the
/// exchange that names its offer at the same moment confirmed it.
fn joined(store: &impl MembershipStore, member: &str, nonce: &str, now_ms: u64) -> u64 {
    let offered = offer(store, member, nonce, now_ms);
    match store
        .admit(member, offered.incarnation, 1, TERMS, now_ms)
        .expect("confirming an offer")
    {
        Admission::Confirmed { .. } => offered.incarnation,
        other => panic!("the offer of {member} at {now_ms} was not confirmed: {other:?}"),
    }
}

/// What a join of `member` with `nonce` at `now_ms` was offered, standing for `provisional_ms`.
fn offer(store: &impl MembershipStore, member: &str, nonce: &str, now_ms: u64) -> Offered {
    store
        .offer(member, nonce, TERMS.provisional_ms, now_ms)
        .expect("a join is answered")
}

fn admit(
    store: &impl MembershipStore,
    member: &str,
    incarnation: u64,
    mark: u64,
    now_ms: u64,
) -> Admission {
    store
        .admit(member, incarnation, mark, TERMS, now_ms)
        .expect("an exchange is judged")
}

/// What the exchange of `member` under `incarnation` that carries a proof the host judged good, made
/// into `bound`, is answered at `now_ms`.
fn admit_as(
    store: &impl MembershipStore,
    member: &str,
    incarnation: u64,
    mark: u64,
    bound: &Delegation,
    now_ms: u64,
) -> Admission {
    let exchange = Exchange {
        incarnation,
        mark,
        credential: None,
        delegation: Some(bound),
    };
    store
        .admit_as(member, &exchange, TERMS, now_ms)
        .expect("an exchange is judged")
}

/// What a join of `member` with `nonce` that says a proof follows is offered at `now_ms`, to wait
/// `login_ms` for it.
fn offer_for_a_proof(
    store: &impl MembershipStore,
    member: &str,
    nonce: &str,
    login_ms: u64,
    now_ms: u64,
) -> Offered {
    let join = Join {
        nonce,
        joining: Joining::Proof,
        credential: None,
    };
    match store
        .offer_as(member, &join, login_ms, now_ms)
        .expect("a join is answered")
    {
        Joined::Offered(offered) => offered,
        Joined::Held => panic!("a join of {member} that brings no credential was refused for it"),
    }
}

/// `ended` in the order of their entries' UTF-8 bytes, the order a store answers them in.
fn in_entry_order(mut ended: Vec<RevokedMember>) -> Vec<RevokedMember> {
    ended.sort_by(|a, b| a.member.cmp(&b.member));
    ended
}

/// The member `member` as the revocation that ended `incarnation` answers it.
fn revoked(store: &impl MembershipStore, member: &str, incarnation: u64) -> RevokedMember {
    RevokedMember {
        member: store.member_entry(member),
        incarnation,
    }
}

/// The member `member` as the write that removed it under `incarnation` answers it, when no
/// outbox was kept under its name, or one that owed nothing.
fn ended(store: &impl MembershipStore, member: &str, incarnation: u64) -> Ended {
    Ended {
        member: store.member_entry(member),
        incarnation,
        undelivered: Vec::new(),
    }
}

fn held(store: &impl MembershipStore, member: &str) -> Membership {
    store.membership(member).expect("reading a membership")
}

/// The issuer of the people of the functions.
const ISSUER: &str = "https://id.example";

/// The delegation to the person `subject` of [`ISSUER`], proved at 50 by a password, until
/// `until_ms`, named by an address as [`tag`] says.
fn delegation(subject: &str, until_ms: u64) -> Delegation {
    Delegation {
        person: Person {
            issuer: ISSUER.to_string(),
            subject: subject.to_string(),
            proved_ms: 50,
            method: "pwd".to_string(),
        },
        until_ms,
        sealed: Vec::new(),
        tag: Some(tag(subject)),
    }
}

/// The tag of the person `subject`: a store compares it and never makes one, so any bytes that
/// differ for two people do.
fn tag(subject: &str) -> PersonTag {
    let mut bytes = [0; PersonTag::BYTES];
    for (byte, of) in bytes.iter_mut().zip(subject.bytes()) {
        *byte = of;
    }
    PersonTag(bytes)
}

/// The key of the person `subject` of [`ISSUER`].
fn person(subject: &str) -> PersonKey<'_> {
    PersonKey {
        issuer: ISSUER,
        subject,
    }
}

/// The incarnation `member` is a member under once a join with `nonce` at `now_ms` and the
/// exchange that names its offer at the same moment, carrying `bound`, confirmed it.
fn joined_as(
    store: &impl MembershipStore,
    member: &str,
    nonce: &str,
    bound: &Delegation,
    now_ms: u64,
) -> u64 {
    let offered = offer(store, member, nonce, now_ms);
    match admit_as(store, member, offered.incarnation, 1, bound, now_ms) {
        Admission::Confirmed { .. } => offered.incarnation,
        other => panic!("the offer of {member} at {now_ms} was not confirmed: {other:?}"),
    }
}

fn granted(acquired: Result<Lease, AcquireError>) -> Lease {
    acquired.unwrap_or_else(|error| panic!("a lease on a free key: {error}"))
}

fn conflict<T: core::fmt::Debug>(written: Result<T, WriteError>) -> Conflict {
    match written {
        Err(WriteError::Conflict(conflict)) => conflict,
        other => panic!("expected a conflict, got {other:?}"),
    }
}

/// A join makes no member; the exchange that names its offer does, in one write that takes the
/// offer; the next exchange renews the member's lease from its own moment.
pub fn a_join_offers_and_the_exchange_that_names_it_confirms(harness: &impl MembershipHarness) {
    let store = harness.handle();
    let offered = offer(&store, PHONE, "n1", 100);
    assert_ne!(
        offered.incarnation, 0,
        "an incarnation is a number of the counter"
    );
    assert_eq!(offered.expires_ms, 1_100);
    assert_eq!(
        held(&store, PHONE),
        Membership {
            member: None,
            offer: Some(Offer {
                incarnation: offered.incarnation,
                nonce: "n1".to_string(),
                expires_ms: 1_100,
                offered_ms: 100,
                joining: Joining::Exchange,
                credential: None,
                judged: 0,
            }),
        },
        "a join offers and makes no member"
    );
    assert_eq!(
        admit(&store, PHONE, offered.incarnation, 1, 200),
        Admission::Confirmed {
            mark: 1,
            ended: None,
            undelivered: 0,
        }
    );
    assert_eq!(
        held(&store, PHONE),
        Membership {
            member: Some(Member {
                incarnation: offered.incarnation,
                mark: 1,
                expires_ms: 1_200,
                kept: false,
                lease_ms: TERMS.lease_ms,
                delegation: None,
                credential: None,
            }),
            offer: None,
        },
        "a confirmation takes the offer, and leases the member provisionally"
    );
    assert_eq!(
        admit(&store, PHONE, offered.incarnation, 1, 300),
        Admission::Current { mark: 1 }
    );
    assert_eq!(
        held(&store, PHONE).member.map(|member| member.expires_ms),
        Some(1_300),
        "an exchange renews the lease from its moment"
    );
}

/// A join repeated while its offer stands is offered the same incarnation, standing as long as it
/// stood; a join of another nonce is offered a new one in its place, and the one it replaced is
/// held no more. Red without the same offer: a member put out before its first request.
pub fn a_repeated_join_is_offered_the_same_incarnation(harness: &impl MembershipHarness) {
    let store = harness.handle();
    let first = offer(&store, PHONE, "n1", 100);
    assert_eq!(
        offer(&store, PHONE, "n1", 500),
        first,
        "an answer lost and asked for again changes nothing"
    );
    let other = offer(&store, PHONE, "n2", 600);
    assert!(
        other.incarnation > first.incarnation,
        "another join draws a new incarnation: {} after {}",
        other.incarnation,
        first.incarnation
    );
    assert_eq!(
        admit(&store, PHONE, first.incarnation, 1, 700),
        Admission::Fenced { current: None },
        "an offer replaced is held no more"
    );
    let late = offer(&store, PHONE, "n2", 1_600);
    assert_ne!(
        late.incarnation, other.incarnation,
        "an offer that ran out is not offered again"
    );
}

/// A join that arrives while a member stands, a late copy of an earlier one or a new one, changes
/// nothing of the member: it goes on under its incarnation until an exchange names the new offer,
/// which ends it. Red without the handshake: a repeated join puts a live member out.
pub fn a_late_join_puts_no_live_member_out(harness: &impl MembershipHarness) {
    let store = harness.handle();
    let member = joined(&store, PHONE, "n1", 100);
    let late = offer(&store, PHONE, "n0", 300);
    assert_eq!(
        held(&store, PHONE).member.map(|held| held.incarnation),
        Some(member),
        "a join puts no member out"
    );
    assert_eq!(
        admit(&store, PHONE, member, 2, 400),
        Admission::Current { mark: 2 },
        "the member is not disturbed"
    );
    assert_eq!(
        admit(&store, PHONE, late.incarnation, 1, 500),
        Admission::Confirmed {
            mark: 1,
            ended: Some(member),
            undelivered: 0,
        },
        "the exchange that names the new offer ends the member before it"
    );
    assert_eq!(
        admit(&store, PHONE, member, 2, 600),
        Admission::Fenced {
            current: Some(late.incarnation)
        }
    );
}

/// An incarnation neither the member's nor a standing offer's takes nothing in, nor does a member
/// or an offer that ran out, at the moment it runs out. Red without the fence: a request that
/// takes effect twice.
pub fn what_the_store_does_not_hold_is_fenced(harness: &impl MembershipHarness) {
    let store = harness.handle();
    assert_eq!(
        admit(&store, PHONE, 999_999, 1, 100),
        Admission::Fenced { current: None }
    );
    assert_eq!(
        held(&store, PHONE),
        Membership::default(),
        "a fenced exchange takes nothing in"
    );
    let member = joined(&store, PHONE, "n1", 100);
    assert_eq!(
        admit(&store, PHONE, member, 5, 1_100),
        Admission::Fenced { current: None },
        "a lease runs out at its moment"
    );
    assert_eq!(
        held(&store, PHONE).member.map(|held| held.mark),
        Some(1),
        "a fenced exchange takes no mark"
    );
    let offered = offer(&store, OTHER, "n1", 100);
    assert_eq!(
        admit(&store, OTHER, offered.incarnation, 1, 1_100),
        Admission::Fenced { current: None },
        "an offer runs out at its moment"
    );
    assert_eq!(held(&store, OTHER).member, None);
}

/// The low-water mark is the store's: a confirmation takes the one it carries, an exchange raises
/// it and never lowers it, and a handle opened after reads it. Records are dropped below this
/// mark, which a crash does not take back. Red without the durable mark: a request that takes
/// effect twice.
pub fn a_mark_only_rises_and_every_handle_reads_it(harness: &impl MembershipHarness) {
    let store = harness.handle();
    let offered = offer(&store, PHONE, "n1", 100);
    assert_eq!(
        admit(&store, PHONE, offered.incarnation, 3, 100),
        Admission::Confirmed {
            mark: 3,
            ended: None,
            undelivered: 0,
        }
    );
    assert_eq!(
        admit(&store, PHONE, offered.incarnation, 7, 200),
        Admission::Current { mark: 7 }
    );
    assert_eq!(
        admit(&store, PHONE, offered.incarnation, 4, 300),
        Admission::Current { mark: 7 },
        "a mark carried late does not lower the one held"
    );
    let other = harness.handle();
    assert_eq!(
        held(&other, PHONE).member.map(|member| member.mark),
        Some(7),
        "another handle reads the mark the store holds"
    );
}

/// A write made under an incarnation keeps its run only while the store holds it at the write's
/// moment: once the member joined again and confirmed, or once its lease ran out, the write is
/// refused whole, its state and its appends with it. A write that is kept makes its member kept
/// and leases it for `lease_ms` from the write. Red without the condition of the write: a run
/// kept after its incarnation ended.
pub fn a_write_keeps_a_run_only_under_an_incarnation_the_store_holds(
    harness: &impl MembershipHarness,
) {
    let store = harness.handle();
    let lease = granted(store.acquire("room", "a", 60_000, 0));
    let first = joined(&store, PHONE, "n1", 100);
    let under = [Under {
        member: PHONE,
        incarnation: first,
    }];
    let written = store
        .write(
            "room",
            &Write {
                now_ms: 200,
                under: &under,
                ..Write::put(b"one", None, 0, lease.fence)
            },
        )
        .expect("a write under the incarnation its member stands under");
    let member = held(&store, PHONE).member.expect("a member");
    assert!(member.kept, "a write kept a run of it");
    assert_eq!(
        member.expires_ms, 10_200,
        "a member a session kept is leased for lease_ms from the write"
    );

    let next = offer(&store, PHONE, "n2", 300);
    assert_eq!(
        admit(&store, PHONE, next.incarnation, 1, 300),
        Admission::Confirmed {
            mark: 1,
            ended: Some(first),
            undelivered: 0,
        }
    );
    let appends = [Append {
        client: PHONE,
        incarnation: "i1",
        sender: Some("room"),
        under: None,
        addressed: Addressee::Incarnation,
        envelope: b"answer",
        blobs: &[],
    }];
    assert_eq!(
        conflict(store.write(
            "room",
            &Write {
                now_ms: 400,
                under: &under,
                outbox: &appends,
                ..Write::put(b"two", None, written.version, lease.fence)
            },
        )),
        Conflict::Incarnation {
            presented: first,
            current: Some(next.incarnation)
        }
    );
    assert_eq!(
        store
            .get("room")
            .expect("reading")
            .map(|stored| stored.state),
        Some(b"one".to_vec()),
        "a refused write keeps no state"
    );
    assert_eq!(
        store.outbox(PHONE).expect("reading an outbox"),
        None,
        "a refused write appends nothing"
    );

    let late = [Under {
        member: PHONE,
        incarnation: next.incarnation,
    }];
    assert_eq!(
        conflict(store.write(
            "room",
            &Write {
                now_ms: 1_300,
                under: &late,
                ..Write::put(b"three", None, written.version, lease.fence)
            },
        )),
        Conflict::Incarnation {
            presented: next.incarnation,
            current: None
        },
        "a member no session kept runs out after provisional_ms"
    );
    let unknown = [Under {
        member: OTHER,
        incarnation: next.incarnation,
    }];
    assert_eq!(
        conflict(store.write(
            "room",
            &Write {
                now_ms: 500,
                under: &unknown,
                ..Write::put(b"four", None, written.version, lease.fence)
            },
        )),
        Conflict::Incarnation {
            presented: next.incarnation,
            current: None
        },
        "an incarnation is held for its own member alone"
    );
    let kept: Result<Written, WriteError> = store.write(
        "room",
        &Write {
            now_ms: 600,
            under: &late,
            ..Write::put(b"five", None, written.version, lease.fence)
        },
    );
    assert!(kept.is_ok(), "the standing incarnation keeps: {kept:?}");
}

/// No member is taken while as many stand as the bound allows, and none that stands is put out
/// for a new one: the offer waits, and is confirmed once a member's lease ran out, which no longer
/// counts. Red without the limit: more members than the bound; red with eviction: a request that
/// takes effect twice.
pub fn no_member_is_taken_past_the_bound(harness: &impl MembershipHarness) {
    let store = harness.handle();
    let one = Terms {
        max_members: 1,
        ..TERMS
    };
    let phone = offer(&store, PHONE, "n1", 0);
    assert!(matches!(
        store.admit(PHONE, phone.incarnation, 1, one, 0),
        Ok(Admission::Confirmed { .. })
    ));
    let other = store
        .offer(OTHER, "n1", 5_000, 100)
        .expect("a join is answered");
    assert_eq!(
        store
            .admit(OTHER, other.incarnation, 1, one, 200)
            .expect("judged"),
        Admission::Full
    );
    assert_eq!(held(&store, OTHER).member, None, "nothing was taken");
    assert!(
        held(&store, OTHER).offer.is_some(),
        "the offer still stands"
    );
    assert_eq!(
        store
            .admit(PHONE, phone.incarnation, 1, one, 300)
            .expect("judged"),
        Admission::Current { mark: 1 },
        "no member that stands is put out"
    );
    assert_eq!(
        store
            .admit(OTHER, other.incarnation, 1, one, 1_300)
            .expect("judged"),
        Admission::Confirmed {
            mark: 1,
            ended: None,
            undelivered: 0,
        },
        "a member whose lease ran out does not count"
    );
}

/// Members and offers that ran out by a moment are removed, those that ran out first first, at
/// most a limit of each, and the members are answered by the entries they were kept under; what
/// still stands is kept.
pub fn what_ran_out_is_swept_and_told(harness: &impl MembershipHarness) {
    let store = harness.handle();
    let phone = joined(&store, PHONE, "n1", 0);
    let other = joined(&store, OTHER, "n1", 500);
    store
        .offer(THIRD, "n1", 800, 0)
        .expect("a join is answered");
    assert_eq!(
        store.end_expired(1_000, 10).expect("sweeping"),
        vec![ended(&store, PHONE, phone)]
    );
    assert_eq!(held(&store, PHONE), Membership::default());
    assert_eq!(
        held(&store, THIRD).offer,
        None,
        "an offer that ran out is removed"
    );
    assert!(held(&store, OTHER).member.is_some(), "what stands is kept");
    assert_eq!(
        store.end_expired(2_000, 0).expect("sweeping"),
        Vec::new(),
        "a limit of none removes none"
    );
    assert_eq!(
        store.end_expired(2_000, 1).expect("sweeping"),
        vec![ended(&store, OTHER, other)]
    );
}

/// ADR 0113, D4, and ADR 0116, D1, amended 2026-12-27: a member's outbox ends in the write that
/// removes the member, a sweep's or a revocation's: what it still owes is let go, answered with the
/// member under the name its client is known by, noted for the session that sent it, which is due at
/// once to be told, and the outbox is closed. So what the member's next incarnation is sent, which
/// can come right after that write, is in an outbox nothing of the last has still to end. A sweep
/// removes no further member once those it removed owed as many envelopes as it was to remove at
/// most, and the next call removes the rest. Red if the outbox is left for its host to end: the
/// end then comes when the next incarnation may have mail of its own, and takes that.
pub fn a_removed_members_outbox_ends_in_the_write_that_removes_it(
    harness: &impl MembershipHarness,
) {
    const OUTBOX: &str = "00112233445566778899aabbccddeeff";
    fn append<'a>(client: &'a str, envelope: &'a [u8]) -> Append<'a> {
        Append {
            client,
            incarnation: OUTBOX,
            sender: Some("room"),
            under: None,
            addressed: Addressee::Incarnation,
            envelope,
            blobs: &[],
        }
    }
    /// The entry `number` of `client`'s outbox, `envelope` sent by the room at `at_ms`, as it is
    /// told once let go.
    fn let_go(client: &str, number: u64, at_ms: u64, envelope: &[u8]) -> Expired {
        Expired {
            client: client.to_string(),
            entry: OutboxEntry {
                number,
                at_ms,
                sender: Some("room".to_string()),
                envelope: envelope.to_vec(),
            },
        }
    }
    let store = harness.handle();
    let another = harness.handle();
    let lease = granted(store.acquire("room", "a", 60_000, 0));
    let phone = joined(&store, PHONE, "n1", 0);
    let other = joined(&store, OTHER, "n1", 500);
    let sent = [
        append(PHONE, b"one"),
        append(OTHER, b"two"),
        append(PHONE, b"three"),
    ];
    let written = store
        .write(
            "room",
            &Write {
                now_ms: 600,
                outbox: &sent,
                ..Write::put(b"sent", None, 0, lease.fence)
            },
        )
        .expect("a run that sends to both");
    assert_eq!(
        store.end_expired(1_000, 10).expect("sweeping"),
        vec![Ended {
            undelivered: vec![
                let_go(PHONE, 1, 600, b"one"),
                let_go(PHONE, 2, 600, b"three")
            ],
            ..ended(&store, PHONE, phone)
        }],
        "the sweep tells what the member was not given"
    );
    assert_eq!(another.outbox(PHONE).expect("reading an outbox"), None);
    let noted = || -> Vec<(String, Vec<u8>)> {
        let notes = another.notes("room").expect("the sender's notes");
        notes
            .into_iter()
            .map(|note| (note.client, note.envelope))
            .collect()
    };
    let owed_phone = [
        (PHONE.to_string(), b"one".to_vec()),
        (PHONE.to_string(), b"three".to_vec()),
    ];
    assert_eq!(noted(), owed_phone);
    let sender = another.get("room").expect("reading the sender");
    assert_eq!(
        sender.and_then(|stored| stored.earliest_due),
        Some(0),
        "the session that sent them is due at once, to be told"
    );
    let standing = another.outbox(OTHER).expect("reading an outbox");
    assert_eq!(
        standing.map(|outbox| outbox.entries.len()),
        Some(1),
        "the outbox of a member that stands is as it was"
    );

    assert_eq!(
        store
            .end_revoked(Revocation::Instance(OTHER))
            .expect("revoking"),
        vec![revoked(&store, OTHER, other)]
    );
    assert_eq!(
        store.end_expired(0, 10).expect("sweeping"),
        vec![Ended {
            undelivered: vec![let_go(OTHER, 1, 600, b"two")],
            ..ended(&store, OTHER, other)
        }],
        "the outbox of a member a revocation ended ends with the sweep that tells it"
    );
    assert_eq!(another.outbox(OTHER).expect("reading an outbox"), None);
    assert_eq!(noted().len(), 3);

    // Two members ran out, the first of which is owed as much as a sweep of two lets go.
    let phone = joined(&store, PHONE, "n2", 2_000);
    let other = joined(&store, OTHER, "n2", 2_100);
    store
        .write(
            "room",
            &Write {
                now_ms: 2_200,
                outbox: &sent,
                ..Write::put(b"sent again", None, written.version, lease.fence)
            },
        )
        .expect("a run that sends to both again");
    let members = |swept: Vec<Ended>| -> Vec<(u64, usize)> {
        swept
            .into_iter()
            .map(|ended| (ended.incarnation, ended.undelivered.len()))
            .collect()
    };
    let swept = store.end_expired(9_000, 2).expect("sweeping");
    assert_eq!(members(swept), [(phone, 2)]);
    let swept = store.end_expired(9_000, 2).expect("sweeping");
    assert_eq!(members(swept), [(other, 1)]);
}

/// ADR 0116, D1, amended 2026-12-27: an envelope is kept for the incarnation it was written for
/// ([`Append::under`]) and for no other. A session that was not yet told that its instance stands
/// under another one writes for the last, and the store, which holds the member, lets that envelope
/// go as an expiry does: no outbox takes it, the write answers that it is kept nowhere, and the
/// session that sent it, if one did and the store holds it, is noted it under number `0` and is due
/// at once to be told, whatever moment the write itself gave. What is written for the incarnation
/// that stands is appended beside it. The same holds of an append of no session, of one to a member
/// that a sweep removed, and of one a removal makes, which no session is left to be told; a member
/// that ran out and was not yet removed is still the one its envelopes were written for. Red if the
/// store appends without that judgement: the next incarnation, which can be another person at the
/// same device, is given what was sent to the last one.
pub fn an_envelope_is_kept_for_the_incarnation_it_was_written_for_alone(
    harness: &impl MembershipHarness,
) {
    fn append<'a>(sender: Option<&'a str>, under: u64, envelope: &'a [u8]) -> Append<'a> {
        Append {
            client: PHONE,
            incarnation: "00112233445566778899aabbccddeeff",
            sender,
            under: Some(under),
            addressed: Addressee::Incarnation,
            envelope,
            blobs: &[],
        }
    }
    let numbers = |appended: &[Option<Appended>]| -> Vec<Option<u64>> {
        appended
            .iter()
            .map(|kept| kept.as_ref().map(|kept| kept.number))
            .collect()
    };
    let store = harness.handle();
    let another = harness.handle();
    let envelopes = || -> Vec<Vec<u8>> {
        let outbox = another.outbox(PHONE).expect("reading an outbox");
        outbox
            .into_iter()
            .flat_map(|outbox| outbox.entries)
            .map(|entry| entry.envelope)
            .collect()
    };
    let notes = || -> Vec<(u64, u64, Vec<u8>)> {
        let notes = another.notes("room").expect("the sender's notes");
        notes
            .into_iter()
            .map(|note| {
                assert_eq!(note.client, PHONE);
                (note.number, note.at_ms, note.envelope)
            })
            .collect()
    };
    let lease = granted(store.acquire("room", "a", 60_000, 0));
    let first = joined(&store, PHONE, "n1", 0);
    let one = store
        .write(
            "room",
            &Write {
                now_ms: 100,
                outbox: &[append(Some("room"), first, b"one")],
                ..Write::put(b"one", None, 0, lease.fence)
            },
        )
        .expect("a run that sends to the incarnation that stands");
    assert_eq!(numbers(&one.appended), [Some(1)]);

    let next = joined(&store, PHONE, "n2", 200);
    let two = store
        .write(
            "room",
            &Write {
                now_ms: 300,
                outbox: &[
                    append(Some("room"), first, b"two"),
                    append(Some("room"), next, b"three"),
                ],
                ..Write::put(b"two", Some(9_000), one.version, lease.fence)
            },
        )
        .expect("a run that sends to both incarnations");
    assert_eq!(numbers(&two.appended), [None, Some(1)]);
    assert_eq!(envelopes(), [b"three".to_vec()]);
    let noted = [(1, 100, b"one".to_vec()), (0, 300, b"two".to_vec())];
    assert_eq!(notes(), noted);
    let sender = another.get("room").expect("reading the sender");
    assert_eq!(
        sender.and_then(|stored| stored.earliest_due),
        Some(0),
        "the session that sent it is due at once, to be told"
    );

    let answered = store
        .append(
            &[
                append(None, first, b"four"),
                append(Some("lobby"), first, b"four"),
            ],
            400,
        )
        .expect("answers for an incarnation that ended");
    assert_eq!(numbers(&answered), [None, None]);
    assert_eq!(envelopes(), [b"three".to_vec()]);
    assert_eq!(notes(), noted, "no session the store holds sent them");

    let late = store
        .append(&[append(None, next, b"five")], 5_000)
        .expect("an answer for a member that ran out and was not removed");
    assert_eq!(numbers(&late), [Some(2)]);
    let swept = store.end_expired(5_000, 10).expect("sweeping");
    assert_eq!(swept.len(), 1);
    let removed = store
        .write(
            "room",
            &Write {
                now_ms: 5_100,
                outbox: &[append(Some("room"), next, b"six")],
                ..Write::delete(two.version, lease.fence)
            },
        )
        .expect("a removal that sends to an instance that is no member");
    assert_eq!(numbers(&removed.appended), [None]);
    assert_eq!(another.outbox(PHONE).expect("reading an outbox"), None);
    assert!(notes().is_empty(), "a session that ended is noted nothing");
}

/// ADR 0113, D4 and D6, amended 2026-12-09: the end of a member is the store's, read by every
/// handle: one a sweep removed is no member to any of them, one a revocation ended stands to none
/// ([`Member::revoked`]), and one that ran out and was not yet removed is answered with the end it
/// ran out at ([`Member::ends_ms`]). A host that loads a session reads this to unbind each instance whose
/// member ended. Red if an end is kept by the handle that made it alone, or if a member that ran
/// out is answered as standing past its end.
pub fn an_ended_member_is_ended_to_every_handle(harness: &impl MembershipHarness) {
    let store = harness.handle();
    let another = harness.handle();
    let phone = joined(&store, PHONE, "n1", 0);
    let ran_out = held(&another, PHONE)
        .member
        .expect("a member that ran out and was not yet removed is held");
    assert_eq!(ran_out.incarnation, phone);
    assert_eq!(
        ran_out.ends_ms(),
        TERMS.provisional_ms,
        "answered with the end it ran out at"
    );
    assert_eq!(
        store
            .end_expired(TERMS.provisional_ms, 10)
            .expect("sweeping"),
        vec![ended(&store, PHONE, phone)]
    );
    assert_eq!(
        held(&another, PHONE).member,
        None,
        "a sweep's end is read by every handle"
    );
    let other = joined(&store, OTHER, "n1", 100);
    assert_eq!(
        held(&another, OTHER)
            .member
            .map(|member| member.incarnation),
        Some(other)
    );
    assert_eq!(
        store
            .end_revoked(Revocation::Instance(OTHER))
            .expect("revoking"),
        vec![revoked(&store, OTHER, other)]
    );
    assert_eq!(
        held(&another, OTHER).member.map(|member| member.revoked()),
        Some(true),
        "a revocation's end is read by every handle"
    );
}

/// A batch keeps each write whose incarnations its members stand under, and refuses each other
/// alone, as the writes made one by one would be.
pub fn a_batch_judges_each_write_by_its_own_incarnations(harness: &impl MembershipHarness) {
    let store = harness.handle();
    let a = granted(store.acquire("a", "p", 60_000, 0));
    let b = granted(store.acquire("b", "p", 60_000, 0));
    let phone = joined(&store, PHONE, "n1", 100);
    let ended = joined(&store, OTHER, "n1", 100);
    joined(&store, OTHER, "n2", 200);
    let standing = [Under {
        member: PHONE,
        incarnation: phone,
    }];
    let gone = [Under {
        member: OTHER,
        incarnation: ended,
    }];
    let decided: Vec<Decided> = store
        .write_many(&[
            Batched::Write {
                key: "a",
                write: Write {
                    now_ms: 300,
                    under: &standing,
                    ..Write::put(b"kept", None, 0, a.fence)
                },
            },
            Batched::Write {
                key: "b",
                write: Write {
                    now_ms: 300,
                    under: &gone,
                    ..Write::put(b"refused", None, 0, b.fence)
                },
            },
        ])
        .expect("a batch is made");
    assert!(decided[0].is_ok(), "{:?}", decided[0]);
    assert!(
        matches!(
            decided[1],
            Err(WriteError::Conflict(Conflict::Incarnation {
                presented,
                ..
            })) if presented == ended
        ),
        "{:?}",
        decided[1]
    );
    assert!(store.get("a").expect("reading").is_some());
    assert_eq!(store.get("b").expect("reading"), None);
}

/// ADR 0116, D1 and D2: the exchange that confirms an offer binds the person its proof names to
/// the incarnation it confirms, for every handle; no later exchange under that incarnation changes
/// whom it acts for, whatever it carries; and the next incarnation of the instance acts for nobody
/// unless its own confirmation binds someone, so nothing of the person before passes to it. Red
/// without one person per incarnation: one person reading what was made for another.
pub fn a_confirmation_binds_its_person_to_its_incarnation_alone(harness: &impl MembershipHarness) {
    let store = harness.handle();
    let alice = delegation("alice", 50_000);
    let first = joined_as(&store, PHONE, "n1", &alice, 100);
    assert_eq!(
        held(&harness.handle(), PHONE)
            .member
            .and_then(|member| member.delegation),
        Some(alice.clone()),
        "the confirmation binds the person its proof names, for every handle"
    );
    let bob = delegation("bob", 90_000);
    assert_eq!(
        admit_as(&store, PHONE, first, 2, &bob, 200),
        Admission::Current { mark: 2 }
    );
    assert_eq!(
        held(&store, PHONE)
            .member
            .and_then(|member| member.delegation),
        Some(alice),
        "no later exchange changes whom an incarnation acts for"
    );
    let next = offer(&store, PHONE, "n2", 300);
    assert_eq!(
        admit(&store, PHONE, next.incarnation, 1, 300),
        Admission::Confirmed {
            mark: 1,
            ended: Some(first),
            undelivered: 0,
        }
    );
    assert_eq!(
        held(&store, PHONE)
            .member
            .and_then(|member| member.delegation),
        None,
        "the next incarnation acts for nobody: nothing of the one before passes to it"
    );
}

/// ADR 0116, D1: "What was sent to the last one, its answers and its outbox, ends with it and is
/// never given to the next". The write that confirms an instance's next incarnation lets go of every
/// envelope the outbox of its name still owes, whichever machine's session sent it, notes each for
/// its sender, which it makes due at once to be told, and closes the outbox, so the one the next
/// incarnation opens is another and is empty. It does so as well when no member stands and an outbox
/// of its name does, one opened since a sweep removed the member. An exchange that confirms nothing,
/// and a join, leave the outbox as it is. Red if a confirmation leaves the outbox standing: the person who joined at the device
/// next reads the mail of the one before.
pub fn a_confirmation_ends_the_outbox_of_the_incarnation_before(harness: &impl MembershipHarness) {
    const LAST: &str = "00112233445566778899aabbccddeeff";
    const NEXT: &str = "ffeeddccbbaa99887766554433221100";
    fn owed(store: &impl MembershipStore) -> Option<(String, Vec<Vec<u8>>)> {
        store
            .outbox(PHONE)
            .expect("reading an outbox")
            .map(|outbox| {
                (
                    outbox.incarnation,
                    outbox
                        .entries
                        .into_iter()
                        .map(|entry| entry.envelope)
                        .collect(),
                )
            })
    }
    let store = harness.handle();
    let lease = granted(store.acquire("room", "a", 60_000, 0));
    let first = joined_as(&store, PHONE, "n1", &delegation("alice", 50_000), 100);
    store
        .open_outbox(PHONE, LAST, 100)
        .expect("the first incarnation's outbox");
    let appends = [&b"for alice"[..], &b"for alice too"[..]].map(|envelope| Append {
        client: PHONE,
        incarnation: LAST,
        sender: Some("room"),
        under: None,
        addressed: Addressee::Incarnation,
        envelope,
        blobs: &[],
    });
    store
        .write(
            "room",
            &Write {
                now_ms: 200,
                outbox: &appends,
                ..Write::put(b"one", None, 0, lease.fence)
            },
        )
        .expect("a run that sends to the instance");
    let sent = Some((
        LAST.to_string(),
        vec![b"for alice".to_vec(), b"for alice too".to_vec()],
    ));
    assert_eq!(owed(&store), sent);
    assert_eq!(
        admit(&store, PHONE, first, 2, 300),
        Admission::Current { mark: 2 }
    );
    let next = offer(&store, PHONE, "n2", 300);
    assert_eq!(
        owed(&store),
        sent,
        "neither the incarnation's own exchange nor a join ends its outbox"
    );
    assert_eq!(
        admit_as(
            &store,
            PHONE,
            next.incarnation,
            1,
            &delegation("bob", 90_000),
            400
        ),
        Admission::Confirmed {
            mark: 1,
            ended: Some(first),
            undelivered: 2,
        },
        "what the last incarnation was not given is counted"
    );
    let other = harness.handle();
    assert_eq!(owed(&other), None, "the outbox ended, for every handle");
    assert_eq!(
        other
            .notes("room")
            .expect("the sender's notes")
            .iter()
            .map(|note| (note.client.as_str(), note.number, note.envelope.as_slice()))
            .collect::<Vec<_>>(),
        vec![
            (PHONE, 1, &b"for alice"[..]),
            (PHONE, 2, &b"for alice too"[..])
        ],
        "each envelope let go of is noted for the session that sent it"
    );
    assert_eq!(
        other
            .get("room")
            .expect("reading the sender")
            .and_then(|stored| stored.earliest_due),
        Some(0),
        "which is due at once, to be told"
    );
    store
        .open_outbox(PHONE, NEXT, 400)
        .expect("the next incarnation's outbox");
    assert_eq!(
        owed(&store),
        Some((NEXT.to_string(), Vec::new())),
        "the next incarnation's outbox is another one, and holds nothing of the last"
    );

    // The member before it was swept, and a session that did not know it sent once more.
    assert_eq!(
        store
            .end_expired(200_000, 10)
            .expect("a sweep past every lease")
            .len(),
        1
    );
    store
        .append(&appends[..1], 200_000)
        .expect("an envelope for an instance that is no member");
    let late = offer(&store, PHONE, "n3", 200_000);
    assert_eq!(
        admit(&store, PHONE, late.incarnation, 1, 200_000),
        Admission::Confirmed {
            mark: 1,
            ended: None,
            undelivered: 1,
        },
        "an outbox that outlived its member's row is no more the next one's"
    );
    assert_eq!(owed(&store), None);
}

/// ADR 0116, D6: an incarnation that acts for a person ends at its delegation's `until`, however
/// long its lease: a write made under it keeps nothing from that moment, read against the write's
/// own moment, an exchange under it is fenced, and a sweep ends it. A run kept extends the lease
/// and not the delegation. Red without the condition of the write: a run kept after its
/// incarnation ended.
pub fn a_delegation_ends_its_incarnation_at_until(harness: &impl MembershipHarness) {
    let store = harness.handle();
    let lease = granted(store.acquire("room", "a", 60_000, 0));
    let first = joined_as(&store, PHONE, "n1", &delegation("alice", 2_000), 100);
    let under = [Under {
        member: PHONE,
        incarnation: first,
    }];
    let written = store
        .write(
            "room",
            &Write {
                now_ms: 300,
                under: &under,
                ..Write::put(b"one", None, 0, lease.fence)
            },
        )
        .expect("a write before the delegation's until");
    let member = held(&store, PHONE).member.expect("a member");
    assert_eq!(member.expires_ms, 10_300, "a kept run extends the lease");
    assert_eq!(member.ends_ms(), 2_000, "and not the delegation");
    assert_eq!(
        conflict(store.write(
            "room",
            &Write {
                now_ms: 2_000,
                under: &under,
                ..Write::put(b"two", None, written.version, lease.fence)
            },
        )),
        Conflict::Incarnation {
            presented: first,
            current: None
        },
        "until is read against the write's own moment"
    );
    assert_eq!(
        store
            .get("room")
            .expect("reading")
            .map(|stored| stored.state),
        Some(b"one".to_vec()),
        "a refused write keeps no state"
    );
    assert_eq!(
        admit(&store, PHONE, first, 2, 2_000),
        Admission::Fenced { current: None }
    );
    assert_eq!(
        store.end_expired(2_000, 10).expect("sweeping"),
        vec![ended(&store, PHONE, first)],
        "a delegation that ran out is swept as a lease that ran out is"
    );
}

/// ADR 0116, D6: a revocation of a person ends every incarnation that acts for them, one of an
/// instance ends its incarnation whoever it acts for, and one of an incarnation ends it when it is
/// the member's; each in one write that every handle reads, after which a write made under what it
/// ended keeps nothing. An offer is no incarnation yet, and stays. The member is removed by the next
/// sweep, which tells it as it tells every one that ran out, and a revocation that names it again
/// meanwhile ends nothing more. Red without a durable end: a run kept after its incarnation ended,
/// which a crash took back; and if the revocation removes the member itself: no sweep tells the
/// sessions that hold something of it.
pub fn a_revocation_ends_what_it_names_in_one_write(harness: &impl MembershipHarness) {
    let store = harness.handle();
    let lease = granted(store.acquire("room", "a", 60_000, 0));
    let phone = joined_as(&store, PHONE, "n1", &delegation("alice", 50_000), 100);
    let other = joined_as(&store, OTHER, "n1", &delegation("alice", 50_000), 100);
    assert_eq!(
        store
            .end_revoked(Revocation::Person(person("bob")))
            .expect("revoking"),
        Vec::new(),
        "a person no incarnation acts for ends nothing"
    );
    assert_eq!(
        store
            .end_revoked(Revocation::Person(person("alice")))
            .expect("revoking"),
        in_entry_order(vec![
            revoked(&store, PHONE, phone),
            revoked(&store, OTHER, other),
        ]),
        "every incarnation of the person ends, in the order of the members' entries"
    );
    let another = harness.handle();
    for (member, incarnation) in [(PHONE, phone), (OTHER, other)] {
        for now_ms in [0, 200, 40_000] {
            assert_eq!(
                admit(&another, member, incarnation, 1, now_ms),
                Admission::Fenced { current: None },
                "the end is the store's, and every handle reads it, at {now_ms}"
            );
        }
    }
    assert_eq!(
        another
            .end_revoked(Revocation::Person(person("alice")))
            .expect("revoking"),
        Vec::new(),
        "what one ended a repeat does not end again"
    );
    let under = [Under {
        member: PHONE,
        incarnation: phone,
    }];
    assert_eq!(
        conflict(store.write(
            "room",
            &Write {
                now_ms: 200,
                under: &under,
                ..Write::put(b"late", None, 0, lease.fence)
            },
        )),
        Conflict::Incarnation {
            presented: phone,
            current: None
        },
        "a run made under an ended incarnation keeps nothing"
    );
    let third = joined_as(&store, THIRD, "n1", &delegation("bob", 50_000), 300);
    let nobodys = joined(&store, PHONE, "n2", 300);
    assert_eq!(
        store
            .end_revoked(Revocation::Incarnation {
                member: THIRD,
                incarnation: nobodys
            })
            .expect("revoking"),
        Vec::new(),
        "an incarnation of another member ends nothing"
    );
    assert_eq!(
        store
            .end_revoked(Revocation::Instance(PHONE))
            .expect("revoking"),
        vec![revoked(&store, PHONE, nobodys)],
        "an instance's revocation ends its incarnation, whoever it acts for"
    );
    assert_eq!(
        admit(&another, PHONE, nobodys, 1, 0),
        Admission::Fenced { current: None },
        "one that acts for nobody stands at no moment either"
    );
    assert_eq!(
        store
            .end_revoked(Revocation::Incarnation {
                member: THIRD,
                incarnation: third
            })
            .expect("revoking"),
        vec![revoked(&store, THIRD, third)]
    );
    let waiting = offer(&store, OTHER, "n2", 400);
    assert_eq!(
        store
            .end_revoked(Revocation::Instance(OTHER))
            .expect("revoking"),
        Vec::new()
    );
    assert_eq!(
        held(&store, OTHER).offer.map(|offer| offer.incarnation),
        Some(waiting.incarnation),
        "an offer is no incarnation yet, and stays"
    );
    let mut swept = store.end_expired(0, 10).expect("sweeping");
    swept.sort_by_key(|gone| gone.incarnation);
    let mut told = vec![
        ended(&store, OTHER, other),
        ended(&store, PHONE, nobodys),
        ended(&store, THIRD, third),
    ];
    told.sort_by_key(|gone| gone.incarnation);
    assert_eq!(swept, told, "the sweep tells every one a revocation ended");
}

/// ADR 0117, point 9 of the amendment of 2026-12-27: an incarnation given up is ended whether it
/// was confirmed or only offered. An offer named by its incarnation is withdrawn, so the exchange
/// that would confirm it is fenced and the name is free for the next join; and what waits beside a
/// member, or stands beside an offer, is not touched. Red if an instance that left before its proof
/// arrived stands once it does.
pub fn an_incarnation_given_up_is_ended_before_it_is_confirmed_too(
    harness: &impl MembershipHarness,
) {
    let store = harness.handle();
    let another = harness.handle();
    let given_up = |incarnation: u64| {
        store
            .end_revoked(Revocation::Incarnation {
                member: PHONE,
                incarnation,
            })
            .expect("revoking")
    };
    let standing = joined(&store, PHONE, "n1", 0);
    let waiting = offer(&store, PHONE, "n2", 100).incarnation;
    assert_eq!(given_up(waiting + 1), Vec::new(), "nobody's incarnation");
    assert_eq!(
        held(&another, PHONE).offer.map(|offer| offer.incarnation),
        Some(waiting)
    );
    assert_eq!(given_up(waiting), Vec::new(), "no member ended");
    let left = held(&another, PHONE);
    assert_eq!(left.offer, None, "the offer is withdrawn");
    assert_eq!(
        left.member.map(|member| member.incarnation),
        Some(standing),
        "the member beside it stands"
    );
    assert_eq!(
        admit(&another, PHONE, waiting, 1, 200),
        Admission::Fenced {
            current: Some(standing)
        },
        "what would have confirmed the offer comes too late"
    );
    let next = offer(&store, PHONE, "n3", 300).incarnation;
    assert_eq!(
        given_up(standing),
        vec![revoked(&store, PHONE, standing)],
        "the member ends"
    );
    assert!(
        matches!(
            admit(&another, PHONE, next, 1, 400),
            Admission::Confirmed { .. }
        ),
        "the offer beside it stands and is confirmed"
    );
}

/// ADR 0238, step 8 (ADR 0116, D6): a session's write that revokes persons ends every delegation of
/// theirs with the state it keeps: for every handle and from any moment, one a clock set back would
/// read among them, an exchange under such an incarnation is fenced and a write made under it keeps
/// nothing, and the next sweep removes its member and tells it. A person nobody acts for ends
/// nothing, another person's incarnation stands, and a write the store refuses ends none. An
/// instance acts for the person again by a join of its own. Red if the state and the end are two
/// writes, if a batch leaves the persons out, or if the end is a moment a clock is compared with.
pub fn a_write_that_revokes_a_person_ends_whom_it_names_with_its_state(
    harness: &impl MembershipHarness,
) {
    let store = harness.handle();
    let lease = granted(store.acquire("directory", "a", 60_000, 0));
    let alices = joined_as(&store, PHONE, "n1", &delegation("alice", 50_000), 100);
    let bobs = joined_as(&store, OTHER, "n1", &delegation("bob", 50_000), 100);
    let revoked = [person("carol"), person("alice")];
    let revoking = |expected_version| Write {
        now_ms: 200,
        revoked: &revoked,
        ..Write::put(b"alice is out", None, expected_version, lease.fence)
    };
    assert!(
        matches!(
            conflict(store.write("directory", &revoking(7))),
            Conflict::Version { .. }
        ),
        "the write of another version is refused"
    );
    assert_eq!(
        admit(&store, PHONE, alices, 1, 200),
        Admission::Current { mark: 1 },
        "a write that is refused ends nothing"
    );

    let kept = store
        .write("directory", &revoking(0))
        .expect("a write that revokes");
    let another = harness.handle();
    for now_ms in [0, 200, 40_000] {
        assert_eq!(
            admit(&another, PHONE, alices, 1, now_ms),
            Admission::Fenced { current: None },
            "at {now_ms}"
        );
    }
    let under = [Under {
        member: PHONE,
        incarnation: alices,
    }];
    let room = granted(store.acquire("room", "a", 60_000, 0));
    assert_eq!(
        conflict(store.write(
            "room",
            &Write {
                now_ms: 200,
                under: &under,
                ..Write::put(b"late", None, 0, room.fence)
            },
        )),
        Conflict::Incarnation {
            presented: alices,
            current: None
        },
        "a run made under it keeps nothing"
    );
    assert_eq!(
        admit(&another, OTHER, bobs, 1, 200),
        Admission::Current { mark: 1 },
        "another person's incarnation stands"
    );
    assert_eq!(
        store.end_expired(200, 10).expect("sweeping"),
        vec![ended(&store, PHONE, alices)],
        "the sweep tells what the write ended"
    );
    let anew = joined_as(&store, PHONE, "n2", &delegation("alice", 50_000), 300);
    assert_eq!(
        admit(&another, PHONE, anew, 1, 300),
        Admission::Current { mark: 1 },
        "an instance acts for the person again by a join of its own"
    );

    let bob = [person("bob")];
    let decided = store
        .write_many(&[Batched::Write {
            key: "directory",
            write: Write {
                now_ms: 400,
                revoked: &bob,
                ..Write::put(b"bob is out", None, kept.version, lease.fence)
            },
        }])
        .expect("a batch");
    assert!(matches!(decided.as_slice(), [Ok(_)]), "{decided:?}");
    assert_eq!(
        admit(&another, OTHER, bobs, 1, 400),
        Admission::Fenced { current: None },
        "a batch's write ends whom it names"
    );
}

/// ADR 0116, D6: a renewal for the person an incarnation acts for moves its `until`, never back,
/// and moves nothing else: not the moment or method of the proof, which a document that asks for
/// a person proved lately reads, and not the lease. A renewal for another person, for an
/// incarnation that acts for nobody, or for an incarnation the store does not hold renews nothing.
pub fn a_renewal_moves_until_alone_and_only_for_its_person(harness: &impl MembershipHarness) {
    let store = harness.handle();
    let first = joined_as(&store, PHONE, "n1", &delegation("alice", 2_000), 100);
    assert_eq!(
        store
            .renew_delegation(PHONE, first, person("alice"), 5_000, 1_000)
            .expect("renewing"),
        Renewal::Renewed { until_ms: 5_000 }
    );
    let member = held(&store, PHONE).member.expect("a member");
    assert_eq!(
        member.expires_ms, 1_100,
        "a renewal does not touch the lease"
    );
    let renewed = member.delegation.expect("still alice's");
    assert_eq!(renewed.until_ms, 5_000);
    assert_eq!(
        (renewed.person.proved_ms, renewed.person.method.as_str()),
        (50, "pwd"),
        "a renewal is not a proof: the moment and method stay the proof's"
    );
    assert_eq!(
        store
            .renew_delegation(PHONE, first, person("alice"), 3_000, 1_050)
            .expect("renewing"),
        Renewal::Renewed { until_ms: 5_000 },
        "a renewal never brings until back"
    );
    assert_eq!(
        store
            .renew_delegation(PHONE, first, person("bob"), 9_000, 1_050)
            .expect("renewing"),
        Renewal::Refused,
        "a proof of another person renews nothing"
    );
    assert_eq!(
        store
            .renew_delegation(PHONE, first + 1, person("alice"), 9_000, 1_050)
            .expect("renewing"),
        Renewal::Fenced {
            current: Some(first)
        }
    );
    assert_eq!(
        admit(&store, PHONE, first, 1, 1_090),
        Admission::Current { mark: 1 }
    );
    assert_eq!(
        admit(&store, PHONE, first, 1, 2_050),
        Admission::Current { mark: 1 },
        "the incarnation stands past the until it was bound with"
    );
    let nobodys = joined(&store, OTHER, "n1", 2_100);
    assert_eq!(
        store
            .renew_delegation(OTHER, nobodys, person("alice"), 9_000, 2_100)
            .expect("renewing"),
        Renewal::Refused,
        "an incarnation that acts for nobody has no delegation to renew"
    );
}

/// ADR 0109, D8 over ADR 0116, D7: the members that act for a person are listed by name a page at
/// a time, and the bytes kept with a delegation are replaced only from the ones read, for the
/// incarnation named, every other field kept: how a sealing store seals a person again under its
/// active key without writing over a member that changed in between.
pub fn a_delegations_bytes_are_replaced_only_from_what_they_hold(harness: &impl MembershipHarness) {
    let store = harness.handle();
    let bound = Delegation {
        sealed: b"first".to_vec(),
        ..delegation("alice", 50_000)
    };
    let phone = joined_as(&store, PHONE, "n1", &bound, 100);
    let other = joined(&store, OTHER, "n1", 100);
    assert_eq!(
        store.delegated_after(None, 10).expect("listing"),
        vec![store.member_entry(PHONE)],
        "a member that acts for nobody is not listed"
    );
    assert!(
        !store
            .reseal_delegation(OTHER, other, b"", b"x")
            .expect("replacing"),
        "a member that acts for nobody has no bytes to replace"
    );
    store
        .end_revoked(Revocation::Instance(OTHER))
        .expect("revoking");
    joined_as(&store, THIRD, "n1", &delegation("bob", 50_000), 200);
    let listed = {
        let mut entries = vec![store.member_entry(PHONE), store.member_entry(THIRD)];
        entries.sort();
        entries
    };
    assert_eq!(
        store.delegated_after(None, 1).expect("listing"),
        vec![listed[0].clone()]
    );
    assert_eq!(
        store.delegated_after(Some(&listed[0]), 1).expect("listing"),
        vec![listed[1].clone()],
        "a page is listed after the last entry of the one before"
    );
    assert_eq!(
        store.delegated_after(Some(&listed[1]), 1).expect("listing"),
        Vec::<String>::new()
    );
    assert!(
        !store
            .reseal_delegation(PHONE, phone, b"other", b"second")
            .expect("replacing"),
        "bytes that changed since they were read are not written over"
    );
    assert!(
        !store
            .reseal_delegation(PHONE, phone + 1, b"first", b"second")
            .expect("replacing"),
        "another incarnation's bytes are not these"
    );
    assert!(store
        .reseal_delegation(PHONE, phone, b"first", b"second")
        .expect("replacing"));
    assert_eq!(
        held(&harness.handle(), PHONE)
            .member
            .and_then(|member| member.delegation),
        Some(Delegation {
            sealed: b"second".to_vec(),
            ..bound
        }),
        "every other field is kept"
    );
}

/// ADR 0116, D2: a join that says a proof follows is offered an incarnation that waits as long as
/// it was given (`login_ms`), past `provisional_ms`, and that only an exchange carrying a person
/// confirms: one without is told the offer waits, and takes nothing in. A repeat of the join is
/// offered it again; a join of the same nonce that says no proof follows is another join. Red
/// without it: an incarnation that acts for nobody before its person.
pub fn an_offer_for_a_proof_is_confirmed_by_one_alone(harness: &impl MembershipHarness) {
    let store = harness.handle();
    let waiting = offer_for_a_proof(&store, PHONE, "n1", 5_000, 100);
    assert_eq!(
        waiting.expires_ms, 5_100,
        "it waits as long as it was given"
    );
    assert_eq!(
        offer_for_a_proof(&store, PHONE, "n1", 5_000, 200),
        waiting,
        "a repeated join is offered it again"
    );
    assert_eq!(
        admit(&store, PHONE, waiting.incarnation, 1, 2_000),
        Admission::Unproved
    );
    assert_eq!(
        held(&store, PHONE),
        Membership {
            member: None,
            offer: Some(Offer {
                incarnation: waiting.incarnation,
                nonce: "n1".to_string(),
                expires_ms: 5_100,
                offered_ms: 100,
                joining: Joining::Proof,
                credential: None,
                judged: 0,
            }),
        },
        "an exchange without a proof takes nothing in, and the offer stands"
    );
    let alice = delegation("alice", 50_000);
    assert_eq!(
        admit_as(&store, PHONE, waiting.incarnation, 1, &alice, 4_000),
        Admission::Confirmed {
            mark: 1,
            ended: None,
            undelivered: 0,
        },
        "the exchange that carries a person confirms it, within the time it was given"
    );
    assert_eq!(
        held(&store, PHONE)
            .member
            .and_then(|member| member.delegation),
        Some(alice)
    );
    let proved = offer_for_a_proof(&store, OTHER, "n1", 5_000, 100);
    let plain = offer(&store, OTHER, "n1", 200);
    assert_ne!(
        plain.incarnation, proved.incarnation,
        "a join that says no proof follows is another join"
    );
}

/// ADR 0116, the amendment of 2026-12-27: a proof about to be judged for an offer is counted in the
/// store, whichever handle asks and whatever became of the one before, and one past the bound ends
/// the offer, so that its incarnation is fenced; a repeated join of the offer gives no judgement
/// back, and the next join's offer has its own. Red where the count is a handle's, or is given
/// back by a join.
pub fn an_offer_is_judged_by_as_many_proofs_as_may_be(harness: &impl MembershipHarness) {
    let (store, other) = (harness.handle(), harness.handle());
    let judged = |handle: &dyn MembershipStore, incarnation, now_ms| {
        handle
            .judge_offer(PHONE, incarnation, 2, now_ms)
            .expect("a count")
    };
    let counted = |number, offered_ms| Judging::Counted {
        number,
        offered_ms,
        fresh: false,
    };
    let waiting = offer_for_a_proof(&store, PHONE, "n1", 5_000, 100);
    assert_eq!(judged(&store, waiting.incarnation, 200), counted(1, 100));
    assert_eq!(
        offer_for_a_proof(&other, PHONE, "n1", 5_000, 200),
        waiting,
        "a repeated join is offered it again"
    );
    assert_eq!(judged(&other, waiting.incarnation, 300), counted(2, 100));
    assert_eq!(held(&store, PHONE).offer.map(|offer| offer.judged), Some(2));
    assert_eq!(
        judged(&store, waiting.incarnation + 1, 300),
        Judging::Nothing
    );
    assert!(
        held(&store, PHONE).offer.is_some(),
        "another incarnation's proof ends nothing"
    );
    assert_eq!(judged(&store, waiting.incarnation, 400), Judging::Nothing);
    assert_eq!(
        held(&other, PHONE),
        Membership::default(),
        "the one past the bound ended the offer"
    );
    let alice = delegation("alice", 50_000);
    assert_eq!(
        admit_as(&other, PHONE, waiting.incarnation, 1, &alice, 500),
        Admission::Fenced { current: None }
    );

    let next = offer_for_a_proof(&store, PHONE, "n2", 5_000, 600);
    assert_eq!(judged(&store, next.incarnation, 700), counted(1, 600));
    assert!(matches!(
        admit_as(&store, PHONE, next.incarnation, 1, &alice, 800),
        Admission::Confirmed { .. }
    ));
    assert_eq!(
        judged(&other, next.incarnation, 900),
        Judging::Nothing,
        "a member waits for no proof"
    );
    let plain = offer(&store, OTHER, "n1", 900);
    assert_eq!(
        store
            .judge_offer(OTHER, plain.incarnation, 2, 900)
            .expect("a count"),
        Judging::Nothing,
        "an offer no proof was announced for waits for none"
    );
    assert!(held(&store, OTHER).offer.is_some());

    let anew = Join {
        nonce: "n3",
        joining: Joining::FreshProof,
        credential: None,
    };
    let fresh = |handle: &dyn MembershipStore, now_ms| match handle
        .offer_as(PHONE, &anew, 5_000, now_ms)
        .expect("a join is answered")
    {
        Joined::Offered(offered) => offered.incarnation,
        Joined::Held => panic!("a join that brings no credential was refused for it"),
    };
    let incarnation = fresh(&store, 1_000);
    assert_eq!(
        fresh(&other, 1_100),
        incarnation,
        "a repeated join is offered it again"
    );
    assert_eq!(
        admit(&store, PHONE, incarnation, 1, 1_100),
        Admission::Unproved
    );
    assert_eq!(
        judged(&other, incarnation, 1_200),
        Judging::Counted {
            number: 1,
            offered_ms: 1_000,
            fresh: true,
        },
        "whoever judges is told that a new authentication was announced, and when the offer was made"
    );
}

/// A join of `member` with `nonce` that brings `credential`, answered at `now_ms`.
fn joins_with(
    store: &impl MembershipStore,
    member: &str,
    nonce: &str,
    credential: &str,
    now_ms: u64,
) -> Joined {
    let join = Join {
        nonce,
        joining: Joining::Exchange,
        credential: Some(credential),
    };
    store
        .offer_as(member, &join, TERMS.provisional_ms, now_ms)
        .expect("a join is answered")
}

/// What the exchange of `member` under `incarnation` that brings `credential` is answered at
/// `now_ms`.
fn admits_with(
    store: &impl MembershipStore,
    member: &str,
    incarnation: u64,
    credential: &str,
    now_ms: u64,
) -> Admission {
    let exchange = Exchange {
        incarnation,
        mark: 1,
        credential: Some(credential),
        delegation: None,
    };
    store
        .admit_as(member, &exchange, TERMS, now_ms)
        .expect("an exchange is judged")
}

/// ADR 0113, D4 (amended 2026-12-27): the credential a name was joined with holds it while the offer
/// stands, and while the member the offer became does, against a join and an exchange that bring
/// another one, for every handle. It ends with them, so a name whose join nothing confirmed is
/// another's once the offer ran out, and so is one whose member was revoked. Red where the
/// credential is kept apart from the membership (nothing ever frees the name), or is not read.
pub fn a_name_is_held_by_its_credential_while_its_offer_or_its_member_stands(
    harness: &impl MembershipHarness,
) {
    let store = harness.handle();
    let other = harness.handle();
    let refuses_b = |incarnation, now_ms| {
        assert_eq!(
            joins_with(&other, PHONE, "n9", "key-b", now_ms),
            Joined::Held,
            "a join that brings another credential at {now_ms}"
        );
        assert_eq!(
            admits_with(&other, PHONE, incarnation, "key-b", now_ms),
            Admission::Held,
            "an exchange that brings another credential at {now_ms}"
        );
        assert_eq!(
            held(&other, PHONE).holder(now_ms),
            Holder::Credential(&other.credential_entry("key-a")),
            "who holds the name at {now_ms}"
        );
    };
    let offered = |joined| match joined {
        Joined::Offered(offered) => offered,
        Joined::Held => panic!("nothing that stands holds the name"),
    };

    let first = offered(joins_with(&store, PHONE, "n1", "key-a", 100));
    refuses_b(first.incarnation, 200);
    assert_eq!(
        offered(joins_with(&store, PHONE, "n1", "key-a", 200)),
        first,
        "a join refused changes nothing of the offer"
    );
    assert!(matches!(
        admits_with(&store, PHONE, first.incarnation, "key-a", 300),
        Admission::Confirmed { .. }
    ));
    refuses_b(first.incarnation, 1_299);
    assert_eq!(
        admits_with(&store, PHONE, first.incarnation, "key-a", 1_299),
        Admission::Current { mark: 1 }
    );

    // The member ran out, whether or not a sweep removed it, and the name is the next one's.
    assert_eq!(held(&other, PHONE).holder(2_299), Holder::Nobody);
    let unconfirmed = offered(joins_with(&other, PHONE, "n2", "key-b", 2_299));
    assert_eq!(
        admits_with(&store, PHONE, first.incarnation, "key-a", 2_300),
        Admission::Held
    );

    // No exchange confirmed that join: once its offer ran out it holds nothing either.
    let swept = unconfirmed.expires_ms;
    store.end_expired(swept, 10).expect("a sweep");
    assert_eq!(
        held(&store, PHONE),
        Membership::default(),
        "nothing of a name is kept past its membership"
    );
    let third = offered(joins_with(&store, PHONE, "n3", "key-a", swept));
    assert!(matches!(
        admits_with(&store, PHONE, third.incarnation, "key-a", swept),
        Admission::Confirmed { .. }
    ));
    refuses_b(third.incarnation, swept);
    store
        .end_revoked(Revocation::Instance(PHONE))
        .expect("a revocation");
    offered(joins_with(&other, PHONE, "n4", "key-b", swept));
}

/// Where every member is to act for a person (ADR 0116, the amendment of 2026-12-27), an exchange
/// that makes a member that acts for nobody, or renews one made before that was asked, is fenced
/// and writes nothing; a member that acts for a person stands as ever. Red if an instance goes on
/// for nobody because it was a member already.
pub fn a_member_acts_for_a_person_where_a_proof_is_required(harness: &impl MembershipHarness) {
    let store = harness.handle();
    let required = Terms {
        proof_required: true,
        ..TERMS
    };
    let asks = |member: &str, incarnation: u64, now_ms: u64| {
        store
            .admit(member, incarnation, 5, required, now_ms)
            .expect("an exchange is judged")
    };

    let offered = offer(&store, PHONE, "n1", 100);
    let waiting = held(&store, PHONE);
    assert_eq!(
        asks(PHONE, offered.incarnation, 200),
        Admission::Fenced { current: None }
    );
    assert_eq!(held(&store, PHONE), waiting, "nothing is written");
    assert!(matches!(
        admit(&store, PHONE, offered.incarnation, 1, 200),
        Admission::Confirmed { .. }
    ));
    let nobodys = held(&store, PHONE);
    assert_eq!(
        asks(PHONE, offered.incarnation, 300),
        Admission::Fenced {
            current: Some(offered.incarnation)
        }
    );
    assert_eq!(held(&store, PHONE), nobodys, "nothing is written");

    let waiting = offer_for_a_proof(&store, PHONE, "n2", 1_000, 300);
    let bound = delegation("alice", 9_000);
    let exchange = Exchange {
        incarnation: waiting.incarnation,
        mark: 1,
        credential: None,
        delegation: Some(&bound),
    };
    assert!(matches!(
        store
            .admit_as(PHONE, &exchange, required, 400)
            .expect("an exchange is judged"),
        Admission::Confirmed { .. }
    ));
    assert_eq!(
        asks(PHONE, waiting.incarnation, 500),
        Admission::Current { mark: 5 }
    );
}

/// ADR 0116, the amendment of 2026-12-28 (docs/formal/PersonAddresses.tla): an envelope is kept only
/// for the one its address named ([`Append::addressed`]). Whoever signs in at the same instance has
/// the same name for it, so the incarnation alone does not say that they are the one an address was
/// given for: a session that was told of the new incarnation writes for it, and so does one that
/// was told of none. What is addressed to another, to nobody where somebody stands, to somebody
/// where nobody does, or to an instance without saying for whom, is let go as one written for an
/// ended incarnation is, noted for the session that sent it under number `0`. Red if the store
/// judges by the incarnation alone.
pub fn an_envelope_is_kept_for_the_one_it_was_addressed_to_alone(harness: &impl MembershipHarness) {
    let store = harness.handle();
    let another = harness.handle();
    let lease = granted(store.acquire("room", "a", 60_000, 0));
    let nobodys = joined(&store, PHONE, "n1", 0);
    let alices = joined_as(&store, OTHER, "n1", &delegation("alice", 50_000), 0);
    let person = |subject| Addressee::Behind(Behind::Person(tag(subject)));
    let nobody = Addressee::Behind(Behind::Nobody);
    let cases = [
        (OTHER, Some(alices), person("alice"), true),
        (OTHER, None, person("alice"), true),
        (OTHER, Some(alices), person("bob"), false),
        (OTHER, None, person("bob"), false),
        (OTHER, Some(alices), nobody, false),
        (OTHER, Some(alices), Addressee::Unsaid, false),
        (OTHER, None, Addressee::Unsaid, false),
        (OTHER, Some(alices), Addressee::Incarnation, true),
        (PHONE, Some(nobodys), nobody, true),
        (PHONE, None, nobody, true),
        (PHONE, Some(nobodys), person("alice"), false),
        (THIRD, None, person("alice"), false),
        (THIRD, None, nobody, false),
    ];
    let envelopes: Vec<Vec<u8>> = (0..cases.len())
        .map(|case| case.to_string().into_bytes())
        .collect();
    let appends: Vec<Append<'_>> = cases
        .iter()
        .zip(&envelopes)
        .map(|(&(client, under, addressed, _), envelope)| Append {
            client,
            incarnation: "00112233445566778899aabbccddeeff",
            sender: Some("room"),
            under,
            addressed,
            envelope,
            blobs: &[],
        })
        .collect();
    let written = store
        .write(
            "room",
            &Write {
                now_ms: 100,
                outbox: &appends,
                ..Write::put(b"one", None, 0, lease.fence)
            },
        )
        .expect("a run that sends to each");
    for ((kept, case), envelope) in written.appended.iter().zip(&cases).zip(&envelopes) {
        assert_eq!(kept.is_some(), case.3, "{case:?}, {envelope:?}");
    }
    let refused: Vec<(&str, u64, &[u8])> = cases
        .iter()
        .zip(&envelopes)
        .filter(|(case, _)| !case.3)
        .map(|(case, envelope)| (case.0, 0, envelope.as_slice()))
        .collect();
    let notes = another.notes("room").expect("the sender's notes");
    assert_eq!(
        notes
            .iter()
            .map(|note| (note.client.as_str(), note.number, note.envelope.as_slice()))
            .collect::<Vec<_>>(),
        refused,
        "each is told to the session that sent it"
    );
    assert_eq!(
        another.outbox(THIRD).expect("reading an outbox"),
        None,
        "and nothing is opened for an instance that is no member"
    );
}

/// ADR 0116, the amendment of 2026-12-28: a store keeps one secret for the tags of its addresses, the
/// first it is given, which every handle reads and which stays when its bytes are sealed again. The
/// write that keeps it ends every member, whoever it acts for: what their outboxes hold was
/// addressed by a build that did not say for whom. Red if a second process puts another in its
/// place, which no address made before would then name, if a member of before still stands, or if
/// giving one again ends whoever joined since.
pub fn the_first_secret_for_addresses_ends_every_member_and_stays(
    harness: &impl MembershipHarness,
) {
    let store = harness.handle();
    let other = harness.handle();
    let nobodys = joined(&store, PHONE, "n1", 100);
    let alices = joined_as(&store, OTHER, "n1", &delegation("alice", 50_000), 100);
    let gone = joined(&store, THIRD, "n1", 1_200);
    store
        .end_revoked(Revocation::Instance(THIRD))
        .expect("a revocation");
    assert_eq!(store.address_secret().expect("reading the secret"), None);

    assert_eq!(
        store.keep_address_secret(b"first").expect("a secret"),
        AddressSecret {
            secret: b"first".to_vec(),
            ended: in_entry_order(vec![
                revoked(&store, PHONE, nobodys),
                revoked(&store, OTHER, alices),
            ]),
        },
        "one a revocation ended before is not told again"
    );
    for (member, incarnation) in [(PHONE, nobodys), (OTHER, alices)] {
        assert_eq!(
            admit(&other, member, incarnation, 1, 1_200),
            Admission::Fenced { current: None },
            "{member} joins again"
        );
    }
    let mut swept = store.end_expired(0, 10).expect("a sweep");
    swept.sort_by_key(|a| a.incarnation);
    assert_eq!(
        swept,
        [
            ended(&store, PHONE, nobodys),
            ended(&store, OTHER, alices),
            ended(&store, THIRD, gone)
        ],
        "and the sweep tells whoever holds something of them"
    );

    joined_as(&store, OTHER, "n2", &delegation("alice", 50_000), 1_300);
    assert_eq!(
        other.keep_address_secret(b"second").expect("a secret"),
        AddressSecret {
            secret: b"first".to_vec(),
            ended: Vec::new(),
        }
    );
    assert_eq!(
        other.address_secret().expect("reading the secret"),
        Some(b"first".to_vec())
    );
    assert!(
        held(&store, OTHER).member.is_some(),
        "whoever came since stays"
    );
    assert!(
        !store
            .reseal_address_secret(b"second", b"third")
            .expect("sealing again"),
        "bytes the store does not hold are not replaced"
    );
    assert!(store
        .reseal_address_secret(b"first", b"third")
        .expect("sealing again"));
    assert_eq!(
        other.address_secret().expect("reading the secret"),
        Some(b"third".to_vec())
    );
    assert!(held(&store, OTHER).member.is_some(), "it ends nobody");
}

/// The name and the two values of the functions that settle one.
const NAME: &str = "identity.issuer";
const FIRST: &str = "https://id.example/a";
const SECOND: &str = "https://id.example/b";

fn settle(
    store: &impl MembershipStore,
    value: &str,
    machines: &[&str],
    replaces: Option<&str>,
) -> Settlement {
    store
        .settle(&[Settling {
            name: NAME,
            value,
            machines,
            changes: Changes::OnPurpose { replaces },
        }])
        .expect("a start is judged")
}

fn kept() -> Settlement {
    Settlement::Kept { ended: Vec::new() }
}

fn refused(held: &str) -> Settlement {
    Settlement::Refused {
        name: NAME.to_string(),
        held: held.to_string(),
    }
}

/// ADR 0116, the amendment of 2026-12-27: a value of the deployment that is settled. Red if a
/// server that says another is taken, if a refused start leaves one of its values behind, if a
/// mistyped value nothing was made under cannot be corrected, or if a value replaced on purpose
/// leaves somebody acting for a person who was proved under the one before.
pub fn a_settled_value_is_changed_by_its_own_before_it_is_used_and_by_name_after(
    harness: &impl MembershipHarness,
) {
    let store = harness.handle();
    let other = harness.handle();
    let machine = store.machine().to_string();
    let own: &[&str] = &[&machine];
    let desk: &[&str] = &["desk"];

    assert_eq!(settle(&store, FIRST, own, None), kept());
    assert_eq!(settle(&other, SECOND, desk, None), refused(FIRST));
    // Nothing was made under it: the server it was settled for says another, and back.
    assert_eq!(settle(&other, SECOND, own, None), kept());
    assert_eq!(settle(&store, FIRST, own, None), kept());
    // Settled for another server too, it is no longer one server's to change unsaid.
    assert_eq!(settle(&other, FIRST, desk, None), kept());
    assert_eq!(settle(&store, SECOND, own, None), refused(FIRST));

    // All of a start is kept, or none: the name it brought first is free yet.
    let subject = |value| Settling {
        name: "identity.subject",
        value,
        machines: desk,
        changes: Changes::OnPurpose { replaces: None },
    };
    let another = Settling {
        name: NAME,
        value: SECOND,
        machines: desk,
        changes: Changes::OnPurpose { replaces: None },
    };
    assert_eq!(
        store
            .settle(&[subject("oid"), another])
            .expect("a start is judged"),
        refused(FIRST)
    );
    assert_eq!(
        store.settle(&[subject("sub")]).expect("a start is judged"),
        kept()
    );

    let both: &[&str] = &[&machine, "desk"];
    let nobodys = joined(&store, PHONE, "n1", 100);
    assert_eq!(
        settle(&store, SECOND, both, None),
        kept(),
        "a member that acts for nobody was proved under nothing"
    );
    let proved = joined_as(&store, OTHER, "n1", &delegation("alice", 9_000), 100);
    assert_eq!(settle(&other, FIRST, both, None), refused(SECOND));
    assert_eq!(settle(&other, FIRST, both, Some(FIRST)), refused(SECOND));
    let replaced = settle(&other, FIRST, both, Some(SECOND));
    assert_eq!(
        replaced,
        Settlement::Kept {
            ended: vec![revoked(&store, OTHER, proved)]
        }
    );
    assert_eq!(
        store.end_expired(0, 10).expect("a sweep"),
        [ended(&store, OTHER, proved)],
        "the next sweep finds who was ended, and tells the sessions that bind them"
    );
    assert_eq!(
        held(&store, PHONE).member.map(|member| member.incarnation),
        Some(nobodys)
    );
    // The same start again changes nothing, and neither does it end whoever came since.
    joined_as(&store, OTHER, "n2", &delegation("alice", 9_000), 200);
    assert_eq!(settle(&store, FIRST, both, Some(SECOND)), kept());
    assert!(held(&other, OTHER).member.is_some());
    store
        .end_revoked(Revocation::Instance(OTHER))
        .expect("a revocation");

    // A session is made under it as well.
    let lease = granted(store.acquire("room", "a", 60_000, 0));
    store
        .write("room", &Write::put(b"one", None, 0, lease.fence))
        .expect("a session's first write");
    assert_eq!(settle(&store, SECOND, both, None), refused(FIRST));
    assert_eq!(settle(&store, SECOND, both, Some(FIRST)), kept());
}

/// ADR 0117, point 10 of the amendment of 2026-12-27: the most instances a session was made to hold
/// is settled as a number that only grows while a session of its machine is kept. Red if a server
/// that takes fewer starts over such a session, which it could not load, or if a member or a fact
/// alone holds the number up.
pub fn a_number_settled_as_the_most_shrinks_only_where_no_session_is_kept(
    harness: &impl MembershipHarness,
) {
    let store = harness.handle();
    let other = harness.handle();
    let machine = store.machine().to_string();
    let most = |store: &_, value: &str| {
        MembershipStore::settle(
            store,
            &[Settling {
                name: NAME,
                value,
                machines: &[&machine],
                changes: Changes::Upwards,
            }],
        )
        .expect("a start is judged")
    };
    assert_eq!(most(&store, "9"), kept());
    let proved = joined_as(&store, OTHER, "n1", &delegation("alice", 9_000), 100);
    assert_eq!(most(&other, "4"), kept(), "no session was made under it");
    let lease = granted(store.acquire("room", "a", 60_000, 0));
    let made = store
        .write("room", &Write::put(b"one", None, 0, lease.fence))
        .expect("a session's first write");
    assert_eq!(most(&other, "10"), kept(), "a greater one, unsaid");
    assert_eq!(most(&store, "9"), refused("10"));
    assert_eq!(most(&store, "10"), kept());
    assert_eq!(
        held(&store, OTHER).member.map(|member| member.incarnation),
        Some(proved),
        "and it ends nobody"
    );
    store
        .write("room", &Write::delete(made.version, lease.fence))
        .expect("the session ends");
    assert_eq!(most(&store, "9"), kept(), "nothing is made under it now");
}

/// ADR 0116, the amendment of 2026-12-27: what a session said stays under the value it was said
/// under when the session is gone. Red if the journal is not asked, or asked by another name than
/// the one its entries are kept under.
pub fn a_settled_value_holds_while_a_fact_was_said_under_it(harness: &impl MembershipHarness) {
    let store = harness.handle();
    let machine = store.machine().to_string();
    let own: &[&str] = &[&machine];
    assert_eq!(settle(&store, FIRST, own, None), kept());
    let lease = granted(store.acquire("room", "a", 60_000, 0));
    let said = [Fact {
        schema: "said",
        revision: 1,
        data: FactData::Bytes(b"one"),
        valid_ms: None,
        actor: None,
        read: &[],
        blobs: &[],
    }];
    let written = store
        .write(
            "room",
            &Write {
                journal: Some(Journal {
                    machine: &machine,
                    facts: &said,
                }),
                ..Write::put(b"one", None, 0, lease.fence)
            },
        )
        .expect("a write that says a fact");
    store
        .write("room", &Write::delete(written.version, lease.fence))
        .expect("the session is removed");
    assert_eq!(settle(&store, SECOND, own, None), refused(FIRST));
    assert_eq!(settle(&store, SECOND, own, Some(FIRST)), kept());
}
