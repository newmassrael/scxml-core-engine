// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A compiled machine at rest, put down as a small value (docs/adr/0252).
//!
//! The generated machine prints the value (`<Machine>Held`), and its layout
//! with it. Here is what every one shares: why a machine has no such value now
//! ([`NotAtRest`]), and the bits the value is packed in ([`HeldWriter`],
//! [`HeldReader`]).

use core::fmt;

use super::{CompiledRun, RunQueue};

/// Why a machine cannot be put down now: it is not between two events of its
/// run (docs/adr/0252, D4). The answer of the `held` of a generated
/// `<Machine>Compiled`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NotAtRest {
    /// It was never started, or it was stopped: it is in no state.
    NotRunning,
    /// Its run ended in a top-level `<final>` and takes no event any more. What
    /// it leaves is read from the machine (`terminal_state`,
    /// `donedata_at_final`).
    Ended,
    /// Its last macrostep was stopped at its budget of microsteps
    /// (`last_macrostep_truncated`), so events it raised may still wait and
    /// eventless transitions may still be enabled. The machine itself goes on
    /// with its next event; a value of it would lose them.
    CutOff,
}

impl fmt::Display for NotAtRest {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::NotRunning => "the machine is not running: it was not started, or it was stopped",
            Self::Ended => "the machine's run has ended in a top-level final state",
            Self::CutOff => {
                "the machine's last macrostep was stopped at its budget of microsteps, and what \
                 it raised may still wait"
            }
        })
    }
}

impl core::error::Error for NotAtRest {}

impl<S, E, T, Q: RunQueue, D, I, C> CompiledRun<S, E, T, Q, D, I, C> {
    /// Whether the machine is between two events of its run, and why not. The
    /// printed body's.
    #[doc(hidden)]
    pub fn at_rest(&self) -> Result<(), NotAtRest> {
        if self.ended_in.is_some() {
            Err(NotAtRest::Ended)
        } else if !self.running {
            Err(NotAtRest::NotRunning)
        } else if !self.macrostep.is_complete() {
            Err(NotAtRest::CutOff)
        } else {
            Ok(())
        }
    }
}

/// Packs numbers into `N` bytes, one after the other, the lowest bit first. The
/// printed body's, in a constant too.
#[doc(hidden)]
#[derive(Debug)]
pub struct HeldWriter<const N: usize> {
    bytes: [u8; N],
    at: usize,
}

impl<const N: usize> HeldWriter<N> {
    /// Nothing written.
    #[allow(clippy::new_without_default)]
    pub const fn new() -> Self {
        Self {
            bytes: [0; N],
            at: 0,
        }
    }

    /// The `width` lowest bits of `value`, 64 at most.
    pub const fn put(&mut self, width: usize, value: u64) {
        let mut put = 0;
        while put < width {
            let (free, bits) = step(self.at, width - put);
            self.bytes[self.at / 8] |= ((value >> put) as u8 & low(bits)) << free;
            self.at += bits;
            put += bits;
        }
    }

    /// The bytes, those not written zero.
    pub const fn done(self) -> [u8; N] {
        self.bytes
    }
}

/// Reads the numbers a [`HeldWriter`] packed, in the order it packed them. The
/// printed body's.
#[doc(hidden)]
#[derive(Debug)]
pub struct HeldReader<'h, const N: usize> {
    bytes: &'h [u8; N],
    at: usize,
}

impl<'h, const N: usize> HeldReader<'h, N> {
    /// Reads from the first bit.
    #[inline]
    pub const fn new(bytes: &'h [u8; N]) -> Self {
        Self::at(bytes, 0)
    }

    /// Reads from the bit `at`, where a number the generator knows the place of
    /// begins: what a published variable is read by alone (docs/adr/0252, D9).
    #[inline]
    pub const fn at(bytes: &'h [u8; N], at: usize) -> Self {
        Self { bytes, at }
    }

    /// The next `width` bits, 64 at most.
    #[inline]
    pub const fn take(&mut self, width: usize) -> u64 {
        let mut value = 0;
        let mut taken = 0;
        while taken < width {
            let (free, bits) = step(self.at, width - taken);
            value |= (((self.bytes[self.at / 8] >> free) & low(bits)) as u64) << taken;
            self.at += bits;
            taken += bits;
        }
        value
    }
}

/// The number `state` is put down as among `cases`, its place, or the last's
/// where it is none of them. The printed body's.
#[doc(hidden)]
pub fn number_of<S: PartialEq>(cases: &[S], state: S) -> u64 {
    let last = cases.len().saturating_sub(1);
    cases.iter().position(|case| *case == state).unwrap_or(last) as u64
}

/// The case put down as `number` among `cases`, the last where there are
/// fewer, so that every number is a case. The printed body's.
#[doc(hidden)]
pub fn case_at<S: Copy, const N: usize>(cases: &[S; N], number: u64) -> S {
    const { assert!(N > 0, "a run that goes on rests in a state") };
    cases[(number as usize).min(N - 1)]
}

/// Of the `left` bits that go on at bit `at`: where in its byte they begin, and
/// how many of them the byte holds.
const fn step(at: usize, left: usize) -> (usize, usize) {
    let free = at % 8;
    let room = 8 - free;
    (free, if left < room { left } else { room })
}

/// A byte of the `bits` lowest bits, one to eight.
const fn low(bits: usize) -> u8 {
    u8::MAX >> (8 - bits)
}

#[cfg(test)]
mod tests {
    use super::super::{Unqueued, Untimed};
    use super::*;

    #[test]
    fn numbers_are_read_back_in_the_order_they_were_packed() {
        const PACKED: [u8; 12] = {
            let mut held = HeldWriter::<12>::new();
            held.put(1, 1);
            held.put(3, 0b101);
            held.put(0, 0);
            held.put(8, 0xA5);
            held.put(64, 0x0123_4567_89AB_CDEF);
            held.put(16, 0xBEEF);
            held.done()
        };
        let mut held = HeldReader::new(&PACKED);
        assert_eq!(held.take(1), 1);
        assert_eq!(held.take(3), 0b101);
        assert_eq!(held.take(0), 0);
        assert_eq!(held.take(8), 0xA5);
        assert_eq!(held.take(64), 0x0123_4567_89AB_CDEF);
        assert_eq!(held.take(16), 0xBEEF);
        // A number is read alone from the bit it begins at.
        assert_eq!(HeldReader::at(&PACKED, 4).take(8), 0xA5);
        assert_eq!(HeldReader::at(&PACKED, 76).take(16), 0xBEEF);
    }

    #[test]
    fn a_number_is_packed_in_its_width_and_no_further() {
        let mut held = HeldWriter::<2>::new();
        // A negative number is written in the bits of its type.
        held.put(8, i64::from(-2i8) as u64);
        held.put(2, 0b01);
        assert_eq!(held.done(), [0xFE, 0b01]);
        assert_eq!(HeldReader::new(&[0xFE, 0b01]).take(8) as i8, -2);
    }

    #[test]
    fn every_case_has_a_number_and_every_number_is_a_case() {
        const CASES: [char; 3] = ['a', 'b', 'c'];
        for (number, case) in (0u64..).zip(CASES) {
            assert_eq!(number_of(&CASES, case), number);
            assert_eq!(case_at(&CASES, number), case);
        }
        assert_eq!(case_at(&CASES, 3), 'c', "two bits hold one number more");
        assert_eq!(number_of(&CASES, 'z'), 2);
    }

    type Run = CompiledRun<u8, u8, Untimed, Unqueued>;

    #[test]
    fn a_run_is_at_rest_from_its_start_to_its_end_or_its_stop() {
        let mut run = Run::new(0);
        assert_eq!(run.at_rest(), Err(NotAtRest::NotRunning), "never started");
        run.start();
        assert_eq!(run.at_rest(), Ok(()));
        run.exit();
        assert_eq!(run.at_rest(), Err(NotAtRest::NotRunning), "stopped");
        run.start();
        run.end_in(3);
        assert_eq!(run.at_rest(), Err(NotAtRest::Ended));
        run.exit();
        assert_eq!(run.at_rest(), Err(NotAtRest::Ended), "an ended run says so");
    }
}
