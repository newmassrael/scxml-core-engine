// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The sequential ring (ADR 0157 D3): the `bounded` row of a queue declared
//! `<sce:sharing>owner</sce:sharing>`, whose every producer and consumer is one
//! context.
//!
//! D1's table run with no atomic access and no fence: the ring of
//! [`ring`](super::ring), its start, length, `lost` and close plain fields,
//! every policy, the close and the drain, at exact fullness. Both sides are
//! wait-free, trivially: an operation is a bounded number of steps that nothing
//! else interleaves with.
//!
//! **One context, by type.** The queue is not `Sync`, so the compiler keeps
//! every reference to it on the thread that holds it, and every operation takes
//! `&self`, so a producer and a consumer on that thread share it as freely as
//! they like. It is `Send` when its elements are, so the context that owns it
//! can change, as the holder of a drive does (ADR 0111 D5); the hand-over of
//! the queue orders one holder's operations before the next one's.

use core::cell::UnsafeCell;
use core::marker::PhantomData;
use core::mem::MaybeUninit;

use super::ring::{CapacityRefused, Closable, Close, Core, Drain, Loses, OnFull, Slots};

/// A bounded queue that one context uses: D1's table with the full policy `P`
/// and the close `C` (ADR 0157 D3), over the slots `S`.
///
/// What it still holds when it is dropped is dropped with it;
/// [`Sequential::drain`] hands it to the caller instead.
pub struct Sequential<T, S: Slots<T>, P, C> {
    ring: UnsafeCell<Core<T, S>>,
    _rules: PhantomData<fn() -> (P, C)>,
}

/// A sequential ring that holds its own `N` slots.
pub type SequentialRing<T, const N: usize, P, C> = Sequential<T, [MaybeUninit<T>; N], P, C>;

/// A sequential ring over slots its caller lends for `'s`.
pub type SequentialOver<'s, T, P, C> = Sequential<T, &'s mut [MaybeUninit<T>], P, C>;

impl<T, const N: usize, P: OnFull, C: Close> Sequential<T, [MaybeUninit<T>; N], P, C> {
    /// The most elements a queue of this type holds: its slots. It is
    /// evaluated wherever a queue of this `N` is built, so a bound of no
    /// slots is a compile error, as the lap space of `Spsc` is.
    pub const CAPACITY: usize = {
        assert!(N > 0, "a queue's capacity must be at least one element");
        N
    };

    /// An empty queue that holds up to `N` elements.
    pub const fn new() -> Self {
        let _ = Self::CAPACITY;
        Self {
            ring: UnsafeCell::new(Core::empty([const { MaybeUninit::uninit() }; N])),
            _rules: PhantomData,
        }
    }

    /// An empty queue that holds up to `capacity` elements, from one to `N`
    /// (ADR 0111 D4).
    pub fn with_capacity(capacity: usize) -> Result<Self, CapacityRefused> {
        let _ = Self::CAPACITY;
        Ok(Self {
            ring: UnsafeCell::new(Core::with_capacity(
                [const { MaybeUninit::uninit() }; N],
                capacity,
            )?),
            _rules: PhantomData,
        })
    }
}

impl<T, const N: usize, P: OnFull, C: Close> Default for Sequential<T, [MaybeUninit<T>; N], P, C> {
    fn default() -> Self {
        Self::new()
    }
}

impl<'s, T, P: OnFull, C: Close> Sequential<T, &'s mut [MaybeUninit<T>], P, C> {
    /// An empty queue over the slots its caller lends, holding up to
    /// `capacity` elements: from one to as many as were lent
    /// ([`Sequential::slots_for`]). The queue never grows into more.
    pub fn over(slots: &'s mut [MaybeUninit<T>], capacity: usize) -> Result<Self, CapacityRefused> {
        Ok(Self {
            ring: UnsafeCell::new(Core::with_capacity(slots, capacity)?),
            _rules: PhantomData,
        })
    }
}

impl<T, S: Slots<T>, P: OnFull, C: Close> Sequential<T, S, P, C> {
    /// The slots a queue of `capacity` elements is lent: as many as it holds.
    pub const fn slots_for(capacity: usize) -> usize {
        capacity
    }

    /// Run one step of the table on the ring.
    fn with<R>(&self, step: impl FnOnce(&mut Core<T, S>) -> R) -> R {
        // SAFETY: the queue is not `Sync`, so every reference to it is on this
        // thread, and the steps passed here are this module's own, which move
        // elements and call nothing of the caller's, so no other step can begin
        // while this one holds the ring.
        step(unsafe { &mut *self.ring.get() })
    }

    /// The most elements this queue holds.
    pub fn capacity(&self) -> usize {
        self.with(|ring| ring.capacity())
    }

    /// D1's `push(v)`: the value is taken, or handed back with what the
    /// queue's policy and close say.
    pub fn try_push(&self, value: T) -> C::Push<P::Answer<T>, T> {
        self.with(|ring| ring.push::<P, C>(value))
    }

    /// D1's `pop()`: the oldest element, or what the queue's close says of an
    /// empty queue.
    pub fn try_pop(&self) -> C::Pop<T> {
        self.with(|ring| ring.pop::<C>())
    }

    /// D1's `drain()`: the queue is torn down and every element it still held
    /// is handed to the caller, oldest first.
    pub fn drain(self) -> Drain<T, S> {
        Drain::new(self.ring.into_inner())
    }
}

impl<T, S: Slots<T>, P: Loses, C: Close> Sequential<T, S, P, C> {
    /// D1's `lost()`: how many elements the queue has lost.
    pub fn lost(&self) -> u64 {
        self.with(|ring| ring.lost())
    }
}

impl<T, S: Slots<T>, P: OnFull> Sequential<T, S, P, Closable> {
    /// D1's `close()`: every later push answers `Closed` with its value, and a
    /// pop answers `Closed` once the queue holds nothing. A second close changes
    /// nothing.
    pub fn close(&self) {
        self.with(|ring| ring.close());
    }
}

#[cfg(all(test, not(loom)))]
mod tests {
    extern crate std;

    use std::cell::RefCell;
    use std::rc::Rc;
    use std::vec;
    use std::vec::Vec;

    use super::*;
    use crate::queue::ring::{ClosablePop, ClosablePush, EvictOldest, Evicted, Open, Refuse};

    /// An element that records its own drop, so a test can say which elements
    /// a step dropped and that none was dropped twice or never.
    struct Tracked {
        value: u32,
        dropped: Rc<RefCell<Vec<u32>>>,
    }

    impl Drop for Tracked {
        fn drop(&mut self) {
            self.dropped.borrow_mut().push(self.value);
        }
    }

    fn tracked(value: u32, dropped: &Rc<RefCell<Vec<u32>>>) -> Tracked {
        Tracked {
            value,
            dropped: dropped.clone(),
        }
    }

    /// Below its slot count an evicting queue writes the new element after
    /// the newest and moves its start, round the run more than once: each
    /// element read is one that was written, and each leaves once.
    #[test]
    fn an_eviction_below_the_slot_count_moves_the_start_round_the_run() {
        let dropped = Rc::new(RefCell::new(Vec::new()));
        let queue = SequentialRing::<Tracked, 3, EvictOldest, Open>::with_capacity(2)
            .expect("two of three slots");
        assert_eq!(queue.capacity(), 2);
        let mut evicted = Vec::new();
        for value in 1..=8 {
            match queue.try_push(tracked(value, &dropped)) {
                Ok(()) => {}
                Err(Evicted(oldest)) => evicted.push(oldest.value),
            }
        }
        assert_eq!(evicted, vec![1, 2, 3, 4, 5, 6]);
        assert_eq!(queue.lost(), 6);
        let popped: Vec<u32> = core::iter::from_fn(|| queue.try_pop())
            .map(|element| element.value)
            .collect();
        assert_eq!(popped, vec![7, 8]);
        let mut seen = dropped.borrow().clone();
        seen.sort_unstable();
        assert_eq!(
            seen,
            (1..=8).collect::<Vec<_>>(),
            "each element dropped once"
        );
    }

    /// A drain hands out what the queue held, oldest first; what the drain is
    /// dropped before handing out is dropped with it, once.
    #[test]
    fn a_drain_dropped_part_way_drops_the_rest_once() {
        let dropped = Rc::new(RefCell::new(Vec::new()));
        let queue = SequentialRing::<Tracked, 4, Refuse, Open>::new();
        for value in 1..=4 {
            assert!(queue.try_push(tracked(value, &dropped)).is_ok());
        }
        assert!(queue.try_pop().is_some_and(|first| first.value == 1));
        assert!(
            queue.try_push(tracked(5, &dropped)).is_ok(),
            "the start moved, so the run wraps"
        );
        let mut drain = queue.drain();
        assert_eq!(drain.len(), 4);
        assert!(drain.next().is_some_and(|second| second.value == 2));
        drop(drain);
        assert_eq!(*dropped.borrow(), vec![1, 2, 3, 4, 5]);
    }

    /// A queue dropped with elements in it drops each of them once, the
    /// closed-out push's value being the caller's and not the queue's.
    #[test]
    fn a_dropped_queue_drops_what_it_holds_and_nothing_it_handed_back() {
        let dropped = Rc::new(RefCell::new(Vec::new()));
        let queue = SequentialRing::<Tracked, 2, Refuse, Closable>::new();
        assert!(matches!(
            queue.try_push(tracked(1, &dropped)),
            ClosablePush::Pushed
        ));
        assert!(matches!(
            queue.try_push(tracked(2, &dropped)),
            ClosablePush::Pushed
        ));
        queue.close();
        let back = match queue.try_push(tracked(3, &dropped)) {
            ClosablePush::Closed(back) => back,
            _ => panic!("a closed queue hands the value back"),
        };
        drop(queue);
        assert_eq!(*dropped.borrow(), vec![1, 2]);
        drop(back);
        assert_eq!(*dropped.borrow(), vec![1, 2, 3]);
    }

    /// The constructor runs at compile time, and what it gives is an empty
    /// queue that is open.
    #[test]
    fn a_queue_built_at_compile_time_is_empty_and_open() {
        let queue = const { SequentialRing::<u32, 4, EvictOldest, Closable>::new() };
        assert_eq!(queue.try_pop(), ClosablePop::Empty);
        assert_eq!(queue.lost(), 0);
        assert_eq!(queue.capacity(), 4);
    }
}
