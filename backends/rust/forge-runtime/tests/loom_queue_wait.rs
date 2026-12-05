// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! Loom models of the waiting order (ADR 0157 D3, "Waiting"; D5 item 3, the
//! queue's verification layer 3).
//!
//! A party that waits for a queue registers with an `EventCount`, tries the
//! queue again and only then waits; the other side notifies after its
//! operation. What these models check is that no wake-up is lost: under every
//! interleaving of the waiter and the notifier, the waiter returns. A lost
//! wake-up is a waiter that never returns, which loom reports as a deadlock,
//! every thread being parked.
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
    use loom::sync::Arc;
    use loom::thread;
    use sce_forge_runtime::queue::locked::LockedRing;
    use sce_forge_runtime::queue::ring::{Closable, ClosablePop, Open, Refuse};
    use sce_forge_runtime::queue::wait::EventCount;

    /// A consumer waiting on an empty queue and a producer pushing one value
    /// and notifying: the consumer is handed the value, whether the push
    /// comes before its first try, between that try and its registration,
    /// or after it began to wait.
    #[test]
    fn a_consumer_that_waits_is_woken_by_the_push_it_waits_for() {
        loom::model(|| {
            let queue = Arc::new(LockedRing::<usize, 1, Refuse, Open>::new());
            let arrived = Arc::new(EventCount::new());
            let (far, notify) = (queue.clone(), arrived.clone());
            let producer = thread::spawn(move || {
                assert!(
                    far.try_push(7).is_ok(),
                    "an empty queue of one takes a push"
                );
                notify.notify_one();
            });
            let popped = arrived.wait_for(|| queue.try_pop());
            assert_eq!(popped, 7);
            producer.join().unwrap();
        });
    }

    /// A producer waiting for room in a full queue and a consumer popping
    /// and notifying: the producer's value is taken once the pop made room.
    #[test]
    fn a_producer_that_waits_for_room_is_woken_by_the_pop_that_makes_it() {
        loom::model(|| {
            let queue = Arc::new(LockedRing::<usize, 1, Refuse, Open>::new());
            assert!(queue.try_push(1).is_ok());
            let room = Arc::new(EventCount::new());
            let (far, notify) = (queue.clone(), room.clone());
            let consumer = thread::spawn(move || {
                assert_eq!(far.try_pop(), Some(1), "the queue held one value");
                notify.notify_one();
            });
            let mut value = Some(2);
            room.wait_for(|| {
                let pushed = value.take().expect("a refused push hands its value back");
                match queue.try_push(pushed) {
                    Ok(()) => Some(()),
                    Err(back) => {
                        value = Some(back.into_inner());
                        None
                    }
                }
            });
            consumer.join().unwrap();
            assert_eq!(queue.try_pop(), Some(2), "the waiting push was taken");
        });
    }

    /// Two consumers waiting on an empty closable queue and a close followed
    /// by a notification of every waiter: both return `Closed`.
    #[test]
    fn a_close_wakes_every_party_that_waits() {
        loom::model(|| {
            let queue = Arc::new(LockedRing::<usize, 1, Refuse, Closable>::new());
            let arrived = Arc::new(EventCount::new());
            let (far, far_arrived) = (queue.clone(), arrived.clone());
            let other = thread::spawn(move || {
                far_arrived.wait_for(|| match far.try_pop() {
                    ClosablePop::Popped(value) => Some(Some(value)),
                    ClosablePop::Empty => None,
                    ClosablePop::Closed => Some(None),
                })
            });
            let (closing, notify) = (queue.clone(), arrived.clone());
            let closer = thread::spawn(move || {
                closing.close();
                notify.notify_all();
            });
            let mine = arrived.wait_for(|| match queue.try_pop() {
                ClosablePop::Popped(value) => Some(Some(value)),
                ClosablePop::Empty => None,
                ClosablePop::Closed => Some(None),
            });
            closer.join().unwrap();
            assert_eq!(
                mine, None,
                "nothing was pushed, so the wait ends at the close"
            );
            assert_eq!(other.join().unwrap(), None);
        });
    }
}
