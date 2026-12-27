// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! What every implementation of [`SubscriptionStore`] is held to (ADR 0152, D3 and D8; module
//! [`subscriptions`](crate::subscriptions)).
//!
//! The contract is the documentation of [`SubscriptionStore`]; these functions are that
//! documentation as histories with the answers a store must give, each naming the part of
//! docs/formal/Subscriptions.tla it keeps. The two stores of this crate run them
//! (`tests/every_subscription_store_keeps_one_contract.rs`), and a store written elsewhere runs
//! the same functions from its own `#[test]`s, as with [`crate::conformance`].
//!
//! * [`a_number_is_made_once`]: a subscribe makes its number; a repeat of it writes nothing, and
//!   the same number naming another value is refused.
//! * [`a_number_at_or_below_the_highest_is_never_made_again`]: an ended number, and one below
//!   the highest made, is refused, and an end raises the highest even where it ended nothing.
//! * [`no_subscription_is_made_past_the_bound`]: at `max_subscriptions` a number is refused and
//!   counted as made, and none live is put out; an end makes room.
//! * [`subscriptions_end_with_their_incarnation`] (`Authorized`): an incarnation that ended,
//!   by a later confirmation, by its lease or by a revocation, holds no subscription and makes
//!   none.
//! * [`every_handle_reads_the_subscriptions`]: what one handle made another reads.
//! * [`what_seals_a_subscription_is_kept_beside_it_and_replaced_from_what_it_holds`]: what a store
//!   that wraps another gives beside the names is kept, tells no two subscriptions apart, and is
//!   replaced from what it is alone, as a re-seal pass does.
//!
//! Each function needs a harness whose store holds nothing when it starts. The clock is the one
//! the functions give; nothing here waits on time. A failed expectation panics, as a test's does.

use crate::membership::{Admission, MembershipStore, Revocation, Terms};
use crate::subscriptions::{Named, Subscribing, Subscription, SubscriptionStore};

/// What gives the functions of this module their store.
pub trait SubscriptionHarness {
    type Store: SubscriptionStore;

    /// Another handle on the one store this harness holds: it sees everything every other handle
    /// wrote. For a store in a database, a connection of its own, as a second process would have.
    fn handle(&self) -> Self::Store;
}

/// The terms the functions hold members to: a member is provisional for a second; four stand at
/// most.
const TERMS: Terms = Terms {
    lease_ms: 10_000,
    provisional_ms: 1_000,
    max_members: 4,
    proof_required: false,
};

/// The name of an instance of one open machine.
const PHONE: &str = "phone/a1";

/// The bound the functions hold an incarnation's subscriptions to, but where they say otherwise.
const MAX: u64 = 4;

/// The value `board` of the session `r1` of the machine `rooms`.
const BOARD: Named<'static> = Named::new("rooms", "r1", "board", "");

/// The value `tasks` of the same session.
const TASKS: Named<'static> = Named::new("rooms", "r1", "tasks", "");

/// The incarnation `member` is a member under once a join with `nonce` at `now_ms` and the
/// exchange that names its offer at the same moment confirmed it.
fn joined(store: &impl MembershipStore, member: &str, nonce: &str, now_ms: u64) -> u64 {
    let offered = store
        .offer(member, nonce, TERMS.provisional_ms, now_ms)
        .expect("a join is answered");
    match store
        .admit(member, offered.incarnation, 1, TERMS, now_ms)
        .expect("confirming an offer")
    {
        Admission::Confirmed { .. } => offered.incarnation,
        other => panic!("the offer of {member} at {now_ms} was not confirmed: {other:?}"),
    }
}

fn subscribe(
    store: &impl SubscriptionStore,
    incarnation: u64,
    number: u64,
    named: Named<'_>,
    now_ms: u64,
) -> Subscribing {
    store
        .subscribe(PHONE, incarnation, number, named, MAX, now_ms)
        .expect("a subscribe is judged")
}

/// The numbers of the live subscriptions of [`PHONE`] under `incarnation` at `now_ms`.
fn numbers(store: &impl SubscriptionStore, incarnation: u64, now_ms: u64) -> Vec<u64> {
    store
        .subscriptions(PHONE, incarnation, now_ms)
        .expect("a read")
        .iter()
        .map(|held| held.number)
        .collect()
}

/// A subscribe makes its number, and the live subscriptions are read in the order of their
/// numbers, each naming what it was made for; a repeat of one writes nothing, and the same number
/// naming another value is refused.
pub fn a_number_is_made_once(harness: &impl SubscriptionHarness) {
    let store = harness.handle();
    let incarnation = joined(&store, PHONE, "n", 0);
    assert_eq!(
        subscribe(&store, incarnation, 2, BOARD, 10),
        Subscribing::Made
    );
    assert_eq!(
        subscribe(&store, incarnation, 2, BOARD, 20),
        Subscribing::Held
    );
    assert_eq!(
        subscribe(&store, incarnation, 2, TASKS, 30),
        Subscribing::Used
    );
    assert_eq!(
        subscribe(&store, incarnation, 3, TASKS, 40),
        Subscribing::Made
    );
    assert_eq!(
        store.subscriptions(PHONE, incarnation, 50).expect("a read"),
        vec![
            Subscription {
                number: 2,
                machine: "rooms".to_string(),
                key: "r1".to_string(),
                value: "board".to_string(),
                viewer: String::new(),
                sealed: Vec::new(),
            },
            Subscription {
                number: 3,
                machine: "rooms".to_string(),
                key: "r1".to_string(),
                value: "tasks".to_string(),
                viewer: String::new(),
                sealed: Vec::new(),
            },
        ]
    );
}

/// A number ended is never made again, nor one below the highest made; an end of a number never
/// made raises the highest to it, so a subscribe that arrives after the end that was to end it
/// makes nothing.
pub fn a_number_at_or_below_the_highest_is_never_made_again(harness: &impl SubscriptionHarness) {
    let store = harness.handle();
    let incarnation = joined(&store, PHONE, "n", 0);
    assert_eq!(
        subscribe(&store, incarnation, 1, BOARD, 10),
        Subscribing::Made
    );
    assert!(store
        .unsubscribe(PHONE, incarnation, 1, 20)
        .expect("an end"));
    assert_eq!(
        subscribe(&store, incarnation, 1, BOARD, 30),
        Subscribing::Used
    );
    assert!(!store
        .unsubscribe(PHONE, incarnation, 5, 40)
        .expect("an end of a number never made"));
    assert_eq!(
        subscribe(&store, incarnation, 5, BOARD, 50),
        Subscribing::Used
    );
    assert_eq!(
        subscribe(&store, incarnation, 3, BOARD, 60),
        Subscribing::Used
    );
    assert_eq!(
        subscribe(&store, incarnation, 6, BOARD, 70),
        Subscribing::Made
    );
    assert_eq!(numbers(&store, incarnation, 80), vec![6]);
}

/// At `max_subscriptions` live, a new number is refused and counted as made, so its repeat is
/// refused too, and no live subscription is put out; an end makes room for the next number.
pub fn no_subscription_is_made_past_the_bound(harness: &impl SubscriptionHarness) {
    let store = harness.handle();
    let incarnation = joined(&store, PHONE, "n", 0);
    let at_two = |number: u64, now_ms: u64| {
        store
            .subscribe(PHONE, incarnation, number, BOARD, 2, now_ms)
            .expect("a subscribe is judged")
    };
    assert_eq!(at_two(1, 10), Subscribing::Made);
    assert_eq!(at_two(2, 20), Subscribing::Made);
    assert_eq!(at_two(3, 30), Subscribing::Full);
    assert_eq!(at_two(3, 40), Subscribing::Used);
    assert_eq!(numbers(&store, incarnation, 50), vec![1, 2]);
    assert!(store
        .unsubscribe(PHONE, incarnation, 1, 60)
        .expect("an end"));
    assert_eq!(at_two(4, 70), Subscribing::Made);
    assert_eq!(numbers(&store, incarnation, 80), vec![2, 4]);
}

/// `Authorized`: an incarnation that ended holds no subscription and makes none, whether a later
/// confirmation ended it, its lease ran out or a revocation ended it; the next incarnation of the
/// same instance starts with none and numbers from the start.
pub fn subscriptions_end_with_their_incarnation(harness: &impl SubscriptionHarness) {
    let store = harness.handle();
    // A later confirmation ends the incarnation before it.
    let first = joined(&store, PHONE, "n1", 0);
    assert_eq!(subscribe(&store, first, 1, BOARD, 10), Subscribing::Made);
    let second = joined(&store, PHONE, "n2", 20);
    assert!(numbers(&store, first, 30).is_empty());
    assert_eq!(subscribe(&store, first, 2, BOARD, 40), Subscribing::Fenced);
    assert!(!store
        .unsubscribe(PHONE, first, 1, 50)
        .expect("an end under an incarnation that ended"));
    assert!(numbers(&store, second, 60).is_empty());
    assert_eq!(subscribe(&store, second, 1, BOARD, 70), Subscribing::Made);
    // A lease that ran out ends it, swept or not.
    let lapsed = 70 + TERMS.provisional_ms;
    assert!(numbers(&store, second, lapsed).is_empty());
    assert_eq!(
        subscribe(&store, second, 2, BOARD, lapsed),
        Subscribing::Fenced
    );
    let ended = store.end_expired(lapsed, 8).expect("a sweep");
    assert_eq!(ended.len(), 1);
    // A revocation ends it.
    let third = joined(&store, PHONE, "n3", lapsed + 10);
    assert_eq!(
        subscribe(&store, third, 1, BOARD, lapsed + 20),
        Subscribing::Made
    );
    store
        .end_revoked(Revocation::Instance(PHONE))
        .expect("a revocation");
    assert!(numbers(&store, third, lapsed + 30).is_empty());
    assert_eq!(
        subscribe(&store, third, 2, BOARD, lapsed + 40),
        Subscribing::Fenced
    );
}

/// What one handle made another handle reads, and ends.
pub fn every_handle_reads_the_subscriptions(harness: &impl SubscriptionHarness) {
    let writer = harness.handle();
    let incarnation = joined(&writer, PHONE, "n", 0);
    assert_eq!(
        subscribe(&writer, incarnation, 1, BOARD, 10),
        Subscribing::Made
    );
    let reader = harness.handle();
    assert_eq!(numbers(&reader, incarnation, 20), vec![1]);
    assert_eq!(
        subscribe(&reader, incarnation, 1, BOARD, 30),
        Subscribing::Held
    );
    assert!(reader
        .unsubscribe(PHONE, incarnation, 1, 40)
        .expect("an end"));
    assert!(numbers(&writer, incarnation, 50).is_empty());
}

/// What a store that wraps another gives beside a subscription's names (ADR 0109, D8) is answered
/// with them, and is no part of what the subscription names: a repeat that gives other bytes is the
/// one held, with the bytes it holds. The live subscriptions of every member are listed in the order
/// of their incarnations and numbers, a page at a time, and the bytes of one are replaced from what
/// they are alone.
pub fn what_seals_a_subscription_is_kept_beside_it_and_replaced_from_what_it_holds(
    harness: &impl SubscriptionHarness,
) {
    let store = harness.handle();
    let sealed = |bytes: &'static [u8]| Named {
        sealed: bytes,
        ..BOARD
    };
    let first = joined(&store, PHONE, "n1", 0);
    let other = joined(&store, "phone/a2", "n2", 0);
    assert_eq!(
        subscribe(&store, first, 1, sealed(b"one"), 10),
        Subscribing::Made
    );
    assert_eq!(subscribe(&store, first, 2, BOARD, 10), Subscribing::Made);
    assert_eq!(
        store
            .subscribe("phone/a2", other, 1, sealed(b"of another"), MAX, 10)
            .expect("a subscribe is judged"),
        Subscribing::Made
    );
    assert_eq!(
        subscribe(&store, first, 1, sealed(b"again"), 20),
        Subscribing::Held,
        "other bytes beside the same names"
    );
    let beside = |number: u64| {
        store
            .subscriptions(PHONE, first, 30)
            .expect("a read")
            .into_iter()
            .find(|held| held.number == number)
            .map(|held| held.sealed)
    };
    assert_eq!(beside(1).as_deref(), Some(b"one".as_slice()));
    assert_eq!(beside(2).as_deref(), Some(b"".as_slice()));

    let mut listed: Vec<(u64, u64, Vec<u8>)> = Vec::new();
    loop {
        let after = listed
            .last()
            .map(|(incarnation, number, _)| (*incarnation, *number));
        let page = store.subscribed_after(after, 2).expect("a listing");
        assert!(page.len() <= 2, "a page past what was asked");
        if page.is_empty() {
            break;
        }
        listed.extend(
            page.into_iter()
                .map(|(incarnation, held)| (incarnation, held.number, held.sealed)),
        );
    }
    let mut every = vec![
        (first, 1, b"one".to_vec()),
        (first, 2, Vec::new()),
        (other, 1, b"of another".to_vec()),
    ];
    every.sort();
    assert_eq!(listed, every);

    let replace = |number: u64, held: &[u8]| {
        store
            .reseal_subscription(first, number, held, b"two")
            .expect("a replacement")
    };
    assert!(!replace(1, b"again"), "from bytes it does not hold");
    assert!(!replace(3, b""), "a number that is not live");
    assert_eq!(beside(1).as_deref(), Some(b"one".as_slice()));
    assert!(replace(1, b"one"));
    assert_eq!(beside(1).as_deref(), Some(b"two".as_slice()));
    assert_eq!(numbers(&store, first, 40), vec![1, 2]);
}
