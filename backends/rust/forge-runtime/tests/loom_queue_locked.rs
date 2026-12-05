// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! Loom models of the locked ring (ADR 0157 D3; D5 item 3, the queue's
//! verification layer 3).
//!
//! The ring runs D1's table under one lock, so what these models check is that
//! the table's steps are each one critical section, with nothing of a step
//! left outside it: an eviction and a pop racing for the oldest element give it
//! to exactly one of them, a close and a push never lose an element the push was
//! told it took, and a read of `lost` ordered after an eviction counts it. Loom
//! runs each under every interleaving of its threads, with the lock as the only
//! synchronisation between them.
//!
//! The target has `test = false` and builds only under `--cfg loom`
//! (`backends/rust/forge-runtime/Cargo.toml` gives the command). Built
//! without it, it refuses to compile, as the other models do.

#[cfg(not(loom))]
compile_error!(
    "the loom models run only under `--cfg loom`; see backends/rust/forge-runtime/Cargo.toml"
);

#[cfg(loom)]
mod models {
    use loom::sync::atomic::{AtomicBool, Ordering};
    use loom::sync::Arc;
    use loom::thread;
    use sce_forge_runtime::queue::locked::LockedRing;
    use sce_forge_runtime::queue::ring::{
        Closable, ClosablePop, ClosablePush, EvictOldest, Evicted, Open, Refuse,
    };

    /// A queue of one element holding `0`: a producer pushing `1` evicts the
    /// oldest while a consumer pops it. Whichever wins, `0` has exactly one
    /// owner, `1` is popped or still held, and `lost` counts the eviction
    /// exactly when there was one.
    #[test]
    fn an_eviction_and_a_pop_give_the_oldest_to_exactly_one_of_them() {
        loom::model(|| {
            let queue = Arc::new(LockedRing::<usize, 1, EvictOldest, Open>::new());
            assert_eq!(queue.try_push(0), Ok(()));
            let far = queue.clone();
            let producer = thread::spawn(move || match far.try_push(1) {
                Ok(()) => None,
                Err(Evicted(oldest)) => Some(oldest),
            });
            let popped = queue.try_pop();
            let evicted = producer.join().unwrap();
            let lost = queue.lost();
            let queue = Arc::try_unwrap(queue)
                .unwrap_or_else(|_| panic!("the producer is gone, so the queue has one owner"));
            let mut owners: Vec<usize> = queue.drain().collect();
            owners.extend(popped);
            owners.extend(evicted);
            owners.sort_unstable();
            assert_eq!(owners, vec![0, 1], "each element has exactly one owner");
            assert_eq!(
                lost,
                u64::from(evicted.is_some()),
                "lost counts the eviction"
            );
            if let Some(oldest) = evicted {
                assert_eq!(oldest, 0, "an eviction hands back the oldest");
                assert_eq!(
                    popped,
                    Some(1),
                    "after the eviction the oldest is the new one"
                );
            }
        });
    }

    /// A push racing a close: a push told `Pushed` is delivered, one told
    /// `Closed` keeps its value, and a consumer that pops until `Closed`
    /// returns, so a close is never lost behind a push.
    #[test]
    fn a_close_and_a_push_never_lose_an_element_the_push_was_told_it_took() {
        loom::model(|| {
            let queue = Arc::new(LockedRing::<usize, 2, Refuse, Closable>::new());
            let pushing = queue.clone();
            let producer = thread::spawn(move || pushing.try_push(7));
            let closing = queue.clone();
            let closer = thread::spawn(move || closing.close());
            closer.join().unwrap();
            let mut popped = Vec::new();
            loop {
                match queue.try_pop() {
                    ClosablePop::Popped(value) => popped.push(value),
                    ClosablePop::Empty => thread::yield_now(),
                    ClosablePop::Closed => break,
                }
                if popped.len() > 1 {
                    panic!("one value was pushed, and it was popped twice");
                }
            }
            match producer.join().unwrap() {
                ClosablePush::Pushed => assert_eq!(popped, vec![7]),
                ClosablePush::Closed(back) => {
                    assert_eq!(back, 7);
                    assert!(popped.is_empty(), "a value handed back was also delivered");
                }
                ClosablePush::Full(_) => panic!("a queue of two holding nothing was full"),
            }
        });
    }

    /// A read of `lost` that a released flag orders after a push told
    /// `Evicted` counts that eviction: the count is changed in the step that
    /// evicts, under the same lock, and not after it.
    #[test]
    fn a_read_of_lost_ordered_after_an_eviction_counts_it() {
        loom::model(|| {
            let queue = Arc::new(LockedRing::<usize, 1, EvictOldest, Open>::new());
            assert_eq!(queue.try_push(0), Ok(()));
            let evicted = Arc::new(AtomicBool::new(false));
            let (far, told) = (queue.clone(), evicted.clone());
            let producer = thread::spawn(move || {
                assert_eq!(far.try_push(1), Err(Evicted(0)));
                told.store(true, Ordering::Release);
            });
            if evicted.load(Ordering::Acquire) {
                assert_eq!(queue.lost(), 1, "a read after the eviction counts it");
            }
            producer.join().unwrap();
            assert_eq!(queue.lost(), 1);
        });
    }
}
