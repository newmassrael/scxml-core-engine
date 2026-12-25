// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! Whose turn it is at the one connection a store writes on (docs/adr/0248, D2).
//!
//! The calls of a process that write wait in one line, each for a bound of its own, and the writes
//! among them have their turns in the order they came. A renewal of leases goes before them: a
//! lease renewed late is lost with the session it holds, and a write made late is only made later.
//! It never has two turns in a row while a write waits, so that however many renewals follow one
//! another, the write next in line waits for one of them.

use std::collections::VecDeque;
use std::sync::{Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

/// What a call asks its turn for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Asks {
    /// To renew leases.
    Renewal,
    /// Any other write.
    Write,
}

/// The turns at one connection.
#[derive(Default)]
pub(super) struct Turns {
    line: Mutex<Line>,
    /// Whose turn it is may have changed.
    changed: Condvar,
}

impl Turns {
    /// Wait for the turn of a call that asks for `asks`, at most `within`; `None` when it did not
    /// come, and the call has left the line.
    pub(super) fn take(&self, asks: Asks, within: Duration) -> Option<Turn<'_>> {
        let until = Instant::now() + within;
        let mut line = self.line();
        let number = line.join(asks);
        while line.next() != Some((asks, number)) {
            let left = until.saturating_duration_since(Instant::now());
            if left.is_zero() {
                line.leave(asks, number);
                // The turn may be another's, now that this call does not wait for it.
                self.changed.notify_all();
                return None;
            }
            (line, _) = self
                .changed
                .wait_timeout(line, left)
                .unwrap_or_else(PoisonError::into_inner);
        }
        line.begin(asks, number);
        Some(Turn { turns: self, until })
    }

    /// The line, whatever a thread that panicked left: nothing it holds is changed by a step that
    /// can panic.
    fn line(&self) -> MutexGuard<'_, Line> {
        self.line.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// A call's turn, which ends as this is dropped.
#[must_use]
pub(super) struct Turn<'a> {
    turns: &'a Turns,
    /// When the call's bound ends.
    until: Instant,
}

impl Turn<'_> {
    /// What is left of the bound the call waited for its turn within.
    pub(super) fn left(&self) -> Duration {
        self.until.saturating_duration_since(Instant::now())
    }
}

impl Drop for Turn<'_> {
    fn drop(&mut self) {
        self.turns.line().taken = false;
        self.turns.changed.notify_all();
    }
}

/// The calls that wait, each by the number it was given as it came.
#[derive(Default)]
struct Line {
    /// Whether a call has its turn now.
    taken: bool,
    /// Whether the last turn was a renewal's.
    renewed: bool,
    /// How many calls came.
    came: u64,
    renewals: VecDeque<u64>,
    writes: VecDeque<u64>,
}

impl Line {
    fn waiting(&mut self, asks: Asks) -> &mut VecDeque<u64> {
        match asks {
            Asks::Renewal => &mut self.renewals,
            Asks::Write => &mut self.writes,
        }
    }

    fn join(&mut self, asks: Asks) -> u64 {
        self.came += 1;
        let number = self.came;
        self.waiting(asks).push_back(number);
        number
    }

    fn leave(&mut self, asks: Asks, number: u64) {
        self.waiting(asks).retain(|waiting| *waiting != number);
    }

    /// The call whose turn it is; none while one has it, or while none waits.
    fn next(&self) -> Option<(Asks, u64)> {
        if self.taken {
            return None;
        }
        let renewal = self.renewals.front().map(|number| (Asks::Renewal, *number));
        let write = self.writes.front().map(|number| (Asks::Write, *number));
        if self.renewed {
            write.or(renewal)
        } else {
            renewal.or(write)
        }
    }

    /// Give the turn to the call of `number`, which [`Self::next`] answered.
    fn begin(&mut self, asks: Asks, number: u64) {
        self.leave(asks, number);
        self.taken = true;
        self.renewed = asks == Asks::Renewal;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Longer than any test here takes.
    const LONG: Duration = Duration::from_secs(30);

    fn waiting(turns: &Turns) -> usize {
        let line = turns.line();
        line.renewals.len() + line.writes.len()
    }

    /// The writes have their turns in the order they came, a renewal goes before those that wait,
    /// and not twice in a row. Red if a renewal waits its turn as a write does, and red if the
    /// renewals of a pass keep the writes waiting until the last of them.
    #[test]
    fn a_renewal_goes_before_the_writes_that_wait_and_not_twice_in_a_row() {
        let asked = [
            (Asks::Write, "first write"),
            (Asks::Write, "second write"),
            (Asks::Renewal, "first renewal"),
            (Asks::Renewal, "second renewal"),
        ];
        let turns = Turns::default();
        let order = Mutex::new(Vec::new());
        std::thread::scope(|scope| {
            let (turns, order) = (&turns, &order);
            let before = turns.take(Asks::Write, LONG).expect("a free connection");
            for (joined, (asks, name)) in asked.into_iter().enumerate() {
                scope.spawn(move || {
                    let _turn = turns.take(asks, LONG).expect("a turn");
                    order.lock().expect("no panic").push(name);
                });
                while waiting(turns) <= joined {
                    std::thread::yield_now();
                }
            }
            drop(before);
        });
        assert_eq!(
            order.into_inner().expect("no panic"),
            [
                "first renewal",
                "first write",
                "second renewal",
                "second write"
            ]
        );
    }

    /// A call whose turn does not come in its bound gives up its place, so that the line goes on
    /// without it.
    #[test]
    fn a_call_that_gives_up_leaves_the_line() {
        let turns = Turns::default();
        let held = turns.take(Asks::Write, LONG).expect("a free connection");
        assert!(turns
            .take(Asks::Renewal, Duration::from_millis(10))
            .is_none());
        assert_eq!(waiting(&turns), 0);
        drop(held);
        assert!(turns.take(Asks::Write, Duration::ZERO).is_some());
    }

    /// What a call waited for its turn is off what it has left to wait. Red if it is given the
    /// whole bound again: it would wait twice.
    #[test]
    fn what_a_call_waited_for_its_turn_is_off_its_bound() {
        const WAITED: Duration = Duration::from_millis(20);
        let turns = Turns::default();
        let held = turns.take(Asks::Write, LONG).expect("a free connection");
        std::thread::scope(|scope| {
            let next = scope.spawn(|| turns.take(Asks::Write, LONG).expect("a turn").left());
            while waiting(&turns) == 0 {
                std::thread::yield_now();
            }
            std::thread::sleep(WAITED);
            drop(held);
            assert!(next.join().expect("no panic") <= LONG - WAITED);
        });
    }
}
