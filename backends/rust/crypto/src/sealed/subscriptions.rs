// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The subscriptions of members (ADR 0152, D3), sealed (ADR 0109, D8).
//!
//! - A subscription is kept under its member's incarnation and its number, which name no one, with
//!   the names of the machine and of the value, the deployment's, in the clear, the session by the
//!   entry of its key and the viewer by the entry of its own ([`Sealed::digest_of`]; the empty text
//!   for a value every subscriber is given the same). The wrapped store compares those, so a repeat
//!   of a subscribe is known as one.
//! - Beside them is the record of `[machine, key, value, viewer, sealed]` (`STORE_SUBSCRIPTIONS`),
//!   bound to the incarnation and the number: a server reads by it which session and whose value it
//!   answers. A record moved to another subscription does not open, and what it opens to must have
//!   the names and the entries it is kept under.

use sce_forge_runtime::cbor::{read_bytes, read_text, write_array_head, write_bytes, write_text};
use sce_rust_session_store::{Failure, Named, Subscribing, Subscription, SubscriptionStore};
use zeroize::Zeroizing;

use super::{decoded, encoded, expect_items, Reseal, Resealed, SealError, Sealed};
use crate::cose::put;

/// The name the subscriptions of a `SubscriptionStore` are sealed for.
pub const STORE_SUBSCRIPTIONS: &str = "subscriptions";

/// How many subscriptions one page of a re-seal pass lists.
const PAGE: usize = 256;

/// What the subscription numbered `number` of `incarnation` is sealed for: the two, each as eight
/// bytes, most significant first.
fn binding(incarnation: u64, number: u64) -> [u8; 16] {
    let mut bound = [0; 16];
    bound[..8].copy_from_slice(&incarnation.to_be_bytes());
    bound[8..].copy_from_slice(&number.to_be_bytes());
    bound
}

/// The payload of `named`, with the bytes given beside it.
fn payload(named: Named<'_>) -> Zeroizing<Vec<u8>> {
    let names = [named.machine, named.key, named.value, named.viewer];
    let lengths = names.iter().map(|name| name.len()).sum::<usize>() + named.sealed.len();
    encoded(lengths + 54, |w| {
        put(write_array_head(w, 5));
        for name in names {
            put(write_text(w, name));
        }
        put(write_bytes(w, named.sealed));
    })
}

/// The subscription numbered `number` whose payload is `plaintext`.
fn subscription_of(number: u64, plaintext: &[u8]) -> Result<Subscription, SealError> {
    decoded(plaintext, |c| {
        expect_items(c, 5)?;
        let machine = read_text(c, None)?.to_string();
        let key = read_text(c, None)?.to_string();
        let value = read_text(c, None)?.to_string();
        let viewer = read_text(c, None)?.to_string();
        let sealed = read_bytes(c, None)?.to_vec();
        Ok(Subscription {
            number,
            machine,
            key,
            value,
            viewer,
            sealed,
        })
    })
}

impl<S> Sealed<S> {
    /// `held`, a subscription of `incarnation` in the wrapped store, opened, and refused when its
    /// record names another value than the one it is kept under.
    fn opened_subscription(
        &self,
        incarnation: u64,
        held: &Subscription,
    ) -> Result<Subscription, Failure> {
        let plaintext = self.open(
            STORE_SUBSCRIPTIONS,
            &binding(incarnation, held.number),
            &held.sealed,
        )?;
        let opened = subscription_of(held.number, &plaintext)?;
        if opened.machine != held.machine
            || opened.value != held.value
            || self.digest_of(&opened.key) != held.key
            || self.viewer_entry(&opened.viewer) != held.viewer
        {
            return Err(SealError::Refused.into());
        }
        Ok(opened)
    }
}

impl<S: SubscriptionStore> Sealed<S> {
    /// The subscription numbered `number` of `incarnation` as the wrapped store keeps it, if it is
    /// live.
    fn subscription_at(
        &self,
        incarnation: u64,
        number: u64,
    ) -> Result<Option<Subscription>, Failure> {
        let Some(before) = number.checked_sub(1) else {
            return Ok(None);
        };
        Ok(self
            .inner
            .subscribed_after(Some((incarnation, before)), 1)?
            .into_iter()
            .find(|(of, held)| *of == incarnation && held.number == number)
            .map(|(_, held)| held))
    }

    /// Write every subscription sealed under a key other than the active one again under the active
    /// one, each by the wrapped store's replacement from the bytes the pass read: one that ended in
    /// between is left, and needs no later pass. One that does not open is counted and left.
    pub fn reseal_subscriptions(&self) -> Result<Resealed, Failure> {
        let mut resealed = Resealed::default();
        let mut after: Option<(u64, u64)> = None;
        loop {
            let page = self.inner.subscribed_after(after, PAGE)?;
            let Some(last) = page
                .last()
                .map(|(incarnation, held)| (*incarnation, held.number))
            else {
                break;
            };
            for (incarnation, held) in &page {
                let bound = binding(*incarnation, held.number);
                match self.reseal_record(STORE_SUBSCRIPTIONS, &bound, &held.sealed)? {
                    Reseal::Current => {}
                    Reseal::Refused => resealed.refused += 1,
                    Reseal::Record(record) => resealed.count(self.inner.reseal_subscription(
                        *incarnation,
                        held.number,
                        &held.sealed,
                        &record,
                    )?),
                }
            }
            after = Some(last);
        }
        Ok(resealed)
    }
}

impl<S: SubscriptionStore> SubscriptionStore for Sealed<S> {
    /// The names sealed for the subscription it would make; the wrapped store judges whether it
    /// makes it, and compares the entries.
    fn subscribe(
        &self,
        member: &str,
        incarnation: u64,
        number: u64,
        named: Named<'_>,
        max_subscriptions: u64,
        now_ms: u64,
    ) -> Result<Subscribing, Failure> {
        let record = self.seal(
            STORE_SUBSCRIPTIONS,
            &binding(incarnation, number),
            &payload(named),
        )?;
        self.inner.subscribe(
            &self.digest_of(member),
            incarnation,
            number,
            Named {
                machine: named.machine,
                key: &self.digest_of(named.key),
                value: named.value,
                viewer: &self.viewer_entry(named.viewer),
                sealed: &record,
            },
            max_subscriptions,
            now_ms,
        )
    }

    fn unsubscribe(
        &self,
        member: &str,
        incarnation: u64,
        number: u64,
        now_ms: u64,
    ) -> Result<bool, Failure> {
        self.inner
            .unsubscribe(&self.digest_of(member), incarnation, number, now_ms)
    }

    fn subscriptions(
        &self,
        member: &str,
        incarnation: u64,
        now_ms: u64,
    ) -> Result<Vec<Subscription>, Failure> {
        self.inner
            .subscriptions(&self.digest_of(member), incarnation, now_ms)?
            .iter()
            .map(|held| self.opened_subscription(incarnation, held))
            .collect()
    }

    fn subscribed_after(
        &self,
        after: Option<(u64, u64)>,
        limit: usize,
    ) -> Result<Vec<(u64, Subscription)>, Failure> {
        self.inner
            .subscribed_after(after, limit)?
            .iter()
            .map(|(incarnation, held)| {
                Ok((*incarnation, self.opened_subscription(*incarnation, held)?))
            })
            .collect()
    }

    /// The subscription, opened and held to `held`, sealed again with `sealed`.
    fn reseal_subscription(
        &self,
        incarnation: u64,
        number: u64,
        held: &[u8],
        sealed: &[u8],
    ) -> Result<bool, Failure> {
        let Some(kept) = self.subscription_at(incarnation, number)? else {
            return Ok(false);
        };
        let opened = self.opened_subscription(incarnation, &kept)?;
        if opened.sealed != held {
            return Ok(false);
        }
        let record = self.seal(
            STORE_SUBSCRIPTIONS,
            &binding(incarnation, number),
            &payload(Named {
                sealed,
                ..opened.named()
            }),
        )?;
        self.inner
            .reseal_subscription(incarnation, number, &kept.sealed, &record)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_payload_is_read_back_as_it_was_written() {
        let named = Named {
            sealed: b"beside",
            ..Named::new("rooms", "r1", "board", "ann")
        };
        let held = subscription_of(3, &payload(named)).expect("a payload");
        assert_eq!((held.number, held.named()), (3, named));
        assert!(subscription_of(3, b"").is_err(), "an empty payload");
    }

    #[test]
    fn no_two_subscriptions_bind_alike() {
        assert_ne!(binding(1, 2), binding(2, 1));
        assert_ne!(binding(1, 2), binding(1, 3));
    }
}
