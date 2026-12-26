// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The stop of a run from outside (docs/SCE_TEST_PROFILE.md §12.4): a flag the
//! caller of a run makes, hands the run, and raises from any thread, and the
//! calls that wake whoever waits for something else meanwhile.

use std::collections::VecDeque;
use std::fmt;
use std::panic::{self, AssertUnwindSafe};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread::{self, ThreadId};

/// A call that a stop makes as it is raised.
type Wake = Box<dyn FnOnce() + Send>;

/// The calls registered with a stop, each by the number it was registered as.
#[derive(Default)]
struct Calls {
    registered: u64,
    /// Those still to be made: all of them until the stop is raised.
    waiting: VecDeque<(u64, Wake)>,
    /// The one being made, and the thread that makes it, which is the one that
    /// raised the stop.
    making: Option<(u64, ThreadId)>,
}

/// What the clones of a stop, and the handles of its calls, share.
#[derive(Default)]
struct Shared {
    /// Raised with `calls` held, so that a call is either registered before
    /// and made by the thread that raises, or finds the stop raised.
    raised: AtomicBool,
    calls: Mutex<Calls>,
    /// Notified as each call has been made.
    made: Condvar,
}

impl Shared {
    /// The calls. Nothing of a caller runs while they are held.
    fn calls(&self) -> MutexGuard<'_, Calls> {
        self.calls.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// A stop of a run of a test case, which the run's caller makes and hands it
/// ([`super::TestCaseRun::run_unless_stopped`]).
///
/// A clone is the same stop. The caller keeps one and raises it from any
/// thread, and the run's system adapter may hold another, by which it leaves
/// the wait it is in: the run asks its adapter on its own thread and cannot
/// interrupt it. An adapter that waits for something else (a socket, a channel)
/// says with [`Stop::on_stop`] how it is woken.
///
/// A raised stop stays raised. Handed to several runs it stops each of them,
/// one that has not started included, and a new run is stopped by a new stop.
#[derive(Clone, Default)]
pub struct Stop {
    shared: Arc<Shared>,
}

impl Stop {
    /// A stop that is not raised.
    pub fn new() -> Self {
        Stop::default()
    }

    /// Raises the stop, and then makes each call registered with it
    /// ([`Stop::on_stop`]), here, before it returns. What the caller wrote
    /// before it is seen by whoever sees the stop raised.
    ///
    /// Raising a raised stop does nothing: the calls are those of the thread
    /// that raised it first, which may still be making them.
    ///
    /// # Panics
    ///
    /// When a call panics, with its panic, once every other call was made.
    pub fn stop(&self) {
        let mut calls = self.shared.calls();
        if self.shared.raised.swap(true, Ordering::AcqRel) {
            return;
        }
        let mut panicked = None;
        while let Some((id, wake)) = calls.waiting.pop_front() {
            calls.making = Some((id, thread::current().id()));
            drop(calls);
            // Whoever waits is woken, whatever becomes of the call before its
            // own, and no handle waits for a call that is over.
            if let Err(payload) = panic::catch_unwind(AssertUnwindSafe(wake)) {
                panicked = panicked.or(Some(payload));
            }
            calls = self.shared.calls();
            calls.making = None;
            self.shared.made.notify_all();
        }
        drop(calls);
        if let Some(payload) = panicked {
            panic::resume_unwind(payload);
        }
    }

    /// Whether the stop was raised.
    pub fn is_stopped(&self) -> bool {
        self.shared.raised.load(Ordering::Acquire)
    }

    /// Calls `wake` once: on the thread that raises the stop, after it is
    /// raised, or here, where it is raised already.
    ///
    /// Dropped, the handle takes the call back, and what `wake` holds is
    /// dropped with it, a socket among it; a call that is being made on another
    /// thread is waited for. So whoever waits registers a call for each wait it
    /// goes into, however short, and drops the handle when the wait is over.
    ///
    /// A handle dropped under a lock that `wake` takes hangs: drop it with the
    /// lock free. Dropped within the call itself, it waits for nothing.
    pub fn on_stop(&self, wake: impl FnOnce() + Send + 'static) -> StopCallback {
        let mut calls = self.shared.calls();
        if self.is_stopped() {
            drop(calls);
            wake();
            return StopCallback { registered: None };
        }
        let id = calls.registered;
        calls.registered += 1;
        calls.waiting.push_back((id, Box::new(wake)));
        drop(calls);
        StopCallback {
            registered: Some((Arc::clone(&self.shared), id)),
        }
    }
}

impl fmt::Debug for Stop {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Stop")
            .field("raised", &self.is_stopped())
            .finish_non_exhaustive()
    }
}

/// A call registered with a stop ([`Stop::on_stop`]), which is taken back as
/// this is dropped.
#[must_use = "the call is taken back when the handle is dropped"]
pub struct StopCallback {
    /// The stop and the number of the call in it; none for a call that was made
    /// as it was to be registered.
    registered: Option<(Arc<Shared>, u64)>,
}

impl fmt::Debug for StopCallback {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("StopCallback").finish_non_exhaustive()
    }
}

impl Drop for StopCallback {
    fn drop(&mut self) {
        let Some((shared, id)) = &self.registered else {
            return;
        };
        let mut calls = shared.calls();
        if let Some(place) = calls.waiting.iter().position(|(waiting, _)| waiting == id) {
            let taken_back = calls.waiting.remove(place);
            // What the call holds is dropped with the lock free: dropping it is
            // a call into its owner, which may register or take back another.
            drop(calls);
            drop(taken_back);
            return;
        }
        let here = thread::current().id();
        while calls
            .making
            .is_some_and(|(making, on)| making == *id && on != here)
        {
            calls = shared
                .made
                .wait(calls)
                .unwrap_or_else(PoisonError::into_inner);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicUsize;
    use std::sync::mpsc;
    use std::time::Duration;

    /// Long past what any step here takes: a wait that ends by it has hung.
    const HUNG: Duration = Duration::from_secs(30);

    /// The calls are made once each, on the thread that raises the stop and
    /// before its `stop` returns, and find the stop raised.
    #[test]
    fn a_call_is_made_once_on_the_thread_that_raises_the_stop() {
        let stop = Stop::new();
        let calls = Arc::new(Mutex::new(Vec::new()));
        let _handles: Vec<StopCallback> = (0..2)
            .map(|call| {
                let (calls, seen) = (Arc::clone(&calls), stop.clone());
                stop.on_stop(move || {
                    let made = (call, thread::current().id(), seen.is_stopped());
                    calls
                        .lock()
                        .unwrap_or_else(PoisonError::into_inner)
                        .push(made);
                })
            })
            .collect();
        assert!(!stop.is_stopped(), "registering a call raises nothing");
        let raising = stop.clone();
        let raised_on = thread::spawn(move || {
            raising.stop();
            raising.stop();
            thread::current().id()
        })
        .join()
        .expect("the stop is raised");
        assert_eq!(
            *calls.lock().unwrap_or_else(PoisonError::into_inner),
            [(0, raised_on, true), (1, raised_on, true)]
        );
    }

    /// A stop that is raised already makes the call as it is registered, on the
    /// thread that registers it.
    #[test]
    fn a_call_of_a_raised_stop_is_made_as_it_is_registered() {
        let stop = Stop::new();
        stop.stop();
        let (made, call) = mpsc::channel();
        let handle = stop.on_stop(move || {
            let _ = made.send(thread::current().id());
        });
        assert_eq!(call.try_recv(), Ok(thread::current().id()));
        drop(handle);
        assert!(call.try_recv().is_err(), "it is made once");
    }

    /// A call whose handle was dropped is not made, and what it held is gone
    /// while the stop is still held.
    #[test]
    fn a_call_that_was_taken_back_is_not_made_and_what_it_held_is_gone() {
        let stop = Stop::new();
        let made = Arc::new(AtomicUsize::new(0));
        let counting = |held: Arc<()>| {
            let made = Arc::clone(&made);
            move || {
                drop(held);
                made.fetch_add(1, Ordering::Relaxed);
            }
        };
        let (taken_back, kept) = (Arc::new(()), Arc::new(()));
        let (link, other) = (Arc::downgrade(&taken_back), Arc::downgrade(&kept));
        let first = stop.on_stop(counting(taken_back));
        let second = stop.on_stop(counting(kept));
        assert!(link.upgrade().is_some(), "the call holds it until then");
        drop(first);
        assert!(link.upgrade().is_none(), "what the call held is dropped");
        assert!(
            other.upgrade().is_some(),
            "the other call is as it was registered"
        );
        stop.stop();
        assert_eq!(made.load(Ordering::Relaxed), 1, "the other call alone");
        drop(second);
    }

    /// A handle dropped while another thread makes its call waits until the
    /// call is over, so what the call uses is free after the drop.
    #[test]
    fn a_drop_waits_for_the_call_another_thread_is_making() {
        let stop = Stop::new();
        let (entered, in_the_call) = mpsc::channel();
        let (go_on, told) = mpsc::channel::<()>();
        let over = Arc::new(AtomicBool::new(false));
        let handle = stop.on_stop({
            let over = Arc::clone(&over);
            move || {
                let _ = entered.send(());
                let _ = told.recv_timeout(HUNG);
                over.store(true, Ordering::Release);
            }
        });
        let raising = thread::spawn(move || stop.stop());
        in_the_call.recv_timeout(HUNG).expect("the call is made");
        let (says, dropped) = mpsc::channel();
        thread::spawn(move || {
            drop(handle);
            let _ = says.send(over.load(Ordering::Acquire));
        });
        // Time for a drop that does not wait to return. One that waits has not
        // returned however long this is.
        assert_eq!(
            dropped.recv_timeout(Duration::from_millis(50)),
            Err(mpsc::RecvTimeoutError::Timeout),
            "the drop returns while the call is made"
        );
        go_on.send(()).expect("the call waits for it");
        assert_eq!(dropped.recv_timeout(HUNG), Ok(true), "the call is over");
        raising.join().expect("the stop is raised");
    }

    /// A handle dropped within its own call does not wait for the call it is
    /// in.
    #[test]
    fn a_handle_dropped_within_its_own_call_waits_for_nothing() {
        let stop = Stop::new();
        let own: Arc<Mutex<Option<StopCallback>>> = Arc::default();
        let handle = stop.on_stop({
            let own = Arc::clone(&own);
            move || drop(own.lock().unwrap_or_else(PoisonError::into_inner).take())
        });
        *own.lock().unwrap_or_else(PoisonError::into_inner) = Some(handle);
        let (over, returned) = mpsc::channel();
        thread::spawn(move || {
            stop.stop();
            let _ = over.send(());
        });
        returned
            .recv_timeout(HUNG)
            .expect("the drop does not wait for its own call");
        assert!(own.lock().unwrap_or_else(PoisonError::into_inner).is_none());
    }

    /// A call that panics keeps no other from being made, and its panic goes on
    /// in the thread that raised the stop.
    #[test]
    fn every_call_is_made_where_one_panics() {
        let stop = Stop::new();
        let made = Arc::new(AtomicUsize::new(0));
        let first = stop.on_stop(|| panic!("the call of a test that panics"));
        let second = stop.on_stop({
            let made = Arc::clone(&made);
            move || {
                made.fetch_add(1, Ordering::Relaxed);
            }
        });
        let raising = stop.clone();
        let panicked = thread::spawn(move || raising.stop())
            .join()
            .expect_err("the panic goes on");
        assert_eq!(
            panicked.downcast_ref::<&str>(),
            Some(&"the call of a test that panics")
        );
        assert_eq!(made.load(Ordering::Relaxed), 1);
        assert!(stop.is_stopped());
        drop((first, second));
    }
}
