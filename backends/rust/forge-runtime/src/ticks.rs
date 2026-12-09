// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The count of the ticks an algorithm generated to count them spends
//! (`ForgeCompileOptions::count_ticks` in `sce-build`, docs/adr/0169, D2 item
//! 5): before each statement it runs, a body adds the ticks the statement
//! spends of its own, and a test that ran a call takes the count and holds it
//! to the term of the call at the lengths of its arguments.
//!
//! The one global state of the crate, which is why it is a feature of its own
//! (`ticks`) that no product build asks for: a measurement, not a part of
//! what a generated unit does. One count for the process, so a test counts one
//! call at a time.

use core::sync::atomic::{AtomicU64, Ordering};

static TICKS: AtomicU64 = AtomicU64::new(0);

/// Add `ticks` to the count.
#[inline]
pub fn add(ticks: u64) {
    TICKS.fetch_add(ticks, Ordering::Relaxed);
}

/// The count since it was last taken, which starts again at 0.
pub fn take() -> u64 {
    TICKS.swap(0, Ordering::Relaxed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_count_is_the_sum_added_since_it_was_taken() {
        take();
        add(3);
        add(4);
        assert_eq!(take(), 7);
        assert_eq!(take(), 0);
    }
}
