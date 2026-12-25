// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The stop of a run from outside (docs/SCE_TEST_PROFILE.md §12.4): a flag the
//! caller of a run makes, hands the run, and raises from any thread.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

/// A stop of a run of a test case, which the run's caller makes and hands it
/// ([`super::TestCaseRun::run_unless_stopped`]).
///
/// A clone is the same stop. The caller keeps one and raises it from any
/// thread, and the run's system adapter may hold another, by which it leaves
/// the wait it is in: the run asks its adapter on its own thread and cannot
/// interrupt it. Raising a stop wakes no one, so an adapter that sleeps on
/// something else (a socket, a channel) is woken by the caller, who raises the
/// stop first: an adapter that answers before the stop is raised is taken at
/// its word.
///
/// A raised stop stays raised. Handed to several runs it stops each of them,
/// one that has not started included, and a new run is stopped by a new stop.
#[derive(Clone, Debug, Default)]
pub struct Stop {
    raised: Arc<AtomicBool>,
}

impl Stop {
    /// A stop that is not raised.
    pub fn new() -> Self {
        Stop::default()
    }

    /// Raises the stop. What the caller wrote before it is seen by whoever
    /// sees the stop raised.
    pub fn stop(&self) {
        self.raised.store(true, Ordering::Release);
    }

    /// Whether the stop was raised.
    pub fn is_stopped(&self) -> bool {
        self.raised.load(Ordering::Acquire)
    }
}
