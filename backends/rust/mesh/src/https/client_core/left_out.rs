// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! What a `200` says its server did not take in (docs/adr/0248, the amendment of 2026-12-28 to
//! decision D5; SCE_MESH.md section 22.3): kept apart from what waits to be carried, so that it
//! holds up nothing that was transmitted beside it or after it, and carried again, before what is
//! new, once the wait its server asked is over.
//!
//! The core has no clock, so the wait counts from the first moment the send lane reads after the
//! `200`, which it reads at once and before each exchange while something is left out.
//!
//! **The bound.** Two numbers grow while an envelope is left out again and again: how many are, and
//! what the server keeps of the requests past the instance's low-water mark, which does not pass
//! one that is left out. Both are held to [`PARTIAL_MOST`]: an exchange carries no more new
//! envelopes than would make as many left out, and none numbered as far past the lowest that is.
//! At the bound the lane carries nothing new until its server takes in what it left out, or that
//! is past its deadline; what is new waits in the outbox, and nothing is lost or told.

use super::*;
use crate::https::partly::{Untaken, PARTIAL_MOST};

/// An envelope its server did not take in.
pub(super) struct LeftOut {
    pub(super) transmission: Transmission,
    /// How long after its server said so it is carried again.
    after: Duration,
    /// The moment it is carried again, since the Unix epoch, once the lane read one.
    due: Option<Duration>,
}

impl LeftOut {
    /// The moment the lane has something to do about it: to carry it again, or to say that its
    /// deadline passed.
    fn next(&self) -> Option<Duration> {
        let deadline = self.transmission.deadline.map(Duration::from_millis);
        self.due
            .map(|due| deadline.map_or(due, |deadline| due.min(deadline)))
    }
}

impl ClientCore {
    /// Part what an exchange `carried` by what its answer says of it, and keep what was not taken
    /// in: answers the rest.
    pub(super) fn leave_out(
        &mut self,
        carried: Vec<Transmission>,
        untaken: &Untaken,
    ) -> Vec<Transmission> {
        let mut taken = Vec::new();
        for (place, mut transmission) in carried.into_iter().enumerate() {
            if untaken.places.binary_search(&place).is_err() {
                taken.push(transmission);
                continue;
            }
            transmission.left_out = true;
            self.left_out.push_back(LeftOut {
                transmission,
                after: untaken.after,
                due: None,
            });
        }
        taken
    }

    /// The moment is `moment`: what its server left out goes to the front of the outbox where its
    /// wait is over, in its order. A wait that began now, or that a clock set back made longer than
    /// was asked, is as long as was asked.
    pub(super) fn bring_back(&mut self, moment: Duration) {
        let (due, waiting): (Vec<LeftOut>, Vec<LeftOut>) = mem::take(&mut self.left_out)
            .into_iter()
            .map(|left| {
                let latest = moment.saturating_add(left.after);
                LeftOut {
                    due: Some(left.due.map_or(latest, |due| due.min(latest))),
                    ..left
                }
            })
            .partition(|left| left.due.is_some_and(|due| due <= moment));
        self.left_out = waiting.into();
        for LeftOut { transmission, .. } in due.into_iter().rev() {
            self.outbox.push_front(transmission);
        }
    }

    /// The send lane has nothing to carry: it rests, until what its server left out is due if there
    /// is any, or, where no moment could be read, for the lane's backoff.
    pub(super) fn rest(&mut self, lane: Lane, effects: &mut Vec<Effect>) {
        if lane == Lane::Poll || self.left_out.is_empty() {
            self.lane(lane).phase = Phase::Idle;
            return;
        }
        let next = self.left_out.iter().filter_map(LeftOut::next).min();
        let wait = match next {
            Some(moment) => Wait::Until(moment),
            None => self.back_off(lane),
        };
        self.wait(lane, wait, effects);
        self.lane(lane).phase = Phase::Resting;
    }

    /// Whether the lane has nothing to do, and goes on as soon as it has: it waits for something to
    /// carry, or for no more than what its server left out.
    pub(super) fn rests(&mut self, lane: Lane) -> bool {
        matches!(self.lane(lane).phase, Phase::Idle | Phase::Resting)
    }

    /// Whether an exchange may carry something of what waits.
    pub(super) fn may_carry(&self) -> bool {
        let lowest = self.lowest_left_out();
        self.outbox
            .front()
            .is_some_and(|first| self.within_the_bound(first, 0, lowest))
    }

    /// Whether `transmission` may go beside the `carried` envelopes an exchange carries, where
    /// `lowest` is [`Self::lowest_left_out`]. One its server left out before always may, or it would
    /// wait for itself.
    pub(super) fn within_the_bound(
        &self,
        transmission: &Transmission,
        carried: usize,
        lowest: Option<u64>,
    ) -> bool {
        if carried + self.left_out.len() >= PARTIAL_MOST {
            return false;
        }
        let Some(lowest) = lowest.filter(|_| !transmission.left_out) else {
            return true;
        };
        number_of(&transmission.message)
            .is_none_or(|number| number.saturating_sub(lowest) < PARTIAL_MOST as u64)
    }

    /// The lowest number of what its server left out and did not take in since, whether it waits or
    /// is to be carried again.
    pub(super) fn lowest_left_out(&self) -> Option<u64> {
        self.left_out
            .iter()
            .map(|left| &left.transmission)
            .chain(self.outbox.iter().filter(|waiting| waiting.left_out))
            .filter_map(|transmission| number_of(&transmission.message))
            .min()
    }
}
