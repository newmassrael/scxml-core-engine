// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The bounded ring that ADR 0157 D1's table runs over, and the types a queue
//! that drops, evicts or closes answers with: the runtime half of the
//! `queue` kind's full policy and close.
//!
//! Two rows run the table as written: the `locked` ring, under one lock, for
//! producers and consumers in different contexts, and the `sequential` ring, for a queue whose every producer and
//! consumer is one context. Both keep the state of D1 as plain fields beside
//! the slots: where the oldest element is, how many there are, how many were
//! lost and whether the queue is closed. This module holds that state and the
//! one implementation of each step of the table; the rows differ only in what
//! keeps two contexts from running a step at once.
//!
//! **What a queue is told at its type.** A queue's full policy ([`Refuse`],
//! [`DropNewest`], [`EvictOldest`]) and whether it closes ([`Open`],
//! [`Closable`]) are type parameters, so a push answers with exactly the arms
//! its policy can produce and a pop with `Closed` only where a close can
//! happen (D1, "The outcome type is the policy's"):
//!
//! | Policy | Push, not closable | Push, closable |
//! |---|---|---|
//! | [`Refuse`] | `Result<(), PushError<T>>` | `ClosablePush<PushError<T>, T>` |
//! | [`DropNewest`] | `Result<(), Dropped<T>>` | `ClosablePush<Dropped<T>, T>` |
//! | [`EvictOldest`] | `Result<(), Evicted<T>>` | `ClosablePush<Evicted<T>, T>` |
//!
//! A pop answers `Option<T>` on a queue that does not close and
//! `ClosablePop<T>` on one that does. A refusal is the [`PushError`] every
//! other row answers, so a queue that refuses is handled the same way whichever
//! row the table gave it.
//!
//! **Hand-back, never disposal.** Every element the queue does not deliver goes
//! back to the push that lost it, by move: a dropped push's own value, an
//! evicted push's oldest element, a closed-out push's value. No step runs
//! element code, so nothing a caller wrote runs while a row holds its lock.
//!
//! **Storage.** A queue holds its own `N` slots (`[MaybeUninit<T>; N]`), or
//! is made over slots its caller lends (`&mut [MaybeUninit<T>]`); either way
//! it is given a capacity `c` from one to the slots it has, and never holds
//! more. An empty queue built over its own slots at their full count is all zero
//! in its state, so its constructor is a `const fn`.

use core::marker::PhantomData;
use core::mem::MaybeUninit;

use super::PushError;

mod sealed {
    /// Closes the traits of this module to the types it defines: a policy, a
    /// close or a storage is one the rows were written for.
    pub trait Sealed {}
}

// ─── Storage ───

/// The slots a ring holds its elements in: its own array, or a run its caller
/// lends.
pub trait Slots<T>: sealed::Sealed {
    /// How many slots there are, the most elements the queue can be given.
    fn count(&self) -> usize;
    /// The slots, written and read by the ring alone.
    #[doc(hidden)]
    fn as_mut_slots(&mut self) -> &mut [MaybeUninit<T>];
}

impl<T, const N: usize> sealed::Sealed for [MaybeUninit<T>; N] {}

impl<T, const N: usize> Slots<T> for [MaybeUninit<T>; N] {
    fn count(&self) -> usize {
        N
    }

    fn as_mut_slots(&mut self) -> &mut [MaybeUninit<T>] {
        self
    }
}

impl<T> sealed::Sealed for &mut [MaybeUninit<T>] {}

impl<T> Slots<T> for &mut [MaybeUninit<T>] {
    fn count(&self) -> usize {
        self.len()
    }

    fn as_mut_slots(&mut self) -> &mut [MaybeUninit<T>] {
        self
    }
}

/// Why a queue was not built with the capacity asked of it: a queue holds from
/// one element to as many as it has slots (ADR 0157 D3, "Storage the caller
/// lends").
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CapacityRefused {
    /// The capacity asked for.
    pub capacity: usize,
    /// The slots the queue has: its bound, or the length of the run lent.
    pub slots: usize,
}

impl core::fmt::Display for CapacityRefused {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(
            f,
            "a capacity of {} asked of a queue with {} slots: it holds from one element to as many as it has slots",
            self.capacity, self.slots
        )
    }
}

// ─── The full policy ───

/// What a push that meets the queue full does (`<sce:on-full>`), fixed for the
/// queue by its type.
pub trait OnFull: sealed::Sealed {
    /// What the push hands back when it meets the queue full.
    type Answer<T>;
    /// The step of D1's table for a push that meets the queue full.
    #[doc(hidden)]
    fn when_full<T, S: Slots<T>>(ring: &mut Core<T, S>, value: T) -> Self::Answer<T>;
}

/// A policy under which the queue loses elements, and so has a count of them
/// to read (`lost()`). A queue that refuses loses nothing: the refused push
/// still holds its value.
pub trait Loses: OnFull {}

/// The push is refused and keeps its value (`refuse`, the default).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Refuse;

/// The push's own value is handed back and counted as lost (`drop-newest`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct DropNewest;

/// The oldest element is handed back and counted as lost, and the push takes
/// its place at the end (`evict-oldest`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct EvictOldest;

/// A push's value that a full queue dropped, handed back to the push.
#[must_use = "a dropped element is the caller's to dispose of"]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Dropped<T>(pub T);

/// The oldest element, which a push into a full queue evicted, handed back to
/// that push.
#[must_use = "an evicted element is the caller's to dispose of"]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Evicted<T>(pub T);

impl<T> Dropped<T> {
    /// The element handed back.
    pub fn into_inner(self) -> T {
        self.0
    }
}

impl<T> Evicted<T> {
    /// The element handed back.
    pub fn into_inner(self) -> T {
        self.0
    }
}

impl sealed::Sealed for Refuse {}
impl sealed::Sealed for DropNewest {}
impl sealed::Sealed for EvictOldest {}

impl OnFull for Refuse {
    type Answer<T> = PushError<T>;

    fn when_full<T, S: Slots<T>>(_ring: &mut Core<T, S>, value: T) -> PushError<T> {
        PushError::Full(value)
    }
}

impl OnFull for DropNewest {
    type Answer<T> = Dropped<T>;

    fn when_full<T, S: Slots<T>>(ring: &mut Core<T, S>, value: T) -> Dropped<T> {
        ring.count_loss();
        Dropped(value)
    }
}

impl OnFull for EvictOldest {
    type Answer<T> = Evicted<T>;

    fn when_full<T, S: Slots<T>>(ring: &mut Core<T, S>, value: T) -> Evicted<T> {
        Evicted(ring.evict(value))
    }
}

impl Loses for DropNewest {}
impl Loses for EvictOldest {}

// ─── The close ───

/// Whether the queue has D1's `close` (`<sce:closable/>`), fixed for the queue
/// by its type. A queue that closes and one that does not are two types, and
/// only the first answers `Closed`.
pub trait Close: sealed::Sealed {
    /// What a push answers, `A` being its policy's answer to a full queue.
    type Push<A, T>;
    /// What a pop answers.
    type Pop<T>;
    /// The proof that the queue is closed: a value only a closable queue can
    /// hold.
    #[doc(hidden)]
    type Shut: Copy;
    /// The proof, when the queue is closed.
    #[doc(hidden)]
    fn shut(closed: bool) -> Option<Self::Shut>;
    #[doc(hidden)]
    fn pushed<A, T>() -> Self::Push<A, T>;
    #[doc(hidden)]
    fn full<A, T>(answer: A) -> Self::Push<A, T>;
    #[doc(hidden)]
    fn closed_out<A, T>(shut: Self::Shut, value: T) -> Self::Push<A, T>;
    #[doc(hidden)]
    fn popped<T>(value: T) -> Self::Pop<T>;
    #[doc(hidden)]
    fn nothing<T>(shut: Option<Self::Shut>) -> Self::Pop<T>;
}

/// A queue with no close: a push answers `Result<(), A>` and a pop
/// `Option<T>`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Open;

/// A queue with D1's close: a push answers [`ClosablePush`] and a pop
/// [`ClosablePop`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Closable;

/// What a push into a closable queue answers.
#[must_use = "a push that was not taken hands its element back"]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClosablePush<A, T> {
    /// The push took its value.
    Pushed,
    /// The push met the queue full, and `A` is what its policy handed back:
    /// the value refused or dropped, or the oldest element evicted.
    Full(A),
    /// The queue was closed, and the value is handed back.
    Closed(T),
}

/// What a pop of a closable queue answers.
#[must_use = "a popped element is the caller's"]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClosablePop<T> {
    /// The oldest element.
    Popped(T),
    /// The queue holds nothing and is not closed.
    Empty,
    /// The queue holds nothing and is closed: no push can add to it, so every
    /// later pop answers the same.
    Closed,
}

impl sealed::Sealed for Open {}
impl sealed::Sealed for Closable {}

impl Close for Open {
    type Push<A, T> = Result<(), A>;
    type Pop<T> = Option<T>;
    type Shut = core::convert::Infallible;

    fn shut(_closed: bool) -> Option<Self::Shut> {
        None
    }

    fn pushed<A, T>() -> Result<(), A> {
        Ok(())
    }

    fn full<A, T>(answer: A) -> Result<(), A> {
        Err(answer)
    }

    fn closed_out<A, T>(shut: Self::Shut, _value: T) -> Result<(), A> {
        match shut {}
    }

    fn popped<T>(value: T) -> Option<T> {
        Some(value)
    }

    fn nothing<T>(_shut: Option<Self::Shut>) -> Option<T> {
        None
    }
}

impl Close for Closable {
    type Push<A, T> = ClosablePush<A, T>;
    type Pop<T> = ClosablePop<T>;
    type Shut = ();

    fn shut(closed: bool) -> Option<()> {
        closed.then_some(())
    }

    fn pushed<A, T>() -> ClosablePush<A, T> {
        ClosablePush::Pushed
    }

    fn full<A, T>(answer: A) -> ClosablePush<A, T> {
        ClosablePush::Full(answer)
    }

    fn closed_out<A, T>(_shut: (), value: T) -> ClosablePush<A, T> {
        ClosablePush::Closed(value)
    }

    fn popped<T>(value: T) -> ClosablePop<T> {
        ClosablePop::Popped(value)
    }

    fn nothing<T>(shut: Option<()>) -> ClosablePop<T> {
        match shut {
            Some(()) => ClosablePop::Closed,
            None => ClosablePop::Empty,
        }
    }
}

// ─── The state and the steps ───

/// D1's state over a run of slots: the elements are the `len` slots from
/// `start`, wrapping at the end of the run. Every field is zero in an empty
/// queue given all its slots, `withheld` being the slots past the capacity
/// rather than the capacity itself.
///
/// Neither row names this type outside the crate; it is public only because
/// the steps of a policy are written against it.
#[doc(hidden)]
pub struct Core<T, S: Slots<T>> {
    /// The slot of the oldest element.
    start: usize,
    /// How many elements the queue holds.
    len: usize,
    /// The slots the queue was not given: its capacity is the slots less these.
    withheld: usize,
    /// The elements lost, saturating at `u64::MAX`.
    lost: u64,
    /// Whether the queue was closed. Only a closable queue sets it.
    closed: bool,
    slots: S,
    _elements: PhantomData<T>,
}

impl<T, S: Slots<T>> Core<T, S> {
    /// An empty queue over all of `slots`.
    pub(crate) const fn empty(slots: S) -> Self {
        Self {
            start: 0,
            len: 0,
            withheld: 0,
            lost: 0,
            closed: false,
            slots,
            _elements: PhantomData,
        }
    }

    /// An empty queue over `slots` that holds at most `capacity` elements.
    pub(crate) fn with_capacity(slots: S, capacity: usize) -> Result<Self, CapacityRefused> {
        let count = slots.count();
        if capacity == 0 || capacity > count {
            return Err(CapacityRefused {
                capacity,
                slots: count,
            });
        }
        Ok(Self {
            start: 0,
            len: 0,
            withheld: count - capacity,
            lost: 0,
            closed: false,
            slots,
            _elements: PhantomData,
        })
    }

    /// The most elements the queue holds.
    pub(crate) fn capacity(&self) -> usize {
        self.slots.count() - self.withheld
    }

    /// How many elements the queue holds.
    pub(crate) fn len(&self) -> usize {
        self.len
    }

    /// The slot after `slot`, wrapping at the end of the run.
    fn after(&self, slot: usize) -> usize {
        if slot + 1 == self.slots.count() {
            0
        } else {
            slot + 1
        }
    }

    /// The slot `offset` places after the oldest element's. `start` and
    /// `offset` are each below the slot count, so one subtraction wraps it.
    fn at(&self, offset: usize) -> usize {
        let slot = self.start + offset;
        let count = self.slots.count();
        if slot >= count {
            slot - count
        } else {
            slot
        }
    }

    /// D1's `push(v)`.
    pub(crate) fn push<P: OnFull, C: Close>(&mut self, value: T) -> C::Push<P::Answer<T>, T> {
        if let Some(shut) = C::shut(self.closed) {
            return C::closed_out::<P::Answer<T>, T>(shut, value);
        }
        if self.len < self.capacity() {
            let slot = self.at(self.len);
            self.slots.as_mut_slots()[slot] = MaybeUninit::new(value);
            self.len += 1;
            return C::pushed::<P::Answer<T>, T>();
        }
        let answer = P::when_full(self, value);
        C::full::<P::Answer<T>, T>(answer)
    }

    /// D1's `pop()`.
    pub(crate) fn pop<C: Close>(&mut self) -> C::Pop<T> {
        match self.take_oldest() {
            Some(value) => C::popped(value),
            None => C::nothing(C::shut(self.closed)),
        }
    }

    /// D1's `close()`. A second close changes nothing.
    pub(crate) fn close(&mut self) {
        self.closed = true;
    }

    /// D1's `lost()`.
    pub(crate) fn lost(&self) -> u64 {
        self.lost
    }

    /// Count one element lost.
    fn count_loss(&mut self) {
        self.lost = self.lost.saturating_add(1);
    }

    /// The eviction of a full queue: the oldest element leaves, `value` takes
    /// the slot after the newest, and the start moves on by one, so no other
    /// element is moved.
    fn evict(&mut self, value: T) -> T {
        let oldest = self.start;
        // At a capacity of every slot this is the oldest element's own slot,
        // which is read below before it is written.
        let end = self.at(self.len);
        let slots = self.slots.as_mut_slots();
        // SAFETY: the queue is full and its capacity is at least one, so the
        // slot at `start` holds the oldest element, which is moved out once
        // here and is not read again until it is written.
        let evicted = unsafe { slots[oldest].assume_init_read() };
        slots[end] = MaybeUninit::new(value);
        self.start = self.after(oldest);
        self.count_loss();
        evicted
    }

    /// Move the oldest element out, if there is one.
    fn take_oldest(&mut self) -> Option<T> {
        if self.len == 0 {
            return None;
        }
        let oldest = self.start;
        // SAFETY: the queue holds an element, so the slot at `start` holds the
        // oldest one, which leaves the queue here and is not read again until
        // a push writes the slot.
        let value = unsafe { self.slots.as_mut_slots()[oldest].assume_init_read() };
        self.start = self.after(oldest);
        self.len -= 1;
        Some(value)
    }
}

impl<T, S: Slots<T>> Drop for Core<T, S> {
    /// What the queue still holds is dropped with it, as Rust's teardown is
    /// (ADR 0157 D1, "A drain is the teardown"): nothing else can reach the
    /// queue while it is dropped.
    fn drop(&mut self) {
        while self.take_oldest().is_some() {}
    }
}

/// D1's `drain()`: every element the queue still held when it was torn down,
/// oldest first. The queue is gone once this exists; an element the iterator
/// is dropped before handing out is dropped with it.
pub struct Drain<T, S: Slots<T>> {
    ring: Core<T, S>,
}

impl<T, S: Slots<T>> Drain<T, S> {
    pub(crate) fn new(ring: Core<T, S>) -> Self {
        Self { ring }
    }
}

impl<T, S: Slots<T>> Iterator for Drain<T, S> {
    type Item = T;

    fn next(&mut self) -> Option<T> {
        self.ring.take_oldest()
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        let len = self.ring.len();
        (len, Some(len))
    }
}

impl<T, S: Slots<T>> ExactSizeIterator for Drain<T, S> {}

impl<T, S: Slots<T>> core::iter::FusedIterator for Drain<T, S> {}
