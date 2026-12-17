// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The delayed sends of a compiled machine as slots (docs/adr/0168, "The
//! delayed sends of a compiled machine as slots, and `In()`").

use super::sealed::WaitingSends;
use crate::engine::SchedTimePoint;

/// What the run of a compiled machine keeps of its delayed sends where the
/// generator allocated each of them one of `N` slots: the instant the slot's
/// send comes due and its place in the order of arming, with no event, no id
/// and no data beside them.
///
/// Two sends share a slot only where they can never wait together, and none is
/// armed while its slot waits: the generator proved both from the document, and
/// which event a slot sends is the printed body's to say. So a slot is one
/// instant, and taking the slots in order of their instants and, at one
/// instant, in the order they were armed delivers what the policy's queue
/// delivers.
#[derive(Debug, Clone)]
pub struct DueSlots<const N: usize> {
    /// When each slot's send comes due; of no meaning where none waits.
    due: [SchedTimePoint; N],
    /// Each slot's place in the order of arming, from 1 for the send armed
    /// first of those that wait, and 0 where none does.
    order: [u8; N],
    /// The most slots that have waited at once, as the policy's queue keeps
    /// its own (docs/adr/0132).
    #[cfg(debug_assertions)]
    high_water: usize,
}

impl<const N: usize> DueSlots<N> {
    /// Slots none of which waits.
    const NONE: Self = {
        assert!(
            N <= u8::MAX as usize,
            "a slot's place in the order of arming is one byte"
        );
        Self {
            due: [0; N],
            order: [0; N],
            #[cfg(debug_assertions)]
            high_water: 0,
        }
    };

    /// Arm `slot`, which does not wait, to come due at `due`: last in the
    /// order of arming.
    pub(super) fn arm(&mut self, slot: usize, due: SchedTimePoint) {
        debug_assert!(
            self.order[slot] == 0,
            "the generator proved that slot {slot} does not wait where it is armed"
        );
        let waiting = self.order.iter().copied().max().unwrap_or(0);
        self.due[slot] = due;
        self.order[slot] = waiting + 1;
        #[cfg(debug_assertions)]
        {
            self.high_water = self.high_water.max(usize::from(waiting) + 1);
        }
    }

    /// Empty `slot`, whether or not it waits.
    pub(super) fn cancel(&mut self, slot: usize) {
        let left = core::mem::take(&mut self.order[slot]);
        if left != 0 {
            for order in &mut self.order {
                if *order > left {
                    *order -= 1;
                }
            }
        }
    }

    /// The slot that comes due first, with its instant: of those due at one
    /// instant the one armed first.
    pub(super) fn earliest(&self) -> Option<(SchedTimePoint, usize)> {
        (0..N)
            .filter(|&slot| self.order[slot] != 0)
            .min_by_key(|&slot| (self.due[slot], self.order[slot]))
            .map(|slot| (self.due[slot], slot))
    }
}

impl<const N: usize> WaitingSends for DueSlots<N> {
    const EMPTY: Self = Self::NONE;

    fn next_due(&self) -> Option<SchedTimePoint> {
        self.earliest().map(|(due, _)| due)
    }

    #[cfg(debug_assertions)]
    fn most_held(&self) -> usize {
        self.high_water
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every slot in the order it comes due, each taken as it comes.
    fn drained<const N: usize>(slots: &mut DueSlots<N>) -> [Option<usize>; N] {
        core::array::from_fn(|_| {
            let (_, slot) = slots.earliest()?;
            slots.cancel(slot);
            Some(slot)
        })
    }

    /// The earliest instant is first, whatever the order of arming. Red if
    /// slots are taken in the order they were armed.
    #[test]
    fn the_earliest_instant_is_taken_first() {
        let mut slots = DueSlots::<3>::NONE;
        assert_eq!(slots.next_due(), None, "none waits");
        slots.arm(0, 30);
        slots.arm(1, 10);
        slots.arm(2, 20);
        assert_eq!(slots.next_due(), Some(10));
        assert_eq!(drained(&mut slots), [Some(1), Some(2), Some(0)]);
        assert_eq!(slots.next_due(), None, "every slot was taken");
    }

    /// At one instant the send armed first is first, whichever slot it has and
    /// whatever was armed and cancelled before. Red if slots due together are
    /// taken in the order of their numbers, or if a cancel leaves the order of
    /// arming with a gap a later send could fill.
    #[test]
    fn at_one_instant_the_order_of_arming_decides() {
        let mut slots = DueSlots::<3>::NONE;
        slots.arm(2, 5);
        slots.arm(0, 5);
        slots.arm(1, 5);
        slots.cancel(2);
        slots.arm(2, 5);
        assert_eq!(drained(&mut slots), [Some(0), Some(1), Some(2)]);
    }

    /// A cancel empties its slot and no other, and one of a slot that does not
    /// wait changes nothing.
    #[test]
    fn a_cancel_empties_its_own_slot() {
        let mut slots = DueSlots::<2>::NONE;
        slots.arm(1, 7);
        slots.cancel(0);
        assert_eq!(slots.next_due(), Some(7));
        slots.cancel(1);
        assert_eq!(slots.next_due(), None);
        slots.arm(1, 9);
        assert_eq!(slots.next_due(), Some(9), "an emptied slot is armed again");
        #[cfg(debug_assertions)]
        assert_eq!(slots.most_held(), 1);
    }
}
