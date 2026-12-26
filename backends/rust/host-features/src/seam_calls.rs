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
//!
//! A call whose start ended may still run, so what the world keeps for it is
//! not to be deleted yet (docs/adr/0150, the amendment of 2026-12-27): a runner
//! handed the [`Tenure`] its session is held in ([`SeamCallQueue::under`])
//! tells it of each start, which is in hand from the moment the engine makes it
//! until its body has returned or a cancel took it out of the queue.

use std::collections::VecDeque;
use std::num::NonZeroUsize;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread::JoinHandle;

use sce_rust_runtime::{SeamCall, SeamCallCancel, SeamCallRunner};
use sce_rust_session_store::{Operation, Tenure};

use crate::CallIdentity;

/// A call handed to the threads, with the start of its operation in hand for
/// the tenure its session is held in.
struct Handed {
    call: SeamCall,
    in_hand: Option<Operation>,
}

/// The calls handed to the threads and not yet begun, and whether the threads
/// are told to end.
#[derive(Default)]
struct Waiting {
    calls: VecDeque<Handed>,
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
    fn take_next(&self) -> Option<Handed> {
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
                    while let Some(Handed { call, in_hand }) = queue.take_next() {
                        let made = call.perform();
                        // Before the answer is delivered: the run that takes it in saves the
                        // call's end, and deletes with it what the world kept.
                        drop(in_hand);
                        // An engine that is gone refuses the answer; the call
                        // ran all the same, which is the world's to know.
                        let _taken = made.deliver();
                    }
                })
            })
            .collect();
        Self { queue, threads }
    }

    /// A handle that hands the threads each call an engine starts: what the
    /// host gives the root of a tree (`Engine::serve_seam_calls`), or, for a
    /// session a pool holds, what [`SeamCallQueue::under`] makes of it.
    pub fn runner(&self) -> SeamCallQueue {
        SeamCallQueue {
            queue: Arc::clone(&self.queue),
            tenure: None,
        }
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
pub struct SeamCallQueue {
    queue: Arc<Queue>,
    /// What each start is told to; `None` for a session no lease is held on.
    tenure: Option<Arc<Tenure>>,
}

impl SeamCallQueue {
    /// This handle, for the tree of the session its process holds in `tenure`.
    #[must_use]
    pub fn under(&self, tenure: &Arc<Tenure>) -> Self {
        Self {
            queue: Arc::clone(&self.queue),
            tenure: Some(Arc::clone(tenure)),
        }
    }
}

impl SeamCallRunner for SeamCallQueue {
    /// Hand `call` to the threads. Once they are told to end, a call handed
    /// to them is never run: the engine's deadline, or a restore, ends it.
    fn start(&mut self, call: SeamCall) {
        let in_hand = self.tenure.as_ref().and_then(|tenure| {
            let operation = CallIdentity::read(call.identity())?.into_operation();
            Some(tenure.begin(operation, call.restarted()))
        });
        let mut waiting = self.queue.waiting();
        if waiting.closed {
            return;
        }
        waiting.calls.push_back(Handed { call, in_hand });
        drop(waiting);
        self.queue.handed.notify_one();
    }

    /// Take the start `cancel` names out of the calls not yet begun; one
    /// already running runs out.
    fn cancel(&mut self, cancel: SeamCallCancel) {
        self.queue
            .waiting()
            .calls
            .retain(|handed| !cancel.names(&handed.call));
    }
}

impl core::fmt::Debug for SeamCallQueue {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("SeamCallQueue").finish_non_exhaustive()
    }
}
