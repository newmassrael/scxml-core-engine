// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The subscriptions of the members of an open machine, as a server holds them (ADR 0152, D3 and
//! D8; docs/formal/Subscriptions.tla).
//!
//! A subscription is a record of the membership (ADR 0113, D4): the incarnation of an instance, a
//! number the instance gives it, and the value it names, a published value of a session of a
//! machine and the viewer whose value it is. What the store holds of them follows four rules:
//!
//! * **A number is made once.** An instance numbers its subscriptions in rising order within its
//!   incarnation, and the store keeps the highest number made. A subscribe of a number it holds
//!   live, for the same value, writes nothing ([`Subscribing::Held`]): it is a repeat of the
//!   request that made it. A number at or below the highest that names no live subscription, or
//!   names another value, is refused ([`Subscribing::Used`]), so a repeat that arrives after its
//!   subscription ended does not start it again.
//! * **No subscription is made past the bound** (`max_subscriptions`, D8): the number is refused
//!   ([`Subscribing::Full`]), and counted as made, so a repeat of it is refused too; a live one
//!   is never put out to make room.
//! * **An end raises the highest number too**, so an end that arrives before the subscribe it ends
//!   leaves nothing for that subscribe to make.
//! * **The subscriptions end with their incarnation.** Only an incarnation the store holds
//!   standing makes or keeps one, and what the store holds of an incarnation that ended is read as
//!   nothing ([`Subscribing::Fenced`]) and dropped where the store ends it. What is forgotten
//!   together is dropped together: a change of person is a change of incarnation (ADR 0116, D6),
//!   and takes its subscriptions with it.
//!
//! An incarnation is a number of the store's counter, so it names one member alone, and the
//! records are kept by it.

use crate::membership::MembershipStore;
use crate::Failure;

/// What a subscription names: the machine and the key of the session (none, the empty key, for a
/// machine that keeps one session), the value, and the viewer whose value it is, the empty text
/// for a value every subscriber is given the same.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Named<'a> {
    pub machine: &'a str,
    pub key: &'a str,
    pub value: &'a str,
    pub viewer: &'a str,
    /// What a store that wraps another and seals what it keeps (ADR 0109, D8) keeps the names in,
    /// sealed, where the key and the viewer are entries; empty for names given in the clear. No
    /// store compares it ([`Self::is_named_by`]).
    pub sealed: &'a [u8],
}

impl<'a> Named<'a> {
    /// The value `value` of `viewer`, of the session `key` of `machine`, named in the clear.
    pub const fn new(machine: &'a str, key: &'a str, value: &'a str, viewer: &'a str) -> Self {
        Self {
            machine,
            key,
            value,
            viewer,
            sealed: &[],
        }
    }

    /// Whether `other` names the same value: the machine, the key, the value and the viewer.
    pub fn is_named_by(&self, other: &Named<'_>) -> bool {
        self.machine == other.machine
            && self.key == other.key
            && self.value == other.value
            && self.viewer == other.viewer
    }
}

/// A live subscription, as the store holds it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Subscription {
    /// The number its instance gave it.
    pub number: u64,
    pub machine: String,
    pub key: String,
    pub value: String,
    pub viewer: String,
    /// The bytes its subscribe gave beside the names ([`Named::sealed`]).
    pub sealed: Vec<u8>,
}

impl Subscription {
    /// What it names.
    pub fn named(&self) -> Named<'_> {
        Named {
            machine: &self.machine,
            key: &self.key,
            value: &self.value,
            viewer: &self.viewer,
            sealed: &self.sealed,
        }
    }
}

/// How the store judged a subscribe ([`SubscriptionStore::subscribe`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Subscribing {
    /// The subscription was made, and its number is the highest made.
    Made,
    /// The number names a live subscription of the same value: nothing was written.
    Held,
    /// The number names a live subscription of another value, or is at or below the highest made
    /// and names none: nothing was written.
    Used,
    /// As many subscriptions are live as the bound allows: none was made, and the number counts
    /// as made.
    Full,
    /// The store holds no such incarnation standing: nothing was written.
    Fenced,
}

/// The subscriptions of the members of open machines (ADR 0152, D3), kept beside the members whose
/// incarnations they belong to. Every method is one transaction.
pub trait SubscriptionStore: MembershipStore {
    /// Judge the subscribe of `member` under `incarnation` numbered `number`, naming `named`,
    /// with at most `max_subscriptions` live, at `now_ms`, by the rules of the module, and write
    /// what it makes.
    fn subscribe(
        &self,
        member: &str,
        incarnation: u64,
        number: u64,
        named: Named<'_>,
        max_subscriptions: u64,
        now_ms: u64,
    ) -> Result<Subscribing, Failure>;

    /// End the subscription numbered `number` of `member` under `incarnation`, at `now_ms`, and
    /// answer whether one was live. The highest number made rises to `number` when it is below,
    /// whether or not one was. Nothing is written for an incarnation that does not stand.
    fn unsubscribe(
        &self,
        member: &str,
        incarnation: u64,
        number: u64,
        now_ms: u64,
    ) -> Result<bool, Failure>;

    /// The live subscriptions of `member` under `incarnation` at `now_ms`, in the order of their
    /// numbers; none for an incarnation that does not stand.
    fn subscriptions(
        &self,
        member: &str,
        incarnation: u64,
        now_ms: u64,
    ) -> Result<Vec<Subscription>, Failure>;

    /// Up to `limit` live subscriptions of every member, each with its incarnation, in the order
    /// of their incarnations and of their numbers within one, after the one `after` names (its
    /// incarnation and its number), or from the first when it is `None`. A re-seal pass goes
    /// through them.
    fn subscribed_after(
        &self,
        after: Option<(u64, u64)>,
        limit: usize,
    ) -> Result<Vec<(u64, Subscription)>, Failure>;

    /// Replace the [`Subscription::sealed`] bytes of the subscription numbered `number` of
    /// `incarnation` with `sealed` when they are `held`, every other field kept, and answer whether
    /// it did: `false`, writing nothing, when none is live under the number or it holds others.
    fn reseal_subscription(
        &self,
        incarnation: u64,
        number: u64,
        held: &[u8],
        sealed: &[u8],
    ) -> Result<bool, Failure>;
}

/// The decisions of the subscriptions, written once for every store, as the crate's rules of the
/// leases are.
pub(crate) mod rules {
    use super::{Named, Subscribing, Subscription};

    /// What a subscribe is to write, decided before anything is written.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub(crate) struct Judged {
        pub(crate) answer: Subscribing,
        /// The highest number made after it, when it moves.
        pub(crate) highest: Option<u64>,
        /// Whether the subscription is made.
        pub(crate) make: bool,
    }

    /// Judge a subscribe numbered `number` naming `named`, of an incarnation that stands when
    /// `standing`, whose highest number made is `highest`, whose live subscription of the same
    /// number is `held`, and of which `live` are live, under `max_subscriptions`.
    pub(crate) fn subscribe(
        standing: bool,
        highest: u64,
        held: Option<&Subscription>,
        live: u64,
        number: u64,
        named: Named<'_>,
        max_subscriptions: u64,
    ) -> Judged {
        let refused = |answer| Judged {
            answer,
            highest: None,
            make: false,
        };
        if !standing {
            return refused(Subscribing::Fenced);
        }
        if let Some(held) = held {
            return refused(if held.named().is_named_by(&named) {
                Subscribing::Held
            } else {
                Subscribing::Used
            });
        }
        if number <= highest {
            return refused(Subscribing::Used);
        }
        if live >= max_subscriptions {
            return Judged {
                answer: Subscribing::Full,
                highest: Some(number),
                make: false,
            };
        }
        Judged {
            answer: Subscribing::Made,
            highest: Some(number),
            make: true,
        }
    }

    /// The highest number made after an end of `number` over `highest`.
    pub(crate) fn ended(highest: u64, number: u64) -> u64 {
        highest.max(number)
    }
}
