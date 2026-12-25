// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The steps a reading takes, which this crate's tests count to hold it to its cost: one for each
//! byte a reading looks at, writes or compares, and one for each member an ordering moves. Counted
//! in the tests' own build alone, and nothing in any other.

#[cfg(test)]
extern crate std;

#[cfg(test)]
std::thread_local! {
    static TAKEN: core::cell::Cell<u64> = const { core::cell::Cell::new(0) };
}

/// Count `steps` more.
#[cfg(test)]
pub(crate) fn add(steps: usize) {
    TAKEN.with(|taken| taken.set(taken.get() + steps as u64));
}

/// The steps counted on this thread since the last time they were taken.
#[cfg(test)]
pub(crate) fn take() -> u64 {
    TAKEN.with(|taken| taken.replace(0))
}

/// Nothing: a build that is no test's counts no step.
#[cfg(not(test))]
#[inline(always)]
pub(crate) fn add(_steps: usize) {}
