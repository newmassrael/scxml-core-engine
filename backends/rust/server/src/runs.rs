// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The sessions a machine's clock hands to be run, and the threads that run them. The clock runs
//! none itself: a session whose host operation takes seconds holds one of these threads, and the
//! others go on taking what came due.

use std::collections::{HashSet, VecDeque};
use std::sync::{Condvar, Mutex, MutexGuard, PoisonError};

/// How many threads of a machine run what its clock hands out: how many such sessions run at
/// once, whose checkpoints one commit of the store then holds together.
pub(crate) const RUNNERS: usize = 8;

/// The sessions that wait to be run. See the module documentation.
#[derive(Default)]
pub(crate) struct Runs {
    waiting: Mutex<Waiting>,
    changed: Condvar,
}

#[derive(Default)]
struct Waiting {
    keys: VecDeque<String>,
    /// The keys of `keys`: one handed again while it waits is run once.
    listed: HashSet<String>,
    closed: bool,
}

impl Runs {
    fn waiting(&self) -> MutexGuard<'_, Waiting> {
        self.waiting.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Have each of `keys` run, once however often it is named before a thread takes it.
    pub(crate) fn hand(&self, keys: Vec<String>) {
        if keys.is_empty() {
            return;
        }
        let mut waiting = self.waiting();
        if waiting.closed {
            return;
        }
        for key in keys {
            if waiting.listed.insert(key.clone()) {
                waiting.keys.push_back(key);
            }
        }
        drop(waiting);
        self.changed.notify_all();
    }

    /// The next session to run, waited for; `None` once [`Self::close`] was called.
    pub(crate) fn next(&self) -> Option<String> {
        let mut waiting = self.waiting();
        loop {
            if waiting.closed {
                return None;
            }
            if let Some(key) = waiting.keys.pop_front() {
                waiting.listed.remove(&key);
                return Some(key);
            }
            waiting = self
                .changed
                .wait(waiting)
                .unwrap_or_else(PoisonError::into_inner);
        }
    }

    /// Whether every session handed was taken by a thread.
    pub(crate) fn taken(&self) -> bool {
        self.waiting().keys.is_empty()
    }

    /// Hand out nothing more: what waits is left to the pool's stop, which saves it.
    pub(crate) fn close(&self) {
        let mut waiting = self.waiting();
        waiting.closed = true;
        waiting.keys.clear();
        waiting.listed.clear();
        drop(waiting);
        self.changed.notify_all();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn keys(names: &[&str]) -> Vec<String> {
        names.iter().map(ToString::to_string).collect()
    }

    /// Red if a key is listed twice: a session every pass finds due would be run once for each
    /// pass that found it before a thread was free.
    #[test]
    fn a_session_handed_twice_before_it_runs_is_run_once() {
        let runs = Runs::default();
        runs.hand(keys(&["a", "b"]));
        runs.hand(keys(&["a", "c"]));
        assert_eq!(runs.next().as_deref(), Some("a"));
        // Taken, so what comes for it now is a run of its own.
        runs.hand(keys(&["a"]));
        for expected in ["b", "c", "a"] {
            assert_eq!(runs.next().as_deref(), Some(expected));
        }
        assert!(runs.taken());
    }

    #[test]
    fn a_thread_that_waits_ends_once_they_are_closed() {
        let runs = Runs::default();
        std::thread::scope(|scope| {
            let waiting = scope.spawn(|| runs.next());
            runs.close();
            assert_eq!(waiting.join().expect("the thread"), None);
        });
        runs.hand(keys(&["a"]));
        assert!(runs.taken(), "nothing is taken in after the close");
    }
}
