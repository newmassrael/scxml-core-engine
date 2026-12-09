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
};

/// The name of an instance of one open machine.
const PHONE: &str = "phone/a1";

/// The bound the functions hold an incarnation's subscriptions to, but where they say otherwise.
const MAX: u64 = 4;

/// The value `board` of the session `r1` of the machine `rooms`.
const BOARD: Named<'static> = Named {
    machine: "rooms",
    key: "r1",
    value: "board",
    viewer: "",
};

/// The value `tasks` of the same session.
const TASKS: Named<'static> = Named {
    machine: "rooms",
    key: "r1",
    value: "tasks",
    viewer: "",
};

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
            },
            Subscription {
                number: 3,
                machine: "rooms".to_string(),
                key: "r1".to_string(),
                value: "tasks".to_string(),
                viewer: String::new(),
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
