// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! Queues that hand elements from one execution context to another — the
//! runtime half of `sce:kind="queue"` (SCE Protocol-Synthesis RFC
//! §synth-5-P).
//!
//! The document states a contract and names no algorithm; each algorithm
//! the kind's selection table names lives here once. The contract every one
//! of them keeps: linearizable FIFO in which the push of an element
//! happens-before the pop that returns it, never holding more than the
//! capacity declared and holding exactly that when nothing is running. The
//! [`scq`] rows may refuse a push while another participant's operation holds
//! a slot; the Lamport row never does. Memory ordering is not a parameter —
//! it is part of each algorithm.
//!
//! Modules:
//! - [`spsc`] — the `bounded` row for one producer and one consumer: a
//!   Lamport ring, wait-free on both sides.
//! - [`scq`] — the `bounded` row for any other cardinality: Nikolaev's SCQ
//!   data queue, lock-free on both sides. It is absent on a target without
//!   64-bit atomics, which is the target the RFC refuses that row for.
//! - [`intrusive`] — the `intrusive` storage mode: Vyukov's MPSC list over
//!   an array of [`intrusive::Node`]s the caller owns, each holding an
//!   element and the `u32` link the list threads through it. Push is
//!   wait-free and cannot fail; pop is `blocking`, and may
//!   answer "empty" while a push is in flight. It needs only 32-bit atomics,
//!   and a swap of one: it is absent on a target whose 32-bit atomics are
//!   loads and stores alone (ARMv6-M, `thumbv6m-none-eabi`).
//!
//! - [`linked`] — the `segmented` row for one producer and one consumer:
//!   linked Lamport rings, wait-free but for the allocator. The two handles
//!   are taken once each with a compare-and-swap of a flag, so it is absent
//!   where there is none of 8 bits.
//! - [`lscq`] — the `segmented` row for any other cardinality: LSCQ, a list of
//!   SCQ rings reclaimed through a hazard-pointer [`hazard::HazardDomain`],
//!   lock-free but for the allocator. Like [`scq`] it needs 64-bit atomics.
//! - [`hazard`] — the hazard-pointer domain a `segmented` queue reclaims its
//!   segments through. It compares and swaps a flag and a pointer and adds to
//!   a word, so it is absent where those are not atomic.
//! - [`ring`] — the ring ADR 0157 D1's table runs over: its full policies
//!   ([`ring::Refuse`], [`ring::DropNewest`], [`ring::EvictOldest`]), its close
//!   ([`ring::Open`], [`ring::Closable`]) and what a push and a pop answer,
//!   shared by the two rows below.
//! - `locked` — the `bounded` row of a `shared` queue that drops, evicts or
//!   closes (ADR 0157 D3): the ring under one lock, `blocking` on both sides,
//!   for any number of producers and consumers. Present under the `std` or the
//!   `critical-section` feature, which gives it its lock.
//! - [`sequential`] — the `bounded` row of an `owner` queue (ADR 0157 D3): the
//!   ring in one context, wait-free on both sides with no atomic access, and
//!   not `Sync`, so the compiler keeps it in that context.
//! - `wait` — the order a party that waits for a queue keeps with it (ADR
//!   0157 D3, "Waiting"): an `EventCount` per side, registered, tried
//!   again and then waited on, so that no wake-up is lost. Present under the
//!   `std` feature, whose condition variable a wait parks on.
//!
//! A module that needs a read-modify-write atomic the target lacks is absent
//! there, as [`scq`] is without 64-bit atomics, and a build for the target
//! finds out by not seeing the module and not by failing inside it. [`spsc`]
//! uses loads and stores alone and is on every target.
//! - [`allocator`] — the [`allocator::SegmentAllocator`] a `segmented` queue is
//!   injected with, and the progress it declares.
//!
//! No global state, no threads (SCE_FORGE.md §2.1, C1/C2): a queue owns its
//! storage, and where it lives is the caller's choice. A `bounded` or
//! `intrusive` queue allocates nothing. A `segmented` one allocates only through
//! the allocator it is given, so the crate links no `alloc` and has no default.

pub mod allocator;
#[cfg(all(target_has_atomic = "8", target_has_atomic = "ptr"))]
pub mod hazard;
#[cfg(target_has_atomic = "32")]
pub mod intrusive;
#[cfg(target_has_atomic = "8")]
pub mod linked;
#[cfg(any(loom, feature = "std", feature = "critical-section"))]
pub mod locked;
#[cfg(target_has_atomic = "64")]
pub mod lscq;
pub mod ring;
#[cfg(target_has_atomic = "64")]
pub mod scq;
pub mod sequential;
pub mod spsc;
#[cfg(any(loom, feature = "std"))]
pub mod wait;

// Visible to the crate so the broadcast log (ADR 0062) is written against the
// same atomics and cells, and so the same `--cfg loom` swap reaches it.
pub(crate) mod sync;

/// Keeps what it wraps on a cache line of its own, so two indices that two
/// cores update do not contend for one. It costs a cache line each and
/// changes nothing about correctness.
#[repr(align(64))]
pub(crate) struct Padded<T>(pub(crate) T);

/// Why a push did not take its element. The element comes back, so the
/// caller decides what happens to it.
///
/// One type for every storage mode, so generated code handles one error
/// whatever the document chose. A `bounded` queue only ever reports
/// [`PushError::Full`]; [`PushError::OutOfMemory`] is the `segmented`
/// storage mode's, reported when its injected allocator refuses a segment.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PushError<T> {
    /// The queue held its declared capacity.
    Full(T),
    /// A `segmented` queue's allocator refused a new segment.
    OutOfMemory(T),
}

impl<T> PushError<T> {
    /// The element the push did not take.
    pub fn into_inner(self) -> T {
        match self {
            PushError::Full(value) | PushError::OutOfMemory(value) => value,
        }
    }
}
