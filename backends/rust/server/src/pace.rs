// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! When the threads that keep a machine's time work: its clock at the moment its pool has work
//! next, at once for a session another thread hands it, and never so often that a pool of many
//! sessions keeps a processor to itself; the others at a period of their own ([`Pace::rest`]).

use std::collections::BTreeSet;
use std::sync::{Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

/// What the threads that keep a machine's time are told by the others. See the module
/// documentation.
#[derive(Default)]
pub(crate) struct Pace {
    told: Mutex<Told>,
    /// What the clock waits on: it is the one thread that does, so waking one wakes it.
    changed: Condvar,
    /// What the threads that rest wait on: they hear of the stop alone.
    stopped: Condvar,
}

#[derive(Default)]
struct Told {
    stopping: bool,
    /// A run may have made a session due sooner than the thread would look.
    sooner: bool,
    /// An envelope was committed to a queue the machine reads.
    queued: bool,
    /// The sessions to run at once.
    keys: BTreeSet<String>,
}

/// What a clock thread is to do now.
#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct Work {
    /// The sessions another thread handed it.
    pub(crate) keys: Vec<String>,
    /// Whether to read the machine's queues at once.
    pub(crate) queued: bool,
    /// Whether the moment of its next pass has come.
    pub(crate) pass: bool,
}

impl Pace {
    fn told(&self) -> MutexGuard<'_, Told> {
        // What a thread that panicked left is whole: each change is one assignment.
        self.told.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// A run was made: the pool may have work sooner than it had.
    pub(crate) fn sooner(&self) {
        self.told().sooner = true;
        self.changed.notify_one();
    }

    /// An envelope waits in a queue the machine reads.
    pub(crate) fn queued(&self) {
        self.told().queued = true;
        self.changed.notify_one();
    }

    /// The session `key` is to be run.
    pub(crate) fn run(&self, key: &str) {
        self.told().keys.insert(key.to_string());
        self.changed.notify_one();
    }

    /// The threads are to end.
    pub(crate) fn stop(&self) {
        self.told().stopping = true;
        self.changed.notify_all();
        self.stopped.notify_all();
    }

    /// Whether [`Self::stop`] was called.
    pub(crate) fn stopping(&self) -> bool {
        self.told().stopping
    }

    /// Wait for `period`, on a thread that is not the clock's; whether it is to go on.
    pub(crate) fn rest(&self, period: Duration) -> bool {
        let (told, _) = self
            .stopped
            .wait_timeout_while(self.told(), period, |told| !told.stopping)
            .unwrap_or_else(PoisonError::into_inner);
        !told.stopping
    }

    /// Wait until there is something to do: a session or a queue handed, or the next pass, at
    /// `latest`, or from `earliest` on once a run was made. `None` once the thread is to end.
    pub(crate) fn wait(&self, earliest: Instant, latest: Instant) -> Option<Work> {
        let mut told = self.told();
        loop {
            if told.stopping {
                return None;
            }
            let at = if told.sooner {
                earliest.min(latest)
            } else {
                latest
            };
            let now = Instant::now();
            let pass = now >= at;
            if pass || told.queued || !told.keys.is_empty() {
                if pass {
                    told.sooner = false;
                }
                return Some(Work {
                    keys: std::mem::take(&mut told.keys).into_iter().collect(),
                    queued: std::mem::take(&mut told.queued),
                    pass,
                });
            }
            (told, _) = self
                .changed
                .wait_timeout(told, at - now)
                .unwrap_or_else(PoisonError::into_inner);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Long enough that a wait that is not cut short shows, and never waited out by a test that
    /// passes.
    const FAR: Duration = Duration::from_secs(60);

    /// Red if a handed session waits for the next pass: the answer of a call that waited, or an
    /// envelope of another machine, would reach its session only at the clock's next look.
    #[test]
    fn a_session_handed_is_run_before_the_next_pass() {
        let pace = Pace::default();
        pace.run("b");
        pace.run("a");
        pace.run("b");
        pace.queued();
        let far = Instant::now() + FAR;
        let work = pace.wait(far, far).expect("work");
        assert_eq!(
            work,
            Work {
                keys: vec!["a".to_string(), "b".to_string()],
                queued: true,
                pass: false,
            }
        );
    }

    /// A run brings the next pass forward to the earliest moment the thread allows, and one pass
    /// takes the word: the pass after it waits again.
    #[test]
    fn a_run_brings_the_next_pass_forward_once() {
        let pace = Pace::default();
        pace.sooner();
        let now = Instant::now();
        let work = pace.wait(now, now + FAR).expect("a pass");
        assert!(work.pass);
        assert!(!pace.told().sooner);
        let soon = Instant::now() + Duration::from_millis(5);
        assert!(pace.wait(soon, soon).expect("a pass").pass);
        assert!(Instant::now() >= soon, "it waited for its moment");
    }

    #[test]
    fn a_thread_that_waits_ends_when_it_is_told() {
        let pace = Pace::default();
        assert!(pace.rest(Duration::ZERO), "nothing told it to end");
        std::thread::scope(|scope| {
            let waiting = scope.spawn(|| {
                let far = Instant::now() + FAR;
                pace.wait(far, far)
            });
            let resting = scope.spawn(|| pace.rest(FAR));
            pace.stop();
            assert_eq!(waiting.join().expect("the clock"), None);
            assert!(!resting.join().expect("a thread that rests"));
        });
        assert!(pace.stopping());
    }

    /// Red if a thread that rests waits on what wakes the clock: a session handed would wake it in
    /// the clock's place, and wait for the clock's next pass.
    #[test]
    fn a_thread_that_rests_takes_no_word_meant_for_the_clock() {
        let pace = Pace::default();
        std::thread::scope(|scope| {
            for _ in 0..8 {
                scope.spawn(|| pace.rest(FAR));
            }
            let clock = scope.spawn(|| {
                let far = Instant::now() + FAR;
                pace.wait(far, far)
            });
            // Time for each to begin its wait; one that has not is woken for nothing.
            std::thread::sleep(Duration::from_millis(50));
            pace.run("a");
            let work = clock.join().expect("the clock").expect("work");
            pace.stop();
            assert_eq!(work.keys, ["a"]);
            assert!(!work.pass, "the clock slept until its next pass");
        });
    }
}
