// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The count of the steps a map's operations take, where a build measures
//! them (the `count-steps` feature; docs/adr/0169, R4 and its amendment of
//! 2026-12-09): one for each cell of an index a lookup, a put, a remove or a
//! rebuild reads, one for the zeroed allocation that allots an index on the
//! heap whole at its map's first put, each key a map with no index compares,
//! each comparison a put makes to place a key in a named order and each
//! position of that order it scans or moves, and each slot a clear lets go,
//! the cell of its entry emptied with it. A test runs an operation, takes the
//! count, and holds it to the cost the operation declares.
//!
//! The one global state of the crate, which is why only a build that measures
//! asks for it: in every other build [`add`] is nothing. One count for the
//! process, so a test counts one operation at a time.

#[cfg(feature = "count-steps")]
use core::sync::atomic::{AtomicU64, Ordering};

#[cfg(feature = "count-steps")]
static STEPS: AtomicU64 = AtomicU64::new(0);

/// Add `steps` to the count, in a build that measures; nothing in any other.
#[inline(always)]
pub fn add(steps: u64) {
    #[cfg(feature = "count-steps")]
    {
        STEPS.fetch_add(steps, Ordering::Relaxed);
    }
    #[cfg(not(feature = "count-steps"))]
    {
        let _ = steps;
    }
}

/// The count since it was last taken, which starts again at 0.
#[cfg(feature = "count-steps")]
pub fn take() -> u64 {
    STEPS.swap(0, Ordering::Relaxed)
}

#[cfg(all(test, feature = "count-steps"))]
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
