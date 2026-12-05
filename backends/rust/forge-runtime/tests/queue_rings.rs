// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The two rows that run ADR 0157 D1's table as written, the locked ring and
//! the sequential ring (D3), held to each row of the table (the queue's
//! verification layer 1).
//!
//! The same cases run against both rows, so a step of the table that one row
//! answers differently from the other is a failure here and not a difference
//! nobody reads. What the rows do on several threads is `queue_threads.rs`'s and
//! the loom models'; what a history of either is judged against is
//! `sce_build::queue_history`, in the conformance crate.

use core::mem::MaybeUninit;

use sce_forge_runtime::queue::locked::{LockedOver, LockedRing};
use sce_forge_runtime::queue::ring::{
    CapacityRefused, Closable, ClosablePop, ClosablePush, DropNewest, Dropped, EvictOldest,
    Evicted, Open, Refuse,
};
use sce_forge_runtime::queue::sequential::{SequentialOver, SequentialRing};
use sce_forge_runtime::queue::PushError;

/// One module of cases for a row: its ring over its own slots, `$ring`, and
/// over slots lent to it, `$over`.
macro_rules! table_cases {
    ($row:ident, $ring:ident, $over:ident) => {
        mod $row {
            use super::*;

            /// A full queue that refuses hands the value back as every other
            /// row does, and takes the next push once a pop made room.
            #[test]
            fn a_refusing_queue_hands_the_value_back_when_full() {
                let queue = $ring::<u32, 2, Refuse, Open>::new();
                assert_eq!(queue.try_push(1), Ok(()));
                assert_eq!(queue.try_push(2), Ok(()));
                assert_eq!(queue.try_push(3), Err(PushError::Full(3)));
                assert_eq!(queue.try_pop(), Some(1));
                assert_eq!(queue.try_push(4), Ok(()));
                assert_eq!(queue.try_pop(), Some(2));
                assert_eq!(queue.try_pop(), Some(4));
                assert_eq!(queue.try_pop(), None);
            }

            /// A full queue that drops the newest hands the push's own value
            /// back, counts it, and keeps what it held.
            #[test]
            fn a_dropping_queue_hands_the_new_value_back_and_counts_it() {
                let queue = $ring::<u32, 2, DropNewest, Open>::new();
                assert_eq!(queue.try_push(1), Ok(()));
                assert_eq!(queue.try_push(2), Ok(()));
                assert_eq!(queue.lost(), 0);
                assert_eq!(queue.try_push(3), Err(Dropped(3)));
                assert_eq!(queue.lost(), 1);
                assert_eq!(queue.try_push(4), Err(Dropped(4)));
                assert_eq!(queue.lost(), 2);
                assert_eq!(queue.try_pop(), Some(1));
                assert_eq!(queue.try_pop(), Some(2));
                assert_eq!(queue.try_pop(), None);
            }

            /// A full queue that evicts hands the oldest element back, counts
            /// it, and keeps the rest in their order with the new one last.
            #[test]
            fn an_evicting_queue_hands_the_oldest_back_and_counts_it() {
                let queue = $ring::<u32, 3, EvictOldest, Open>::new();
                for value in 1..=3 {
                    assert_eq!(queue.try_push(value), Ok(()));
                }
                assert_eq!(queue.try_push(4), Err(Evicted(1)));
                assert_eq!(queue.lost(), 1);
                assert_eq!(queue.try_push(5), Err(Evicted(2)));
                assert_eq!(queue.lost(), 2);
                assert_eq!(queue.try_pop(), Some(3));
                assert_eq!(queue.try_pop(), Some(4));
                assert_eq!(queue.try_pop(), Some(5));
                assert_eq!(queue.try_pop(), None);
                assert_eq!(queue.lost(), 2, "a pop loses nothing");
            }

            /// A closed queue refuses every push with its value and still
            /// delivers what it held; only then does a pop answer `Closed`,
            /// and from then on nothing else.
            #[test]
            fn a_closed_queue_delivers_what_it_held_and_then_answers_closed() {
                let queue = $ring::<u32, 2, Refuse, Closable>::new();
                assert_eq!(queue.try_pop(), ClosablePop::Empty);
                assert_eq!(queue.try_push(1), ClosablePush::Pushed);
                assert_eq!(queue.try_push(2), ClosablePush::Pushed);
                assert_eq!(queue.try_push(3), ClosablePush::Full(PushError::Full(3)));
                queue.close();
                assert_eq!(queue.try_push(4), ClosablePush::Closed(4));
                assert_eq!(queue.try_pop(), ClosablePop::Popped(1));
                assert_eq!(
                    queue.try_push(5),
                    ClosablePush::Closed(5),
                    "room does not reopen it"
                );
                assert_eq!(queue.try_pop(), ClosablePop::Popped(2));
                assert_eq!(queue.try_pop(), ClosablePop::Closed);
                queue.close();
                assert_eq!(
                    queue.try_pop(),
                    ClosablePop::Closed,
                    "a second close changes nothing"
                );
            }

            /// A push closed out loses nothing: the count is of what a full
            /// queue lost, and the closed-out value went back to its push.
            #[test]
            fn a_closed_out_push_is_not_counted_as_lost() {
                let queue = $ring::<u32, 1, EvictOldest, Closable>::new();
                assert_eq!(queue.try_push(1), ClosablePush::Pushed);
                assert_eq!(queue.try_push(2), ClosablePush::Full(Evicted(1)));
                queue.close();
                assert_eq!(queue.try_push(3), ClosablePush::Closed(3));
                assert_eq!(queue.lost(), 1);
                assert_eq!(queue.try_pop(), ClosablePop::Popped(2));
                assert_eq!(queue.try_pop(), ClosablePop::Closed);
            }

            /// A drain hands every element still held to its caller, oldest
            /// first, closed or not.
            #[test]
            fn a_drain_hands_back_what_the_queue_held_oldest_first() {
                let queue = $ring::<u32, 3, DropNewest, Closable>::new();
                for value in 1..=4 {
                    let _ = queue.try_push(value);
                }
                queue.close();
                let drained: Vec<u32> = queue.drain().collect();
                assert_eq!(drained, vec![1, 2, 3]);
            }

            /// A capacity is from one element to the slots the queue has, and
            /// a queue given fewer than its slots holds no more than it was
            /// given.
            #[test]
            fn a_capacity_is_held_and_one_outside_the_slots_is_refused() {
                assert_eq!(
                    $ring::<u32, 4, Refuse, Open>::with_capacity(0).err(),
                    Some(CapacityRefused {
                        capacity: 0,
                        slots: 4
                    })
                );
                assert_eq!(
                    $ring::<u32, 4, Refuse, Open>::with_capacity(5).err(),
                    Some(CapacityRefused {
                        capacity: 5,
                        slots: 4
                    })
                );
                let queue = $ring::<u32, 4, Refuse, Open>::with_capacity(2).expect("two of four");
                assert_eq!(queue.capacity(), 2);
                assert_eq!(queue.try_push(1), Ok(()));
                assert_eq!(queue.try_push(2), Ok(()));
                assert_eq!(queue.try_push(3), Err(PushError::Full(3)));
            }

            /// Over lent slots the queue holds what it was given, wraps round
            /// the run it was lent, and is refused a capacity past it.
            #[test]
            fn a_queue_over_lent_slots_holds_its_capacity_and_wraps() {
                let mut slots = [MaybeUninit::<u32>::uninit(); 3];
                assert_eq!($over::<u32, EvictOldest, Open>::slots_for(3), 3);
                assert_eq!(
                    $over::<u32, EvictOldest, Open>::over(&mut slots, 4).err(),
                    Some(CapacityRefused {
                        capacity: 4,
                        slots: 3
                    })
                );
                let queue = $over::<u32, EvictOldest, Open>::over(&mut slots, 3).expect("three");
                let mut evicted = Vec::new();
                for value in 1..=10 {
                    if let Err(Evicted(oldest)) = queue.try_push(value) {
                        evicted.push(oldest);
                    }
                }
                assert_eq!(evicted, (1..=7).collect::<Vec<_>>());
                assert_eq!(queue.lost(), 7);
                let drained: Vec<u32> = queue.drain().collect();
                assert_eq!(drained, vec![8, 9, 10]);
            }
        }
    };
}

table_cases!(locked_ring, LockedRing, LockedOver);
table_cases!(sequential_ring, SequentialRing, SequentialOver);

/// The locked ring may be a `static`: its constructor is a `const fn` and the
/// queue is shared by reference.
static FRAMES: LockedRing<u32, 2, EvictOldest, Closable> = LockedRing::new();

#[test]
fn a_locked_ring_in_a_static_is_used_by_reference() {
    assert_eq!(FRAMES.try_push(1), ClosablePush::Pushed);
    assert_eq!(FRAMES.try_push(2), ClosablePush::Pushed);
    assert_eq!(FRAMES.try_push(3), ClosablePush::Full(Evicted(1)));
    assert_eq!(FRAMES.lost(), 1);
    assert_eq!(FRAMES.try_pop(), ClosablePop::Popped(2));
}
