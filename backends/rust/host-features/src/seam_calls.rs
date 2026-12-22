// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! The runner of the calls of seams that wait (docs/adr/0243, D1 and D10).
//!
//! A machine's call of an operation declared `<sce:operation waits="true">`
//! ends off the engine's thread: the engine hands each start to the runner
//! the host gave the root of the tree (`Engine::serve_seam_calls`), and the
//! runner runs its body where it chooses and delivers what it answered to the
//! root's inbox. [`SeamCallThreads`] is that runner as threads of its own: a
//! fixed number of them, each running one call at a time, in the order the
//! engines handed them. A call not yet begun when its start is cancelled is
//! never run; one already running runs out, and the engine refuses what it
//! answers.
//!
//! A restore starts each call the saved state held again, under the identity
//! it had: the threads run it as any other start, and the world below the
//! seam, handed that identity, is what tells the two starts for one call.

use std::collections::VecDeque;
use std::num::NonZeroUsize;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread::JoinHandle;

use sce_rust_runtime::{SeamCall, SeamCallCancel, SeamCallRunner};

/// The calls handed to the threads and not yet begun, and whether the threads
/// are told to end.
#[derive(Default)]
struct Waiting {
    calls: VecDeque<SeamCall>,
    closed: bool,
}

/// What the threads and every handle of them share.
#[derive(Default)]
struct Queue {
    waiting: Mutex<Waiting>,
    handed: Condvar,
}

impl Queue {
    /// The calls not yet begun. A thread that panicked in a body held no
    /// guard of this lock, so what it holds is whole.
    fn waiting(&self) -> MutexGuard<'_, Waiting> {
        self.waiting.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The next call to run, waiting for one; `None` once the threads are
    /// told to end.
    fn take_next(&self) -> Option<SeamCall> {
        let mut waiting = self.waiting();
        loop {
            if let Some(call) = waiting.calls.pop_front() {
                return Some(call);
            }
            if waiting.closed {
                return None;
            }
            waiting = self
                .handed
                .wait(waiting)
                .unwrap_or_else(PoisonError::into_inner);
        }
    }
}

/// Threads that run the calls of seams that wait, each one call at a time, in
/// the order they were handed. The host keeps it, and gives each root engine
/// a handle of it ([`SeamCallThreads::runner`]). Dropping it lets the calls
/// handed before it run out, and ends the threads once none is left.
pub struct SeamCallThreads {
    queue: Arc<Queue>,
    threads: Vec<JoinHandle<()>>,
}

impl SeamCallThreads {
    /// `count` threads, so at most `count` bodies run at once, and a body
    /// that waits on its world holds one of them for that time.
    ///
    /// # Panics
    ///
    /// When the platform starts no thread, as [`std::thread::spawn`] does.
    pub fn new(count: NonZeroUsize) -> Self {
        let queue = Arc::new(Queue::default());
        let threads = (0..count.get())
            .map(|_| {
                let queue = Arc::clone(&queue);
                std::thread::spawn(move || {
                    while let Some(call) = queue.take_next() {
                        // An engine that is gone refuses the answer; the call
                        // ran all the same, which is the world's to know.
                        let _taken = call.run();
                    }
                })
            })
            .collect();
        Self { queue, threads }
    }

    /// A handle that hands the threads each call an engine starts: what the
    /// host gives the root of a tree (`Engine::serve_seam_calls`).
    pub fn runner(&self) -> SeamCallQueue {
        SeamCallQueue(Arc::clone(&self.queue))
    }
}

impl Drop for SeamCallThreads {
    fn drop(&mut self) {
        self.queue.waiting().closed = true;
        self.queue.handed.notify_all();
        for thread in self.threads.drain(..) {
            // A body that panicked ended its thread; the others are joined
            // all the same.
            let _ended = thread.join();
        }
    }
}

impl core::fmt::Debug for SeamCallThreads {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("SeamCallThreads")
            .field("threads", &self.threads.len())
            .finish_non_exhaustive()
    }
}

/// A handle of [`SeamCallThreads`], the runner an engine is given.
#[derive(Clone)]
pub struct SeamCallQueue(Arc<Queue>);

impl SeamCallRunner for SeamCallQueue {
    /// Hand `call` to the threads. Once they are told to end, a call handed
    /// to them is never run: the engine's deadline, or a restore, ends it.
    fn start(&mut self, call: SeamCall) {
        let mut waiting = self.0.waiting();
        if waiting.closed {
            return;
        }
        waiting.calls.push_back(call);
        drop(waiting);
        self.0.handed.notify_one();
    }

    /// Take the start `cancel` names out of the calls not yet begun; one
    /// already running runs out.
    fn cancel(&mut self, cancel: SeamCallCancel) {
        self.0.waiting().calls.retain(|call| !cancel.names(call));
    }
}

impl core::fmt::Debug for SeamCallQueue {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("SeamCallQueue").finish_non_exhaustive()
    }
}
