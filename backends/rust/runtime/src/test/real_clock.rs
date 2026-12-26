// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The clock an adapter of a real link keeps (docs/adr/0247, D10).
//!
//! The module is absent on `wasm32-unknown-unknown`, which has no clock to
//! read: a call that could only stop the module there is a compile error
//! instead. So it may read the clock of the operating system, which the crate
//! refuses everywhere else (clippy.toml).

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use super::clock::Clock;
use super::port::Instant;

/// The clock an adapter of a real link keeps, so that none writes it again.
///
/// A copy is the same clock, which a thread that receives stamps its arrivals
/// with. It is started in [`super::SystemAdapter::start`], which answers its
/// [`RealClock::clock`].
#[derive(Clone, Copy, Debug)]
pub struct RealClock {
    /// The reading of the monotonic clock that is `NOW` = 0.
    zero: std::time::Instant,
    utc_us: u64,
}

impl RealClock {
    /// Reads the monotonic clock, whose reading is `NOW` = 0, and directly
    /// after it the wall clock.
    ///
    /// A wall clock that stands before 1970 is taken to stand at its start: no
    /// recording it would be laid beside is dated earlier.
    #[allow(clippy::disallowed_methods)]
    pub fn start() -> RealClock {
        let zero = std::time::Instant::now();
        let utc = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default();
        RealClock::from_readings(zero, u64::try_from(utc.as_micros()).unwrap_or(u64::MAX))
    }

    /// The same clock from two readings its owner has already taken: `zero` of
    /// the monotonic clock, which is `NOW` = 0, and `utc_us`, the UTC of that
    /// moment in microseconds since 1970-01-01T00:00:00Z.
    pub fn from_readings(zero: std::time::Instant, utc_us: u64) -> RealClock {
        RealClock { zero, utc_us }
    }

    /// What the adapter's [`super::SystemAdapter::start`] answers.
    pub fn clock(&self) -> Clock {
        Clock::Real {
            utc_us: self.utc_us,
        }
    }

    /// `NOW`: the instant of an input that has just arrived.
    #[allow(clippy::disallowed_methods)]
    pub fn now(&self) -> Instant {
        Instant::try_from(self.zero.elapsed().as_micros()).unwrap_or(Instant::MAX)
    }

    /// How long a wait for `at` still is, and nothing where it has come: what
    /// a wait of the standard library takes. Waited out, `NOW` is at `at` or
    /// after it, and never the microsecond before.
    #[allow(clippy::disallowed_methods)]
    pub fn left_until(&self, at: Instant) -> Duration {
        let at = Duration::from_micros(u64::try_from(at).unwrap_or(0));
        at.saturating_sub(self.zero.elapsed())
    }
}

#[cfg(test)]
#[allow(clippy::disallowed_methods)]
mod tests {
    use super::*;

    const SECOND: Duration = Duration::from_secs(1);

    /// A clock counts from its zero in microseconds, and says how long an
    /// instant still is.
    #[test]
    fn a_real_clock_counts_from_its_zero() {
        let Some(zero) = std::time::Instant::now().checked_sub(SECOND) else {
            panic!("the monotonic clock of this machine has run for less than a second");
        };
        let clock = RealClock::from_readings(zero, 7);
        assert_eq!(clock.clock(), Clock::Real { utc_us: 7 });
        let copy = clock;
        let before = clock.now();
        let after = copy.now();
        assert!((1_000_000..=after).contains(&before), "{before} to {after}");
        assert_eq!(clock.left_until(before), Duration::ZERO, "it has come");
        assert_eq!(clock.left_until(-1), Duration::ZERO);
        let left = clock.left_until(Instant::MAX);
        assert!(
            left <= Duration::from_micros(Instant::MAX.unsigned_abs()) - SECOND,
            "a second of it has passed: {left:?}"
        );
    }

    /// A wait of what is left until an instant ends no earlier than the
    /// instant: what is less than a microsecond is not cut off.
    #[test]
    fn what_is_left_until_an_instant_reaches_it() {
        let clock = RealClock::start();
        let at = clock.now() + 2_000;
        std::thread::sleep(clock.left_until(at));
        assert!(clock.now() >= at, "{} is before {at}", clock.now());
    }

    /// A clock that is started reads the UTC of its zero from the wall clock.
    #[test]
    fn a_started_clock_has_the_utc_of_its_zero() {
        let utc = || {
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .expect("the wall clock stands after 1970")
                .as_micros()
        };
        let before = utc();
        let Clock::Real { utc_us } = RealClock::start().clock() else {
            panic!("a real clock says it is one");
        };
        let after = utc();
        assert!(
            (before..=after).contains(&u128::from(utc_us)),
            "{utc_us} is not from {before} to {after}"
        );
    }
}
