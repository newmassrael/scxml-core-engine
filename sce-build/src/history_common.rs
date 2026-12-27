// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! What the history checkers of the concurrent kinds share (SCE
//! Protocol-Synthesis RFC §synth-5-P, verification layer 2; ADR 0062 §7).
//!
//! A history is what the participants of one run observed: for each, its
//! operations in program order, each with the instants it was invoked and
//! returned, both read from one clock every participant shares. Judging one
//! is a search for a sequence of the operations that keeps the real-time
//! order and is a run of the kind's sequential specification (Herlihy and
//! Wing, "Linearizability: A Correctness Condition for Concurrent Objects",
//! TOPLAS 12(3), 1990; Wing and Gong, JPDC 17(1-2), 1993). The
//! specification differs by kind. The clock model, the real-time order, the
//! answer of the search and the error of a file that is not a history do not,
//! and live here once.

/// An observed operation of any kind: the two clock readings around it.
pub trait Timed {
    /// Clock reading taken immediately before the call.
    fn invoked(&self) -> u64;
    /// Clock reading taken immediately after it returned.
    fn returned(&self) -> u64;
}

/// The checker's answer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Verdict {
    /// A sequence exists.
    Linearizable,
    /// No sequence exists. `deepest` is the furthest the search got: how
    /// many of each participant's operations it had placed, which puts the
    /// operations that could not be placed next to each other.
    NotLinearizable {
        explored: usize,
        deepest: Vec<usize>,
    },
    /// The history cannot have come from a run: an operation returned
    /// before it was invoked, or a participant's operations overlap.
    Malformed(String),
}

/// Why a file is not a history of a kind's format: the place in the document
/// and what is wrong there.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HistoryError(pub String);

impl std::fmt::Display for HistoryError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for HistoryError {}

/// Whether the clock readings can be those of a run: each operation returned
/// after it was invoked, and a participant's next operation was invoked after
/// its previous one returned.
pub fn check_clock<T: Timed>(participants: &[Vec<T>]) -> Result<(), String> {
    for (who, ops) in participants.iter().enumerate() {
        for (at, op) in ops.iter().enumerate() {
            if op.returned() <= op.invoked() {
                return Err(format!(
                    "participant {who} operation {at} returned at {} but was invoked at {}",
                    op.returned(),
                    op.invoked()
                ));
            }
            if let Some(previous) = at.checked_sub(1).map(|p| &ops[p]) {
                if op.invoked() <= previous.returned() {
                    return Err(format!(
                        "participant {who} operation {at} was invoked at {} before its previous \
                         operation returned at {}",
                        op.invoked(),
                        previous.returned()
                    ));
                }
            }
        }
    }
    Ok(())
}

/// The operations of `ops`, one participant's in program order, whose intervals
/// overlap `op`'s: each was invoked before `op` returned and returned after
/// `op` was invoked.
///
/// They stand side by side, so they are found by bisection, and that is so
/// because each operation of a participant was invoked after the one before it
/// returned. [`check_clock`] holds a history to it, and a checker asks it before
/// anything else: a history that breaks it is malformed, and never comes here.
/// Two operations of which one returned at the instant the other was invoked do
/// not overlap, whoever made them. A
/// participant that spins while another is stopped records an operation for each
/// turn, and this is asked of every one: a look at each operation in turn costs
/// the square of how long the other was stopped.
pub fn overlapping<'a, T: Timed>(ops: &'a [T], op: &impl Timed) -> &'a [T] {
    let first = ops.partition_point(|other| other.returned() <= op.invoked());
    let after = ops.partition_point(|other| other.invoked() < op.returned());
    &ops[first..after]
}

/// Whether `op`, the next unplaced operation of participant `who`, may be
/// placed next: no unplaced operation may have returned before it was
/// invoked. A participant's operations return in program order, so the
/// earliest-returning unplaced one of each is the one at its frontier.
pub fn may_come_next<T: Timed>(
    participants: &[Vec<T>],
    frontier: &[usize],
    who: usize,
    op: &T,
) -> bool {
    participants.iter().enumerate().all(|(other, ops)| {
        other == who
            || match ops.get(frontier[other]) {
                None => true,
                Some(first) => first.returned() > op.invoked(),
            }
    })
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use super::*;

    /// An operation that counts how often its clock readings are asked for.
    struct Counted<'a> {
        invoked: u64,
        returned: u64,
        asked: &'a Cell<usize>,
    }

    impl Timed for Counted<'_> {
        fn invoked(&self) -> u64 {
            self.asked.set(self.asked.get() + 1);
            self.invoked
        }

        fn returned(&self) -> u64 {
            self.asked.set(self.asked.get() + 1);
            self.returned
        }
    }

    /// Every interval of a clock of twelve ticks against a participant whose
    /// operations leave gaps, touch and stand alone: what is found is what a
    /// look at each operation in turn finds.
    #[test]
    fn the_operations_that_overlap_one_are_those_a_look_at_each_finds() {
        let asked = Cell::new(0);
        let at = |invoked, returned| Counted {
            invoked,
            returned,
            asked: &asked,
        };
        let ops = [at(1, 2), at(3, 6), at(7, 8), at(10, 11)];
        for invoked in 0..12 {
            for returned in invoked + 1..=12 {
                let op = at(invoked, returned);
                let found: Vec<u64> = overlapping(&ops, &op).iter().map(|o| o.invoked).collect();
                let each: Vec<u64> = ops
                    .iter()
                    .filter(|o| o.invoked < returned && invoked < o.returned)
                    .map(|o| o.invoked)
                    .collect();
                assert_eq!(found, each, "[{invoked}, {returned}]");
            }
        }
        let none: [Counted; 0] = [];
        assert!(overlapping(&none, &at(1, 2)).is_empty());
    }

    /// SplitMix64: a whole run is the seed it starts from.
    struct Rng(u64);

    impl Rng {
        fn below(&mut self, bound: u64) -> u64 {
            self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
            let mut z = self.0;
            z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
            (z ^ (z >> 31)) % bound
        }
    }

    /// Two generated participants of one clock, each operation of one asked of
    /// the other. The clock is small beside the operations, so many of them
    /// begin at the instant one of the other's returned, and the last of a
    /// participant is in some runs one that never returned, which a history
    /// can only write as the end of the clock.
    #[test]
    fn the_operations_that_overlap_one_are_the_same_in_generated_runs() {
        let asked = Cell::new(0);
        let mut rng = Rng(1);
        let participant = |rng: &mut Rng| {
            let mut now = rng.below(4);
            let mut ops: Vec<Counted> = Vec::new();
            for _ in 0..rng.below(12) {
                let invoked = now;
                let returned = invoked + 1 + rng.below(6);
                now = returned + 1 + rng.below(3);
                ops.push(Counted {
                    invoked,
                    returned,
                    asked: &asked,
                });
            }
            if let Some(last) = ops.last_mut() {
                if rng.below(3) == 0 {
                    last.returned = u64::MAX;
                }
            }
            ops
        };
        let (mut at_one_instant, mut never_returned) = (0, 0);
        for _ in 0..2_000 {
            let (ops, others) = (participant(&mut rng), participant(&mut rng));
            // Each is a run of its own, so the pair is one too.
            let run = [ops, others];
            check_clock(&run).expect("the generated operations can be a run");
            let [ops, others] = run;
            for op in &ops {
                let found: Vec<u64> = overlapping(&others, op).iter().map(|o| o.invoked).collect();
                let each: Vec<u64> = others
                    .iter()
                    .filter(|o| o.invoked < op.returned && op.invoked < o.returned)
                    .map(|o| o.invoked)
                    .collect();
                assert_eq!(found, each, "[{}, {}]", op.invoked, op.returned);
                at_one_instant += others
                    .iter()
                    .filter(|o| o.returned == op.invoked || o.invoked == op.returned)
                    .count();
                never_returned += usize::from(op.returned == u64::MAX && !each.is_empty());
            }
        }
        assert!(
            at_one_instant > 1_000 && never_returned > 100,
            "{at_one_instant} {never_returned}"
        );
    }

    /// What the bisection stands on: a participant's operations that overlap,
    /// that touch at one instant or that are out of order are no run.
    #[test]
    fn a_participants_operations_are_held_one_after_another() {
        let asked = Cell::new(0);
        let run = |intervals: &[(u64, u64)]| {
            let ops: Vec<Counted> = intervals
                .iter()
                .map(|&(invoked, returned)| Counted {
                    invoked,
                    returned,
                    asked: &asked,
                })
                .collect();
            check_clock(&[ops])
        };
        assert_eq!(run(&[(1, 2), (3, 4), (5, u64::MAX)]), Ok(()));
        for refused in [
            [(1, 4), (3, 6)],
            [(1, 2), (2, 3)],
            [(5, 6), (1, 2)],
            [(1, u64::MAX), (3, 4)],
            [(1, 1), (3, 4)],
        ] {
            assert!(run(&refused).is_err(), "{refused:?}");
        }
    }

    /// The question is asked of every operation of a run, so an answer may not
    /// look at them all: of a million it reads the clock some forty times.
    #[test]
    fn the_operations_that_overlap_one_are_found_without_a_look_at_each() {
        let asked = Cell::new(0);
        let ops: Vec<Counted> = (0..1_000_000)
            .map(|k| Counted {
                invoked: 4 * k + 1,
                returned: 4 * k + 2,
                asked: &asked,
            })
            .collect();
        let late = Counted {
            invoked: 3_999_993,
            returned: 3_999_999,
            asked: &asked,
        };
        let found = overlapping(&ops, &late);
        assert_eq!(found.len(), 2);
        assert!(
            asked.get() < 100,
            "the clock was read {} times",
            asked.get()
        );
    }
}
