// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The waiting order (ADR 0157 D3, "Waiting"): how a party that waits is
//! paired with a queue that never does, so that no wake-up is lost.
//!
//! No queue operation waits. A consumer that waits for an element, or a
//! producer that waits for room, pairs the queue with an [`EventCount`]
//! (Reed and Kanodia 1979) by one order, the one crossbeam-channel's bounded
//! flavour keeps:
//!
//! 1. The waiter registers and reads the count ([`EventCount::prepare`]),
//!    then issues a full fence.
//! 2. It tries the queue again. If the queue answers, the waiter withdraws
//!    ([`EventCount::cancel`]) and returns the answer.
//! 3. Otherwise it waits while the count is still the one it read
//!    ([`EventCount::wait`], or [`EventCount::wait_until`] with a deadline,
//!    which answers [`TimedOut`]), and on waking goes back to its try.
//!
//! The other side, after an operation that can end a wait, notifies
//! ([`EventCount::notify_one`], [`EventCount::notify_all`]): a full fence, and
//! then, only when a waiter is registered, a change of the count and a
//! wake-up. A queue has one object per side: the consumers' is notified with
//! `notify_one` after a push that answered `Pushed` or `Evicted`, the
//! producers' with `notify_one` after a pop that answered `Popped`, and both
//! with `notify_all` after a `close`.
//!
//! **No wake-up is lost.** The waiter writes its registration and then reads
//! the queue; the notifier writes the queue and then reads the registrations;
//! with a full fence between each write and the read after it, at least one
//! of them sees the other's write, so either the waiter's second try finds
//! what it waits for or the notifier finds the waiter. The count closes the
//! remaining gap, a notification between the second try and the wait: it
//! changed the count, so the wait returns at once.
//! [`EventCount::wait_for`] is the three steps around a try.
//!
//! **What it costs the notifier.** A fence and one load when nobody waits; the
//! lock and a wake-up only when somebody does.
//!
//! **Where it is.** Under the `std` feature, whose mutex and condition
//! variable a wait parks on, and under `--cfg loom`, whose models check the
//! order (`tests/loom_queue_wait.rs`). Without `std` the notification is the
//! waker the host installs, as a post wakes the owner through the inbox's
//! waker, and the host's wait keeps the same three steps.

#[cfg(not(loom))]
use std::time::Instant;

#[cfg(loom)]
use loom::sync::{Condvar, Mutex};
use std::sync::PoisonError;
#[cfg(not(loom))]
use std::sync::{Condvar, Mutex};

use super::sync::{fence, AtomicUsize, Ordering};

/// The waiting object one side of a queue is waited on through (ADR 0157 D3,
/// "Waiting"): a count that each notification which finds a waiter changes,
/// and the registrations of the parties waiting.
///
/// Its accesses are ordered by the two full fences of the order and by its
/// lock, never by a sequentially consistent access, so the loom models, which
/// check fences exactly, check this text.
pub struct EventCount {
    /// Changed, under `lock`, by each notification that found a waiter.
    count: AtomicUsize,
    /// The parties between their registration and the end of their wait.
    waiters: AtomicUsize,
    lock: Mutex<()>,
    changed: Condvar,
}

/// A waiter's registration: the count it read. It is ended by
/// [`EventCount::cancel`] or by a wait.
#[must_use = "a registration is withdrawn by `cancel` or ended by a wait"]
#[derive(Debug)]
pub struct Key {
    count: usize,
}

/// A wait whose deadline passed before a notification ended it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimedOut;

impl EventCount {
    /// A waiting object nobody waits on.
    #[cfg(not(loom))]
    pub const fn new() -> Self {
        Self {
            count: AtomicUsize::new(0),
            waiters: AtomicUsize::new(0),
            lock: Mutex::new(()),
            changed: Condvar::new(),
        }
    }

    /// A waiting object nobody waits on. Loom's mutex has no `const`
    /// constructor, so the loom build's is an ordinary function.
    #[cfg(loom)]
    pub fn new() -> Self {
        Self {
            count: AtomicUsize::new(0),
            waiters: AtomicUsize::new(0),
            lock: Mutex::new(()),
            changed: Condvar::new(),
        }
    }

    /// Step 1: register as a waiter and read the count, then a full fence, so
    /// that the try after it reads the queue after the registration is
    /// visible to a notifier.
    pub fn prepare(&self) -> Key {
        self.waiters.fetch_add(1, Ordering::Relaxed);
        let count = self.count.load(Ordering::Acquire);
        fence(Ordering::SeqCst);
        Key { count }
    }

    /// Step 2's way out: the try answered, so the registration is withdrawn.
    pub fn cancel(&self, _key: Key) {
        self.waiters.fetch_sub(1, Ordering::Relaxed);
    }

    /// Step 3: wait while the count is the one the registration read, then
    /// end the registration.
    pub fn wait(&self, key: Key) {
        let mut held = self.lock.lock().unwrap_or_else(PoisonError::into_inner);
        while self.count.load(Ordering::Acquire) == key.count {
            held = self
                .changed
                .wait(held)
                .unwrap_or_else(PoisonError::into_inner);
        }
        drop(held);
        self.waiters.fetch_sub(1, Ordering::Relaxed);
    }

    /// Step 3 with a deadline: as [`EventCount::wait`], answering
    /// [`TimedOut`] when the deadline passes with the count unchanged.
    #[cfg(not(loom))]
    pub fn wait_until(&self, key: Key, deadline: Instant) -> Result<(), TimedOut> {
        let mut held = self.lock.lock().unwrap_or_else(PoisonError::into_inner);
        let answer = loop {
            if self.count.load(Ordering::Acquire) != key.count {
                break Ok(());
            }
            let Some(left) = deadline
                .checked_duration_since(Instant::now())
                .filter(|left| !left.is_zero())
            else {
                break Err(TimedOut);
            };
            held = self
                .changed
                .wait_timeout(held, left)
                .unwrap_or_else(PoisonError::into_inner)
                .0;
        };
        drop(held);
        self.waiters.fetch_sub(1, Ordering::Relaxed);
        answer
    }

    /// Wake one waiter, after an operation that can end one wait: a push that
    /// answered `Pushed` or `Evicted` for the consumers, a pop that answered
    /// `Popped` for the producers.
    pub fn notify_one(&self) {
        if self.announce() {
            self.changed.notify_one();
        }
    }

    /// Wake every waiter, after a `close`.
    pub fn notify_all(&self) {
        if self.announce() {
            self.changed.notify_all();
        }
    }

    /// The three steps around `attempt`, a try of the queue that answers
    /// `None` when the party has to wait: it returns the first answer.
    pub fn wait_for<R>(&self, mut attempt: impl FnMut() -> Option<R>) -> R {
        loop {
            match self.register(&mut attempt) {
                Ok(answer) => return answer,
                Err(key) => self.wait(key),
            }
        }
    }

    /// The three steps around `attempt` with a deadline: the first answer,
    /// or [`TimedOut`] when the deadline passes first.
    #[cfg(not(loom))]
    pub fn wait_for_until<R>(
        &self,
        deadline: Instant,
        mut attempt: impl FnMut() -> Option<R>,
    ) -> Result<R, TimedOut> {
        loop {
            match self.register(&mut attempt) {
                Ok(answer) => return Ok(answer),
                Err(key) => self.wait_until(key, deadline)?,
            }
        }
    }

    /// Steps 1 and 2 behind a first try: an answer, or the registration the
    /// wait is to end. The second try is what no wake-up being lost rests
    /// on: a push that came between the first try and the registration found
    /// nobody to notify, and only the second try sees it.
    fn register<R>(&self, attempt: &mut impl FnMut() -> Option<R>) -> Result<R, Key> {
        if let Some(answer) = attempt() {
            return Ok(answer);
        }
        let key = self.prepare();
        match attempt() {
            Some(answer) => {
                self.cancel(key);
                Ok(answer)
            }
            None => Err(key),
        }
    }

    /// The notifier's half: a full fence after the queue's write, then, when
    /// a waiter is registered, a change of the count under the lock, so that
    /// a waiter between its count check and its wait cannot miss it. Answers
    /// whether there is anyone to wake.
    fn announce(&self) -> bool {
        fence(Ordering::SeqCst);
        if self.waiters.load(Ordering::Relaxed) == 0 {
            return false;
        }
        let held = self.lock.lock().unwrap_or_else(PoisonError::into_inner);
        self.count.fetch_add(1, Ordering::Release);
        drop(held);
        true
    }
}

impl Default for EventCount {
    fn default() -> Self {
        Self::new()
    }
}
