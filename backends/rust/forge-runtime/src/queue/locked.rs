// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The locked ring (ADR 0157 D3): the `bounded` row of every `shared` queue
//! that drops, evicts or closes, for any number of producers and consumers.
//!
//! D1's table is run as written under one lock over the ring of
//! [`ring`](super::ring): the start, the length, `lost` and the close are plain
//! fields that only a holder of the lock reads or writes. Every operation is
//! one step of the table inside one critical section, so each is linearizable
//! at the section, a read of `lost` included, and close and drain are atomic
//! by construction. It is Hoare's bounded buffer (Hoare 1974) without the
//! waiting, which is the host's (D3, "Waiting").
//!
//! **Nothing but the table runs under the lock.** An element is moved in or
//! out and never dropped or cloned inside the section, and no caller code is
//! called from it, so a caller whose disposal of an evicted element re-enters
//! the queue cannot deadlock on it.
//!
//! **The lock.** Under the `std` feature it is `std::sync::Mutex`; without it,
//! under the `critical-section` feature, it is a section of the
//! `critical-section` crate, which the target implements (interrupts masked on a
//! single core, a spin lock or the host's mutex elsewhere). A build with
//! neither has no lock to take and so no `locked` module. A build with
//! `--cfg loom` takes loom's mutex, so the models check this text.
//!
//! **Progress** is `blocking` on both sides: a holder stopped inside the
//! section stops the others.

use core::marker::PhantomData;
use core::mem::MaybeUninit;

use super::ring::{CapacityRefused, Closable, Close, Core, Drain, Loses, OnFull, Slots};

/// A bounded queue under one lock: D1's table with the full policy `P` and
/// the close `C` (ADR 0157 D3), over the slots `S`.
///
/// Every operation takes `&self`, so the queue is shared by reference, a
/// `static` included, between as many producers and consumers as there are.
/// What it still holds when it is dropped is dropped with it; [`Locked::drain`]
/// hands it to the caller instead.
pub struct Locked<T, S: Slots<T>, P, C> {
    ring: Lock<Core<T, S>>,
    _rules: PhantomData<fn() -> (P, C)>,
}

/// A locked ring that holds its own `N` slots.
pub type LockedRing<T, const N: usize, P, C> = Locked<T, [MaybeUninit<T>; N], P, C>;

/// A locked ring over slots its caller lends for `'s`.
pub type LockedOver<'s, T, P, C> = Locked<T, &'s mut [MaybeUninit<T>], P, C>;

impl<T, const N: usize, P: OnFull, C: Close> Locked<T, [MaybeUninit<T>; N], P, C> {
    /// The most elements a queue of this type holds: its slots. It is
    /// evaluated wherever a queue of this `N` is built, so a bound of no
    /// slots is a compile error, as the lap space of `Spsc` is.
    pub const CAPACITY: usize = {
        assert!(N > 0, "a queue's capacity must be at least one element");
        N
    };

    /// An empty queue that holds up to `N` elements.
    #[cfg(not(loom))]
    pub const fn new() -> Self {
        let _ = Self::CAPACITY;
        Self {
            ring: Lock::new(Core::empty([const { MaybeUninit::uninit() }; N])),
            _rules: PhantomData,
        }
    }

    /// An empty queue that holds up to `N` elements. Loom's mutex has no
    /// `const` constructor, so the loom build's is an ordinary function.
    #[cfg(loom)]
    pub fn new() -> Self {
        let _ = Self::CAPACITY;
        Self {
            ring: Lock::new(Core::empty(core::array::from_fn(|_| MaybeUninit::uninit()))),
            _rules: PhantomData,
        }
    }

    /// An empty queue that holds up to `capacity` elements, from one to `N`
    /// (ADR 0111 D4).
    pub fn with_capacity(capacity: usize) -> Result<Self, CapacityRefused> {
        let _ = Self::CAPACITY;
        Ok(Self {
            ring: Lock::new(Core::with_capacity(
                core::array::from_fn(|_| MaybeUninit::uninit()),
                capacity,
            )?),
            _rules: PhantomData,
        })
    }
}

impl<T, const N: usize, P: OnFull, C: Close> Default for Locked<T, [MaybeUninit<T>; N], P, C> {
    fn default() -> Self {
        Self::new()
    }
}

impl<'s, T, P: OnFull, C: Close> Locked<T, &'s mut [MaybeUninit<T>], P, C> {
    /// An empty queue over the slots its caller lends, holding up to
    /// `capacity` elements: from one to as many as were lent
    /// ([`Locked::slots_for`]). The queue never grows into more.
    pub fn over(slots: &'s mut [MaybeUninit<T>], capacity: usize) -> Result<Self, CapacityRefused> {
        Ok(Self {
            ring: Lock::new(Core::with_capacity(slots, capacity)?),
            _rules: PhantomData,
        })
    }
}

impl<T, S: Slots<T>, P: OnFull, C: Close> Locked<T, S, P, C> {
    /// The slots a queue of `capacity` elements is lent: as many as it holds.
    pub const fn slots_for(capacity: usize) -> usize {
        capacity
    }

    /// The most elements this queue holds.
    pub fn capacity(&self) -> usize {
        self.ring.with(|ring| ring.capacity())
    }

    /// D1's `push(v)`: the value is taken, or handed back with what the
    /// queue's policy and close say.
    pub fn try_push(&self, value: T) -> C::Push<P::Answer<T>, T> {
        self.ring.with(|ring| ring.push::<P, C>(value))
    }

    /// D1's `pop()`: the oldest element, or what the queue's close says of an
    /// empty queue.
    pub fn try_pop(&self) -> C::Pop<T> {
        self.ring.with(|ring| ring.pop::<C>())
    }

    /// D1's `drain()`: the queue is torn down and every element it still held
    /// is handed to the caller, oldest first. It takes the queue by value, so
    /// no other operation can follow it.
    pub fn drain(self) -> Drain<T, S> {
        Drain::new(self.ring.into_inner())
    }
}

impl<T, S: Slots<T>, P: Loses, C: Close> Locked<T, S, P, C> {
    /// D1's `lost()`: how many elements the queue has lost, read under the
    /// lock, so a read after a push that dropped or evicted counts it and no
    /// read counts a loss that came after it.
    pub fn lost(&self) -> u64 {
        self.ring.with(|ring| ring.lost())
    }
}

impl<T, S: Slots<T>, P: OnFull> Locked<T, S, P, Closable> {
    /// D1's `close()`: every later push answers `Closed` with its value, and a
    /// pop answers `Closed` once the queue holds nothing. A second close changes
    /// nothing.
    pub fn close(&self) {
        self.ring.with(|ring| ring.close());
    }
}

// ─── The lock ───

/// What the ring is held under: one of three by the build, each with the same
/// three operations.
#[cfg(loom)]
struct Lock<V>(loom::sync::Mutex<V>);

#[cfg(loom)]
impl<V> Lock<V> {
    fn new(value: V) -> Self {
        Self(loom::sync::Mutex::new(value))
    }

    fn with<R>(&self, f: impl FnOnce(&mut V) -> R) -> R {
        let mut held = self
            .0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        f(&mut held)
    }

    fn into_inner(self) -> V {
        self.0
            .into_inner()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }
}

#[cfg(all(not(loom), feature = "std"))]
struct Lock<V>(std::sync::Mutex<V>);

#[cfg(all(not(loom), feature = "std"))]
impl<V> Lock<V> {
    const fn new(value: V) -> Self {
        Self(std::sync::Mutex::new(value))
    }

    /// Nothing that runs under the lock panics, so a poisoned lock is one a
    /// caller's thread was torn down beside, and the ring in it is whole.
    fn with<R>(&self, f: impl FnOnce(&mut V) -> R) -> R {
        let mut held = self
            .0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        f(&mut held)
    }

    fn into_inner(self) -> V {
        self.0
            .into_inner()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }
}

#[cfg(all(not(loom), not(feature = "std"), feature = "critical-section"))]
struct Lock<V>(critical_section::Mutex<core::cell::RefCell<V>>);

#[cfg(all(not(loom), not(feature = "std"), feature = "critical-section"))]
impl<V> Lock<V> {
    const fn new(value: V) -> Self {
        Self(critical_section::Mutex::new(core::cell::RefCell::new(
            value,
        )))
    }

    /// The section excludes every other context, and nothing that runs in it
    /// takes the lock again, so the borrow below is the only one.
    fn with<R>(&self, f: impl FnOnce(&mut V) -> R) -> R {
        critical_section::with(|section| {
            let mut held = self.0.borrow_ref_mut(section);
            f(&mut held)
        })
    }

    fn into_inner(self) -> V {
        self.0.into_inner().into_inner()
    }
}
