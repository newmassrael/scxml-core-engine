// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The door's table of the handles a host holds of what a machine keeps for
//! it (docs/adr/0111, D3, "What the host holds, it ends by saying so", as
//! amended 2026-12-05): the behaviour `docs/formal/HostHandle.tla` states.
//!
//! A document names each kind of handle (`<sce:host-handle kind="session"
//! capacity="4" released="session.released"/>`), and the door keeps a table of
//! `capacity` entries per kind, each named by SCE's one generational index,
//! [`SlotIndex`]. The host takes an entry before it tells the machine of the
//! object ([`HandleTable::take`], or [`HandleTable::take_in`] for a kind taken in
//! a handle of its scope's kind), passes the entry's index in the event that
//! declares the object, and ends it by saying so: [`HostHandle::release`], which
//! posts the kind's `released`, and, for a kind that names `delivery-ended`,
//! [`HostHandle::end_delivery`], which posts that. Each is posted at most once,
//! and its data is the record `sce:std/host/handle_end.scxml` ([`HandleEnd`]).
//! The machine ends a handle from its side by `<sce:handle-end>`
//! ([`HandleTable::machine_end`]); the host's later release then answers
//! [`EndAnswer::Ended`] and posts nothing. An entry is free again, its
//! generation advanced, only when both holders have let it go: the machine by
//! taking its `released` ([`HandleTable::taken`]) or by its own end, the host by
//! its release or by its value's end.
//!
//! - A scope ends at once. Ending a handle ends every handle taken in it, and
//!   every handle taken in those, in the same step, told by the scope's own
//!   `released`, whose `scoped` counts them; no end is posted for each
//!   ([`ScopedKind`]).
//! - An end is never lost. One that finds the inbox full is held in its entry
//!   and posted by [`HandleTable::flush`], before any later end of the entry.
//! - No run starts after the delivery ended. The adapter starts a run of an
//!   output for a handle only while its delivery has not ended
//!   ([`HostHandle::start_run`]): the check and the latch are one
//!   compare-and-swap of the entry's word, and an end sets its bit in that
//!   word, so no run starts after it (`NoRunAfterDeliveryEnded`). An adapter
//!   whose API waits for the last run closes the delivery
//!   ([`HostHandle::close_delivery`]), waits until [`HostHandle::runs`] is zero,
//!   and then ends it.
//! - A host value dropped without its end ends the handle as its release
//!   would, marked [`How::Dropped`], and is reported to the deployment's
//!   [`ContractObserver`] as `handle/dropped`. A value whose end had come
//!   another way (its scope's, the machine's, the run's) is let go of when it
//!   is dropped, and nothing is reported.
//! - Each step a table takes is told to the same observer
//!   ([`ContractObserver::stepped`]) as the action of `HostHandle.tla` it is,
//!   with the handle's kind and index, so a run's trace holds the door's steps
//!   and is judged a behaviour of that model (the Rust runtime's
//!   `trace_port::Tracing`). The run's end is the door's step, told by the
//!   generated door.
//!
//! # The door
//!
//! A generated machine whose document declares kinds of handle has the door
//! of them: `<Machine>HostHandleStorage`, the entries of every kind, and
//! `<Machine>HostHandles`, a table of each kind over them ([`HandleTable::whole`]),
//! posting into an inbox of the machine ([`HandleEndInbox`], through each
//! kind's [`KindSink`]) the input the machine's [`HostHandleEnds`] makes of
//! an end. Both are made in constant expressions, so a deployment declares
//! them in `static`s. The host takes its handles from the door, and the
//! machine's engine acts on the same door ([`HostHandleDoor`]), attached with
//! `Engine::attach_host_handles`: a `<sce:handle-end>` ends the handle, the
//! engine tells the table each end it takes off its queue, flushes the ends
//! held for a full inbox once it has drained it, and ends every handle when
//! the run ends.
//!
//! # The entry
//!
//! An entry is one atomic word ([`word`]) that holds its state, its
//! delivery-ended bit, the ends it holds and the adapter's count of runs in
//! progress, beside the entry's generation and, for a kind with a scope, the
//! index of the handle it was taken in. Those two change only while the word
//! gives the entry to the one party that writes them: the taker between its
//! reservation and its publication, and the party whose step let the entry go,
//! while the word is closing. So every transition of an entry is one
//! compare-and-swap of its word, and an empty entry is all zero
//! ([`HandleEntry::EMPTY`]): a table over a `static` span lies in `.bss`.
//!
//! The span is the caller's (the Lent contract, docs/adr/0146): a table is made
//! over the first `count` entries of it, its length checked once there.

use core::mem::ManuallyDrop;

use portable_atomic::{AtomicU32, AtomicU64, Ordering};
use sce_contract_observer::{
    ContractObserver, DoorStep, EndTold, HandleOp, HandleStep, Report, Unobserved,
};
use sce_portable_bytes::SlotIndex;

use crate::inbox::InboxInputOf;
use crate::policy::StatePolicy;

use self::word::{
    CLOSING, DELIVERY_ENDED, HELD_DELIVERY_ENDED, HELD_DELIVERY_ENDED_DROPPED, HELD_RELEASED,
    HELD_RELEASED_DROPPED, HOST, HOST_ENDED, HOST_LIVE, HOST_NONE, MACHINE, PHASE, REFUSED,
    RESERVED, RETIRED, RUN, RUNS, SETTLED, TAKING, TOLD_DELIVERY_ENDED, WITH_SCOPE,
};

/// The layout of an entry's word, published so that an adapter written in
/// another language reads the same bits (docs/adr/0111, D3, "The table lies in
/// storage the caller may hold").
pub mod word {
    /// The bits of the host's value: [`HOST_NONE`], [`HOST_LIVE`] or
    /// [`HOST_ENDED`].
    pub const HOST: u32 = 0b11;
    /// The host holds no value of the entry.
    pub const HOST_NONE: u32 = 0;
    /// The host's value is live.
    pub const HOST_LIVE: u32 = 1;
    /// The host still holds its value, but its end came another way (the
    /// machine's, its scope's, the run's): the value answers ended.
    pub const HOST_ENDED: u32 = 2;
    /// The machine holds the entry.
    pub const MACHINE: u32 = 1 << 2;
    /// The entry's delivery has ended: no run of an output for it starts.
    pub const DELIVERY_ENDED: u32 = 1 << 3;
    /// The kind's `delivery-ended` was made for the entry, posted or held.
    pub const TOLD_DELIVERY_ENDED: u32 = 1 << 4;
    /// The entry holds a `delivery-ended` the inbox had no room for.
    pub const HELD_DELIVERY_ENDED: u32 = 1 << 5;
    /// The entry holds a `released` the inbox had no room for.
    pub const HELD_RELEASED: u32 = 1 << 6;
    /// The `delivery-ended` the entry holds is of a value dropped without its
    /// end.
    pub const HELD_DELIVERY_ENDED_DROPPED: u32 = 1 << 7;
    /// The `released` the entry holds is of a value dropped without its end.
    pub const HELD_RELEASED_DROPPED: u32 = 1 << 8;
    /// The entry ended with its scope: the machine lets go of it when it takes
    /// the scope's `released`.
    pub const WITH_SCOPE: u32 = 1 << 9;
    /// The bits of the entry's phase, one of the six below.
    pub const PHASE: u32 = 0b111 << 10;
    /// Free (the word is zero) or held, as the other bits say.
    pub const SETTLED: u32 = 0;
    /// A take in a scope has reserved the entry and is writing its scope.
    pub const RESERVED: u32 = 1 << 10;
    /// A take in a scope has written its scope and asks whether the scope
    /// admits it.
    pub const TAKING: u32 = 2 << 10;
    /// The scope of a take in progress ended: the take gives the entry back.
    pub const REFUSED: u32 = 3 << 10;
    /// Both holders let go: the generation is being advanced.
    pub const CLOSING: u32 = 4 << 10;
    /// The entry's generation reached
    /// [`sce_portable_bytes::SlotIndex::RETIRED`]: it is never
    /// taken again (docs/adr/0154, D2).
    pub const RETIRED: u32 = 5 << 10;
    /// One run of an output in progress, in the count the word's high half
    /// keeps.
    pub const RUN: u32 = 1 << 16;
    /// The count of runs in progress.
    pub const RUNS: u32 = 0xFFFF << 16;
}

/// The ends an entry holds, either kind.
const HELD: u32 = HELD_DELIVERY_ENDED | HELD_RELEASED;

/// The marks of how the ends an entry holds came about.
const HELD_HOW: u32 = HELD_DELIVERY_ENDED_DROPPED | HELD_RELEASED_DROPPED;

const fn host(word: u32) -> u32 {
    word & HOST
}

const fn phase(word: u32) -> u32 {
    word & PHASE
}

const fn with_host(word: u32, value: u32) -> u32 {
    (word & !HOST) | value
}

/// The host value of a live entry after an end that came another way.
const fn host_ended(word: u32) -> u32 {
    if host(word) == HOST_LIVE {
        with_host(word, HOST_ENDED)
    } else {
        word
    }
}

/// `word`, or [`CLOSING`] when it is the word of a settled entry both holders
/// let go of, with no end held and no run in progress.
const fn closed_if_let_go(word: u32) -> u32 {
    if phase(word) == SETTLED && host(word) == HOST_NONE && word & (MACHINE | HELD | RUNS) == 0 {
        CLOSING
    } else {
        word
    }
}

/// One compare-and-swap of `cell` by `step`, which says what a word it sees
/// becomes, or `None` when the step does not apply to it: the word it moved
/// from and the word it moved to.
fn update(cell: &AtomicU32, mut step: impl FnMut(u32) -> Option<u32>) -> Option<(u32, u32)> {
    let mut seen = cell.load(Ordering::SeqCst);
    loop {
        let next = step(seen)?;
        match cell.compare_exchange_weak(seen, next, Ordering::SeqCst, Ordering::SeqCst) {
            Ok(_) => return Some((seen, next)),
            Err(now) => seen = now,
        }
    }
}

/// How a handle ended: `sce:std/host/handle_end_how.scxml`, value for value.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum How {
    /// The host said so: its release, or its end of the delivery.
    Explicit = 0,
    /// The host's value was dropped without its end, which the runtime made
    /// in its place.
    Dropped = 1,
}

/// Which of a kind's ends an end is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum EndEvent {
    /// The kind's `delivery-ended`: the host's sink of the machine's outputs
    /// for the handle is gone, while the handle may still be held.
    DeliveryEnded,
    /// The kind's `released`: the host let go of the handle.
    Released,
}

/// An end of a handle as the machine is told of it: which of its kind's ends,
/// and the record `sce:std/host/handle_end.scxml` the end's event carries.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct HandleEnd {
    /// Which of the kind's ends.
    pub event: EndEvent,
    /// The handle that ended.
    pub handle: SlotIndex,
    /// Whether the host said so or dropped its value.
    pub how: How,
    /// How many handles ended with this one, at every depth of its scopes;
    /// zero for a `delivery-ended`.
    pub scoped: u32,
}

impl HandleEnd {
    /// The end as a step of the door tells it.
    pub const fn told(&self) -> EndTold {
        EndTold {
            released: matches!(self.event, EndEvent::Released),
            dropped: matches!(self.how, How::Dropped),
            scoped: self.scoped,
        }
    }
}

/// Where a table posts the ends it makes: the machine's inbox, through the
/// door (docs/adr/0084, D2), each end as its kind's event.
pub trait EndSink {
    /// Post `end`, or give it back when the inbox has no room for it, in which
    /// case the table holds it.
    fn post(&self, end: HandleEnd) -> Result<(), HandleEnd>;
}

/// A sink the table borrows posts where the sink it borrows does.
impl<T: EndSink + ?Sized> EndSink for &T {
    fn post(&self, end: HandleEnd) -> Result<(), HandleEnd> {
        (**self).post(end)
    }
}

/// What a document declares of a kind that the table acts on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct KindShape {
    /// The kind's name, as the document's `<sce:host-handle kind>` writes
    /// it: what each step of the table told to its observer names
    /// ([`HandleStep::kind`]).
    pub name: &'static str,
    /// The kind names `delivery-ended`.
    pub delivery_ended: bool,
    /// The kind names a `scope`: each of its handles is taken in a handle of
    /// that kind.
    pub scoped: bool,
}

/// The kinds whose handles are taken in handles of a table's kind, which end
/// with them, as a table made by [`HandleTable::over`] lists them: tables
/// whose owner made them first, borrowed. A table made by
/// [`HandleTable::whole`] holds the tables of those kinds itself, so a door
/// holds every table of its document in one value (`()` for none, `(A, B)`
/// for two lists, one after the other).
pub type ScopedKinds<'a> = &'a [&'a (dyn ScopedKind + Sync)];

/// Why a table was not made.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TableRefused {
    /// The count is zero, longer than the span, or past the numbers a slot
    /// index holds.
    Count,
}

/// Why the host took no entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TakeRefused {
    /// Every entry of the table is held, closing or retired.
    Full,
    /// The handle named as the scope has ended, or is ending.
    ScopeEnded,
    /// The kind has a scope, so its handles are taken in one
    /// ([`HandleTable::take_in`]).
    Scoped,
    /// The kind has no scope ([`HandleTable::take`]).
    NotScoped,
}

/// What an end the host made did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EndAnswer {
    /// Its events were posted.
    Posted,
    /// The inbox had no room: the entry holds what was not posted, and
    /// [`HandleTable::flush`] posts it.
    Held,
    /// The end was made, but the machine no longer holds the handle, so
    /// nothing was posted.
    Untold,
    /// The end had come already (the machine's, its scope's, the run's, or
    /// an earlier one of the host's): nothing was posted.
    Ended,
}

/// Why the adapter started no run.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RunRefused {
    /// The handle's delivery has ended, or the handle has: reported as
    /// `handle/after-delivery-end`.
    DeliveryEnded,
    /// The count of runs in progress is at its most.
    Busy,
}

/// The machine named a handle it does not hold: an index whose generation is
/// not its entry's, or an entry the machine let go of.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Stale;

/// A kind whose handles are taken in handles of another kind, as the table of
/// that kind ends them with its own (docs/adr/0111, D3, "A scope ends at
/// once").
pub trait ScopedKind {
    /// The host ended `scope`: every handle taken in it whose host value is
    /// live answers ended from now on and its delivery ends; the machine lets
    /// go of each when it takes the scope's `released`. How many ended, at
    /// every depth.
    fn end_scope(&self, scope: SlotIndex) -> u32;
    /// The machine ended `scope`: every handle taken in it whose host value is
    /// live answers ended from now on, its delivery ends, and the machine lets
    /// go of it. How many ended, at every depth.
    fn machine_end_scope(&self, scope: SlotIndex) -> u32;
    /// The machine took `scope`'s `released`: it lets go of every handle that
    /// ended with the scope.
    fn scope_released_taken(&self, scope: SlotIndex);
}

/// No kind is taken in handles of the table's kind.
impl ScopedKind for () {
    fn end_scope(&self, _scope: SlotIndex) -> u32 {
        0
    }

    fn machine_end_scope(&self, _scope: SlotIndex) -> u32 {
        0
    }

    fn scope_released_taken(&self, _scope: SlotIndex) {}
}

/// Two lists of kinds, the first acted on before the second: a door lists the
/// tables of the kinds taken in one as `(first, (second, ()))`.
impl<A: ScopedKind, B: ScopedKind> ScopedKind for (A, B) {
    fn end_scope(&self, scope: SlotIndex) -> u32 {
        self.0
            .end_scope(scope)
            .saturating_add(self.1.end_scope(scope))
    }

    fn machine_end_scope(&self, scope: SlotIndex) -> u32 {
        self.0
            .machine_end_scope(scope)
            .saturating_add(self.1.machine_end_scope(scope))
    }

    fn scope_released_taken(&self, scope: SlotIndex) {
        self.0.scope_released_taken(scope);
        self.1.scope_released_taken(scope);
    }
}

/// The tables a table made by [`HandleTable::over`] borrows, in order.
impl ScopedKind for [&(dyn ScopedKind + Sync)] {
    fn end_scope(&self, scope: SlotIndex) -> u32 {
        self.iter().fold(0, |ended: u32, kind| {
            ended.saturating_add(kind.end_scope(scope))
        })
    }

    fn machine_end_scope(&self, scope: SlotIndex) -> u32 {
        self.iter().fold(0, |ended: u32, kind| {
            ended.saturating_add(kind.machine_end_scope(scope))
        })
    }

    fn scope_released_taken(&self, scope: SlotIndex) {
        for kind in self {
            kind.scope_released_taken(scope);
        }
    }
}

/// A kind borrowed acts as the kind it borrows.
impl<T: ScopedKind + ?Sized> ScopedKind for &T {
    fn end_scope(&self, scope: SlotIndex) -> u32 {
        (**self).end_scope(scope)
    }

    fn machine_end_scope(&self, scope: SlotIndex) -> u32 {
        (**self).machine_end_scope(scope)
    }

    fn scope_released_taken(&self, scope: SlotIndex) {
        (**self).scope_released_taken(scope);
    }
}

/// One entry of a table: its word, its generation and, for a kind with a
/// scope, the handle it was taken in.
#[derive(Debug)]
pub struct HandleEntry {
    word: AtomicU32,
    generation: AtomicU64,
    scope_slot: AtomicU32,
    scope_generation: AtomicU64,
    held_scoped: AtomicU32,
}

impl HandleEntry {
    /// An empty entry, all zero, which a span is filled with: an array of a
    /// type that is not `Copy` is repeated from a constant.
    #[allow(clippy::declare_interior_mutable_const)]
    pub const EMPTY: Self = Self {
        word: AtomicU32::new(0),
        generation: AtomicU64::new(0),
        scope_slot: AtomicU32::new(0),
        scope_generation: AtomicU64::new(0),
        held_scoped: AtomicU32::new(0),
    };

    /// The handle this entry was taken in.
    fn scope(&self) -> SlotIndex {
        SlotIndex::new(
            self.scope_slot.load(Ordering::Relaxed),
            self.scope_generation.load(Ordering::Relaxed),
        )
    }
}

/// The door's table of one kind of handle, over entries its caller lends.
///
/// `S` is where its ends are posted, `O` the observer the host's contract is
/// reported to (`Unobserved`, of size zero, by default), and `C` the kinds
/// taken in handles of this one ([`ScopedKinds`] by default).
///
/// A table keeps nothing but what it was made over: every state of a handle
/// is in its entry. So two tables over one span, posting to one inbox, are
/// one table, and the host's and the engine's may each make their own.
pub struct HandleTable<
    'a,
    S: EndSink,
    O: ContractObserver = Unobserved,
    C: ScopedKind = ScopedKinds<'a>,
> {
    entries: &'a [HandleEntry],
    shape: KindShape,
    sink: S,
    observer: O,
    scoped: C,
}

impl<'a, S: EndSink, O: ContractObserver> HandleTable<'a, S, O> {
    /// A table of `count` entries over the first `count` of `entries`, for a
    /// kind of `shape`, posting its ends to `sink` and reporting to
    /// `observer`; `scoped` are the kinds taken in handles of this one.
    pub fn over(
        entries: &'a [HandleEntry],
        count: usize,
        shape: KindShape,
        sink: S,
        observer: O,
        scoped: ScopedKinds<'a>,
    ) -> Result<Self, TableRefused> {
        if count == 0 || u32::try_from(count).is_err() {
            return Err(TableRefused::Count);
        }
        let entries = entries.get(..count).ok_or(TableRefused::Count)?;
        Ok(Self {
            entries,
            shape,
            sink,
            observer,
            scoped,
        })
    }
}

impl<'a, S: EndSink, O: ContractObserver, C: ScopedKind> HandleTable<'a, S, O, C> {
    /// A table over every entry of `entries`, for a kind of `shape`, posting
    /// its ends to `sink` and reporting to `observer`; `scoped` are the
    /// tables of the kinds taken in handles of this one, which it holds. Made
    /// in a constant expression, so a deployment declares its door in a
    /// `static` beside the entries it is made over.
    ///
    /// # Panics
    ///
    /// When `entries` is empty or longer than the numbers a slot index holds,
    /// which a constant expression reports where the table is declared.
    pub const fn whole(
        entries: &'a [HandleEntry],
        shape: KindShape,
        sink: S,
        observer: O,
        scoped: C,
    ) -> Self {
        assert!(
            !entries.is_empty() && entries.len() as u64 <= u32::MAX as u64,
            "a table holds from one entry to as many as a slot index numbers"
        );
        Self {
            entries,
            shape,
            sink,
            observer,
            scoped,
        }
    }

    /// How many entries the table has.
    pub fn count(&self) -> usize {
        self.entries.len()
    }

    /// The observer the table reports to.
    pub fn observer(&self) -> &O {
        &self.observer
    }

    /// Take a free entry for a handle of a kind with no scope, before the
    /// machine is told of its object.
    pub fn take(&self) -> Result<HostHandle<'_, 'a, S, O, C>, TakeRefused> {
        if self.shape.scoped {
            return Err(TakeRefused::Scoped);
        }
        for (slot, entry) in self.entries.iter().enumerate() {
            if entry
                .word
                .compare_exchange(0, HOST_LIVE | MACHINE, Ordering::SeqCst, Ordering::SeqCst)
                .is_ok()
            {
                let handle = self.handle_at(slot);
                self.stepped(HandleOp::Take { scope: None }, handle.index);
                return Ok(handle);
            }
        }
        Err(TakeRefused::Full)
    }

    /// Take a free entry for a handle taken in `scope`, a live handle of the
    /// kind this one names as its scope.
    ///
    /// The entry is reserved, its scope written, and the scope then asked
    /// whether it admits it; an end of the scope that runs meanwhile refuses
    /// the take it finds, so no handle is left live in a scope that ended.
    pub fn take_in<PS: EndSink, PO: ContractObserver, PC: ScopedKind>(
        &self,
        scope: &HostHandle<'_, '_, PS, PO, PC>,
    ) -> Result<HostHandle<'_, 'a, S, O, C>, TakeRefused> {
        if !self.shape.scoped {
            return Err(TakeRefused::NotScoped);
        }
        let at = scope.index;
        for (slot, entry) in self.entries.iter().enumerate() {
            if entry
                .word
                .compare_exchange(0, RESERVED, Ordering::SeqCst, Ordering::SeqCst)
                .is_err()
            {
                continue;
            }
            entry.scope_slot.store(at.slot, Ordering::Relaxed);
            entry
                .scope_generation
                .store(at.generation, Ordering::Relaxed);
            entry.word.store(TAKING, Ordering::SeqCst);
            if scope.table.admits(at)
                && entry
                    .word
                    .compare_exchange(
                        TAKING,
                        HOST_LIVE | MACHINE,
                        Ordering::SeqCst,
                        Ordering::SeqCst,
                    )
                    .is_ok()
            {
                let handle = self.handle_at(slot);
                self.stepped(
                    HandleOp::Take {
                        scope: Some((at.slot, at.generation)),
                    },
                    handle.index,
                );
                return Ok(handle);
            }
            // Never named, so its generation stays.
            entry.word.store(0, Ordering::SeqCst);
            return Err(TakeRefused::ScopeEnded);
        }
        Err(TakeRefused::Full)
    }

    /// Whether the machine holds `handle`: the machine's check of a handle
    /// its datamodel names.
    pub fn holds(&self, handle: SlotIndex) -> bool {
        self.machine_holds(handle).is_some()
    }

    /// The machine ends `handle` from its side (`<sce:handle-end>`): its
    /// delivery ends, the host's value answers ended from now on, every
    /// handle taken in it ends with it, and the machine lets go of all of
    /// them. Nothing is posted. How many ended with it.
    pub fn machine_end(&self, handle: SlotIndex) -> Result<u32, Stale> {
        let entry = self.machine_holds(handle).ok_or(Stale)?;
        let (_, next) = update(&entry.word, |w| {
            if phase(w) == SETTLED && w & MACHINE != 0 {
                Some(closed_if_let_go(
                    (host_ended(w) & !(MACHINE | WITH_SCOPE)) | DELIVERY_ENDED,
                ))
            } else {
                None
            }
        })
        .ok_or(Stale)?;
        self.stepped(HandleOp::MachineEnd, handle);
        let scoped = self.scoped.machine_end_scope(handle);
        self.settle(handle.slot as usize, next);
        Ok(scoped)
    }

    /// The machine took `end` off its queue: a `released` lets go of its
    /// handle, and of every handle that ended with it.
    pub fn taken(&self, end: &HandleEnd) {
        self.stepped(HandleOp::TakeEnd(end.told()), end.handle);
        if end.event != EndEvent::Released {
            return;
        }
        let Some(entry) = self.machine_holds(end.handle) else {
            return;
        };
        let Some((_, next)) = update(&entry.word, |w| {
            if phase(w) == SETTLED && w & MACHINE != 0 {
                Some(closed_if_let_go(w & !(MACHINE | WITH_SCOPE)))
            } else {
                None
            }
        }) else {
            return;
        };
        self.scoped.scope_released_taken(end.handle);
        self.settle(end.handle.slot as usize, next);
    }

    /// Post the ends the table holds, in the order each entry made them, until
    /// the inbox refuses one: whether none is held any more. The owner calls
    /// it when the inbox has room, before any later input of the handles.
    pub fn flush(&self) -> bool {
        for (slot, entry) in self.entries.iter().enumerate() {
            loop {
                let w = entry.word.load(Ordering::SeqCst);
                let (end, posted) = if w & HELD_DELIVERY_ENDED != 0 {
                    let how = if w & HELD_DELIVERY_ENDED_DROPPED != 0 {
                        How::Dropped
                    } else {
                        How::Explicit
                    };
                    let end = HandleEnd {
                        event: EndEvent::DeliveryEnded,
                        handle: self.index_at(slot),
                        how,
                        scoped: 0,
                    };
                    (end, HELD_DELIVERY_ENDED | HELD_DELIVERY_ENDED_DROPPED)
                } else if w & HELD_RELEASED != 0 {
                    let how = if w & HELD_RELEASED_DROPPED != 0 {
                        How::Dropped
                    } else {
                        How::Explicit
                    };
                    let end = HandleEnd {
                        event: EndEvent::Released,
                        handle: self.index_at(slot),
                        how,
                        scoped: entry.held_scoped.load(Ordering::Relaxed),
                    };
                    (end, HELD_RELEASED | HELD_RELEASED_DROPPED)
                } else {
                    break;
                };
                if self.sink.post(end).is_err() {
                    return false;
                }
                self.stepped(HandleOp::Flush(end.told()), end.handle);
                if let Some((_, next)) =
                    update(&entry.word, |w| Some(closed_if_let_go(w & !posted)))
                {
                    self.settle(slot, next);
                }
            }
        }
        true
    }

    /// The run ended: every handle still held ends, posting nothing to a run
    /// that has ended, and each host value answers ended from now on.
    pub fn end_run(&self) {
        for (slot, entry) in self.entries.iter().enumerate() {
            let step = update(&entry.word, |w| match phase(w) {
                TAKING => Some(REFUSED),
                SETTLED if w != 0 => Some(closed_if_let_go(
                    (host_ended(w) & !(MACHINE | WITH_SCOPE | HELD | HELD_HOW)) | DELIVERY_ENDED,
                )),
                _ => None,
            });
            if let Some((_, next)) = step {
                self.settle(slot, next);
            }
        }
    }

    /// Tell the observer the step `op` of the handle `index`.
    fn stepped(&self, op: HandleOp, index: SlotIndex) {
        self.observer.stepped(DoorStep::Handle(HandleStep {
            op,
            kind: self.shape.name,
            slot: index.slot,
            generation: index.generation,
        }));
    }

    /// The host value of the entry just taken at `slot`.
    fn handle_at(&self, slot: usize) -> HostHandle<'_, 'a, S, O, C> {
        HostHandle {
            table: self,
            index: self.index_at(slot),
        }
    }

    /// The index of the entry at `slot` at its generation, read while a
    /// holder keeps the generation where it is.
    fn index_at(&self, slot: usize) -> SlotIndex {
        SlotIndex::new(
            slot as u32,
            self.entries[slot].generation.load(Ordering::Relaxed),
        )
    }

    /// The entry `handle` names, when the machine holds it at the handle's
    /// generation. While the machine holds an entry only the machine can let
    /// it go, so the generation read here stays the entry's.
    fn machine_holds(&self, handle: SlotIndex) -> Option<&HandleEntry> {
        let entry = self.entries.get(handle.slot as usize)?;
        let w = entry.word.load(Ordering::SeqCst);
        (phase(w) == SETTLED
            && w & MACHINE != 0
            && entry.generation.load(Ordering::Relaxed) == handle.generation)
            .then_some(entry)
    }

    /// Whether `scope` admits a handle taken in it: its host value is live and
    /// the machine holds it.
    fn admits(&self, scope: SlotIndex) -> bool {
        self.entries.get(scope.slot as usize).is_some_and(|entry| {
            let w = entry.word.load(Ordering::SeqCst);
            phase(w) == SETTLED
                && host(w) == HOST_LIVE
                && w & MACHINE != 0
                && entry.generation.load(Ordering::Relaxed) == scope.generation
        })
    }

    /// The entry at `slot` is free again when the step that moved its word
    /// moved it to `next` and that is [`CLOSING`]: its generation advances,
    /// and an entry whose generation reaches the retired one is never taken
    /// again.
    fn settle(&self, slot: usize, next: u32) {
        if next != CLOSING {
            return;
        }
        let entry = &self.entries[slot];
        let generation = SlotIndex::next_generation(entry.generation.load(Ordering::Relaxed));
        entry.generation.store(generation, Ordering::Relaxed);
        let free = if SlotIndex::is_retired(generation) {
            RETIRED
        } else {
            0
        };
        entry.word.store(free, Ordering::SeqCst);
    }

    /// The host's end of the entry at `slot`, `how` it came about: its
    /// delivery ends, every handle taken in it ends, and the machine, while it
    /// holds the entry, is told by the kind's `released` (a dropped value's
    /// `delivery-ended` before it, when that was not told). A value whose end
    /// had come another way is let go of, and nothing is told.
    fn host_end(&self, slot: usize, how: How) -> EndAnswer {
        let entry = &self.entries[slot];
        let tells_delivery = how == How::Dropped && self.shape.delivery_ended;
        let Some((seen, next)) = update(&entry.word, |w| match host(w) {
            HOST_LIVE => {
                let mut ended = with_host(w, HOST_NONE) | DELIVERY_ENDED;
                if tells_delivery && w & MACHINE != 0 {
                    ended |= TOLD_DELIVERY_ENDED;
                }
                Some(closed_if_let_go(ended))
            }
            HOST_ENDED => Some(closed_if_let_go(with_host(w, HOST_NONE))),
            _ => None,
        }) else {
            return EndAnswer::Ended;
        };
        let index = self.index_at(slot);
        if host(seen) != HOST_LIVE {
            self.stepped(HandleOp::LetGo, index);
            self.settle(slot, next);
            return EndAnswer::Ended;
        }
        self.stepped(
            match how {
                How::Explicit => HandleOp::Release,
                How::Dropped => HandleOp::Drop,
            },
            index,
        );
        let scoped = self.scoped.end_scope(index);
        if seen & MACHINE == 0 {
            self.settle(slot, next);
            return EndAnswer::Untold;
        }
        let released = HandleEnd {
            event: EndEvent::Released,
            handle: index,
            how,
            scoped,
        };
        if tells_delivery && seen & TOLD_DELIVERY_ENDED == 0 {
            let delivery = HandleEnd {
                event: EndEvent::DeliveryEnded,
                handle: index,
                how,
                scoped: 0,
            };
            self.tell(slot, &[delivery, released])
        } else {
            self.tell(slot, &[released])
        }
    }

    /// Tell the machine `ends` of the entry at `slot`, in order: each is
    /// posted while the entry holds none and the inbox takes it, and held from
    /// the first the inbox refuses. Only the host's value makes the ends of an
    /// entry, so no other end of it is told meanwhile.
    fn tell(&self, slot: usize, ends: &[HandleEnd]) -> EndAnswer {
        let entry = &self.entries[slot];
        for (at, end) in ends.iter().enumerate() {
            if entry.word.load(Ordering::SeqCst) & HELD == 0 && self.sink.post(*end).is_ok() {
                continue;
            }
            for end in &ends[at..] {
                let marks = match (end.event, end.how) {
                    (EndEvent::DeliveryEnded, How::Explicit) => HELD_DELIVERY_ENDED,
                    (EndEvent::DeliveryEnded, How::Dropped) => {
                        HELD_DELIVERY_ENDED | HELD_DELIVERY_ENDED_DROPPED
                    }
                    (EndEvent::Released, How::Explicit) => HELD_RELEASED,
                    (EndEvent::Released, How::Dropped) => HELD_RELEASED | HELD_RELEASED_DROPPED,
                };
                if end.event == EndEvent::Released {
                    entry.held_scoped.store(end.scoped, Ordering::Relaxed);
                }
                entry.word.fetch_or(marks, Ordering::SeqCst);
            }
            return EndAnswer::Held;
        }
        EndAnswer::Posted
    }

    /// The entry of a handle that ends with `scope`, by `step` over its word,
    /// and every handle taken in it by `deeper`: how many ended.
    fn end_in_scope(
        &self,
        scope: SlotIndex,
        step: impl Fn(u32) -> u32,
        deeper: impl Fn(&C, SlotIndex) -> u32,
    ) -> u32 {
        let mut ended: u32 = 0;
        for (slot, entry) in self.entries.iter().enumerate() {
            let mut index = SlotIndex::NONE;
            let moved = update(&entry.word, |w| match phase(w) {
                TAKING if entry.scope() == scope => Some(REFUSED),
                SETTLED if host(w) == HOST_LIVE && entry.scope() == scope => {
                    index = self.index_at(slot);
                    Some(step(w))
                }
                _ => None,
            });
            let Some((seen, next)) = moved else {
                continue;
            };
            if phase(seen) != SETTLED {
                continue;
            }
            ended = ended
                .saturating_add(1)
                .saturating_add(deeper(&self.scoped, index));
            self.settle(slot, next);
        }
        ended
    }
}

impl<S: EndSink, O: ContractObserver, C: ScopedKind> ScopedKind for HandleTable<'_, S, O, C> {
    fn end_scope(&self, scope: SlotIndex) -> u32 {
        self.end_in_scope(
            scope,
            |w| host_ended(w) | DELIVERY_ENDED | WITH_SCOPE,
            |kind, index| kind.end_scope(index),
        )
    }

    fn machine_end_scope(&self, scope: SlotIndex) -> u32 {
        self.end_in_scope(
            scope,
            |w| closed_if_let_go((host_ended(w) & !(MACHINE | WITH_SCOPE)) | DELIVERY_ENDED),
            |kind, index| kind.machine_end_scope(index),
        )
    }

    fn scope_released_taken(&self, scope: SlotIndex) {
        for (slot, entry) in self.entries.iter().enumerate() {
            let mut index = SlotIndex::NONE;
            let moved = update(&entry.word, |w| {
                if phase(w) == SETTLED && w & WITH_SCOPE != 0 && entry.scope() == scope {
                    index = self.index_at(slot);
                    Some(closed_if_let_go(w & !(MACHINE | WITH_SCOPE)))
                } else {
                    None
                }
            });
            let Some((_, next)) = moved else {
                continue;
            };
            self.scoped.scope_released_taken(index);
            self.settle(slot, next);
        }
    }
}

/// The host's value of a handle: what it ends the handle by.
///
/// Drop it only after its end. Dropped without one, it makes the end in its
/// place, marked [`How::Dropped`], and reports `handle/dropped` to the table's
/// observer: the machine still learns of the end, but the end is not a clean
/// one. A value whose end came another way is let go of when it is dropped,
/// and nothing is reported.
#[must_use = "a host handle dropped without its release is a violation of the host's contract"]
pub struct HostHandle<
    't,
    'a,
    S: EndSink,
    O: ContractObserver = Unobserved,
    C: ScopedKind = ScopedKinds<'a>,
> {
    table: &'t HandleTable<'a, S, O, C>,
    index: SlotIndex,
}

impl<'a, S: EndSink, O: ContractObserver, C: ScopedKind> HostHandle<'_, 'a, S, O, C> {
    /// The handle's index: what the host passes in the event that declares
    /// the object to the machine.
    pub fn index(&self) -> SlotIndex {
        self.index
    }

    /// The host lets go of the handle: its delivery ends, every handle taken
    /// in it ends with it, and the machine is told by the kind's `released`.
    /// [`EndAnswer::Ended`] when the end had come another way, which posts
    /// nothing.
    pub fn release(self) -> EndAnswer {
        let this = ManuallyDrop::new(self);
        this.table.host_end(this.index.slot as usize, How::Explicit)
    }

    /// The host's sink of the machine's outputs for the handle is gone, while
    /// the handle may still be held: no run starts from now on, and, for a
    /// kind that names `delivery-ended`, the machine is told so, once.
    pub fn end_delivery(&self) -> EndAnswer {
        let table = self.table;
        let slot = self.index.slot as usize;
        let Some((seen, _)) = update(&table.entries[slot].word, |w| {
            (host(w) == HOST_LIVE && w & TOLD_DELIVERY_ENDED == 0)
                .then_some(w | DELIVERY_ENDED | TOLD_DELIVERY_ENDED)
        }) else {
            return EndAnswer::Ended;
        };
        table.stepped(HandleOp::EndDelivery, self.index);
        if !table.shape.delivery_ended || seen & MACHINE == 0 {
            return EndAnswer::Untold;
        }
        let end = HandleEnd {
            event: EndEvent::DeliveryEnded,
            handle: self.index,
            how: How::Explicit,
            scoped: 0,
        };
        table.tell(slot, &[end])
    }

    /// Close the delivery without telling the machine yet: no run starts from
    /// now on. An adapter whose API waits for the last run closes it, waits
    /// until [`Self::runs`] is zero, and then ends it. Whether it was open.
    pub fn close_delivery(&self) -> bool {
        update(&self.table.entries[self.index.slot as usize].word, |w| {
            (host(w) == HOST_LIVE && w & DELIVERY_ENDED == 0).then_some(w | DELIVERY_ENDED)
        })
        .is_some()
    }

    /// How many runs of an output for the handle are in progress.
    pub fn runs(&self) -> u32 {
        (self.table.entries[self.index.slot as usize]
            .word
            .load(Ordering::SeqCst)
            & RUNS)
            / RUN
    }

    /// Start a run of an output for the handle, while its delivery has not
    /// ended: the check and the latch are one step. An output whose delivery
    /// has ended is not run and is reported as `handle/after-delivery-end`,
    /// the race of two holders, not a violation.
    pub fn start_run(&self) -> Result<Run<'_, 'a, S, O, C>, RunRefused> {
        let slot = self.index.slot as usize;
        let mut refused = RunRefused::DeliveryEnded;
        let started = update(&self.table.entries[slot].word, |w| {
            if host(w) != HOST_LIVE || w & DELIVERY_ENDED != 0 {
                refused = RunRefused::DeliveryEnded;
                None
            } else if w & RUNS == RUNS {
                refused = RunRefused::Busy;
                None
            } else {
                Some(w + RUN)
            }
        });
        if started.is_some() {
            self.table.stepped(HandleOp::StartRun, self.index);
            return Ok(Run {
                table: self.table,
                slot,
            });
        }
        if refused == RunRefused::DeliveryEnded {
            self.table.stepped(HandleOp::RunRefused, self.index);
            self.table
                .observer
                .report(Report::HandleAfterDeliveryEnd, slot);
        }
        Err(refused)
    }
}

impl<S: EndSink, O: ContractObserver, C: ScopedKind> Drop for HostHandle<'_, '_, S, O, C> {
    fn drop(&mut self) {
        let slot = self.index.slot as usize;
        if self.table.host_end(slot, How::Dropped) != EndAnswer::Ended {
            self.table.observer.report(Report::HandleDropped, slot);
        }
    }
}

/// A run of an output for a handle, in progress until it is dropped. It
/// borrows the host's value, so the host cannot release the handle while one
/// of its runs is in progress.
#[must_use = "a run ends when it is dropped"]
pub struct Run<
    'h,
    'a,
    S: EndSink,
    O: ContractObserver = Unobserved,
    C: ScopedKind = ScopedKinds<'a>,
> {
    table: &'h HandleTable<'a, S, O, C>,
    slot: usize,
}

impl<S: EndSink, O: ContractObserver, C: ScopedKind> Drop for Run<'_, '_, S, O, C> {
    fn drop(&mut self) {
        // The host's value the run borrows holds the entry, so its generation
        // is the handle's until the step below lets it go.
        self.table
            .stepped(HandleOp::FinishRun, self.table.index_at(self.slot));
        if let Some((_, next)) = update(&self.table.entries[self.slot].word, |w| {
            Some(closed_if_let_go(w - RUN))
        }) {
            self.table.settle(self.slot, next);
        }
    }
}

/// An inbox the ends of a machine's handles are posted to, each as the event
/// of its kind, the kind named by its position among the document's
/// `<sce:host-handle>` declarations.
pub trait HandleEndInbox {
    /// Post `end`, an end of a handle of the `kind`-th kind, or give it back
    /// when the inbox has no room for it.
    fn post_end(&self, kind: usize, end: HandleEnd) -> Result<(), HandleEnd>;
}

/// An inbox borrowed posts where the inbox it borrows does.
impl<T: HandleEndInbox + ?Sized> HandleEndInbox for &T {
    fn post_end(&self, kind: usize, end: HandleEnd) -> Result<(), HandleEnd> {
        (**self).post_end(kind, end)
    }
}

/// The sink of the table of one kind: its ends into `I`, as that kind's.
#[derive(Debug, Clone, Copy)]
pub struct KindSink<I> {
    inbox: I,
    kind: usize,
}

impl<I> KindSink<I> {
    /// The sink of the `kind`-th kind's table, posting to `inbox`.
    pub const fn new(inbox: I, kind: usize) -> Self {
        Self { inbox, kind }
    }
}

impl<I: HandleEndInbox> EndSink for KindSink<I> {
    fn post(&self, end: HandleEnd) -> Result<(), HandleEnd> {
        self.inbox.post_end(self.kind, end)
    }
}

/// A machine whose document declares kinds of host handle: an end of one as
/// the input of its inbox, the kind's `released` or `delivery-ended` with the
/// record `sce:std/host/handle_end.scxml` as its typed data. Generated with
/// the machine.
pub trait HostHandleEnds: StatePolicy {
    /// `end`, of a handle of the `kind`-th kind, as the inbox's input; none
    /// for a kind the document does not declare, or a `delivery-ended` of a
    /// kind that names none, which no table of the machine's door makes.
    fn end_input(kind: usize, end: HandleEnd) -> Option<InboxInputOf<Self>>;
}

/// The inbox of a machine's own engine posts an end as the kind's event. It
/// refuses one only when the engine is gone, which then holds the end in its
/// entry for good.
#[cfg(feature = "std")]
impl<P: HostHandleEnds> HandleEndInbox for crate::inbox::EngineInbox<P>
where
    P::Payload: Send,
{
    fn post_end(&self, kind: usize, end: HandleEnd) -> Result<(), HandleEnd> {
        let input = P::end_input(kind, end).ok_or(end)?;
        self.post(input).map_err(|_| end)
    }
}

/// An inbox a deployment declared posts an end as the kind's event, and gives
/// it back when it is full, so the table holds it until a flush.
#[cfg(all(
    feature = "bounded-inbox",
    target_has_atomic = "32",
    target_has_atomic = "ptr"
))]
impl<P: HostHandleEnds, const N: usize, W: crate::hal::Hal> HandleEndInbox
    for crate::inbox::BoundedInbox<P, N, W>
{
    fn post_end(&self, kind: usize, end: HandleEnd) -> Result<(), HandleEnd> {
        let input = P::end_input(kind, end).ok_or(end)?;
        self.post(input).map_err(|_| end)
    }
}

/// The door's tables of every kind a document declares, as the machine's
/// engine acts on them (`Engine::attach_host_handles`), each kind named by its
/// position in the document. A generated `<Machine>HostHandles` is one.
pub trait HostHandleDoor {
    /// The machine ends `handle`, of the `kind`-th kind
    /// (`<sce:handle-end>`, [`HandleTable::machine_end`]).
    fn machine_end(&self, kind: usize, handle: SlotIndex) -> Result<u32, Stale>;
    /// The machine took `end`, of a handle of the `kind`-th kind, off its
    /// queue ([`HandleTable::taken`]).
    fn taken(&self, kind: usize, end: &HandleEnd);
    /// Post the ends every table holds ([`HandleTable::flush`]): whether none
    /// is held any more.
    fn flush(&self) -> bool;
    /// The run ended: every table ends what it holds
    /// ([`HandleTable::end_run`]).
    fn end_run(&self);
}

#[cfg(all(test, feature = "std"))]
mod tests {
    use super::*;
    use sce_contract_observer::Counting;
    use std::sync::Mutex;

    const SESSION: u8 = 0;
    const SUBSCRIBER: u8 = 1;
    const QUERY: u8 = 2;

    const PLAIN: KindShape = KindShape {
        name: "session",
        delivery_ended: false,
        scoped: false,
    };
    const DELIVERING: KindShape = KindShape {
        name: "stream",
        delivery_ended: true,
        scoped: false,
    };
    const IN_SCOPE: KindShape = KindShape {
        name: "subscriber",
        delivery_ended: true,
        scoped: true,
    };

    struct Queue {
        room: usize,
        ends: Vec<(u8, HandleEnd)>,
    }

    /// The machine's inbox: room for `room` ends at once, each tagged with its
    /// kind.
    struct Inbox(Mutex<Queue>);

    impl Inbox {
        fn with_room(room: usize) -> Self {
            Self(Mutex::new(Queue {
                room,
                ends: Vec::new(),
            }))
        }

        fn set_room(&self, room: usize) {
            self.0.lock().unwrap().room = room;
        }

        fn ends(&self) -> Vec<(u8, HandleEnd)> {
            self.0.lock().unwrap().ends.clone()
        }

        fn take_first(&self) -> Option<(u8, HandleEnd)> {
            let mut queue = self.0.lock().unwrap();
            if queue.ends.is_empty() {
                None
            } else {
                Some(queue.ends.remove(0))
            }
        }
    }

    /// The door of one kind: its ends into the inbox, tagged with the kind.
    struct Door<'i> {
        inbox: &'i Inbox,
        kind: u8,
    }

    impl EndSink for Door<'_> {
        fn post(&self, end: HandleEnd) -> Result<(), HandleEnd> {
            let mut queue = self.inbox.0.lock().unwrap();
            if queue.ends.len() < queue.room {
                queue.ends.push((self.kind, end));
                Ok(())
            } else {
                Err(end)
            }
        }
    }

    fn door(inbox: &Inbox, kind: u8) -> Door<'_> {
        Door { inbox, kind }
    }

    fn released(handle: SlotIndex, how: How, scoped: u32) -> HandleEnd {
        HandleEnd {
            event: EndEvent::Released,
            handle,
            how,
            scoped,
        }
    }

    fn delivery_ended(handle: SlotIndex, how: How) -> HandleEnd {
        HandleEnd {
            event: EndEvent::DeliveryEnded,
            handle,
            how,
            scoped: 0,
        }
    }

    fn free(entries: &[HandleEntry], slot: usize) -> bool {
        entries[slot].word.load(Ordering::SeqCst) == 0
    }

    /// The fields of the word do not overlap, so no step that moves one moves
    /// another.
    #[test]
    fn the_fields_of_an_entry_s_word_are_apart() {
        let fields = [
            HOST,
            MACHINE,
            DELIVERY_ENDED,
            TOLD_DELIVERY_ENDED,
            HELD_DELIVERY_ENDED,
            HELD_RELEASED,
            HELD_DELIVERY_ENDED_DROPPED,
            HELD_RELEASED_DROPPED,
            WITH_SCOPE,
            PHASE,
            RUNS,
        ];
        for (at, field) in fields.iter().enumerate() {
            for other in &fields[at + 1..] {
                assert_eq!(field & other, 0, "{field:#x} and {other:#x} share a bit");
            }
        }
        for value in [SETTLED, RESERVED, TAKING, REFUSED, CLOSING, RETIRED] {
            assert_eq!(value & !PHASE, 0, "{value:#x} is a phase");
        }
        assert_eq!(RUNS / RUN, 0xFFFF);
    }

    #[test]
    fn a_table_is_made_over_a_static_span_of_empty_entries() {
        static ENTRIES: [HandleEntry; 2] = [HandleEntry::EMPTY; 2];
        let inbox = Inbox::with_room(1);
        assert!(matches!(
            HandleTable::over(&ENTRIES, 0, PLAIN, door(&inbox, SESSION), Unobserved, &[]),
            Err(TableRefused::Count)
        ));
        assert!(matches!(
            HandleTable::over(&ENTRIES, 3, PLAIN, door(&inbox, SESSION), Unobserved, &[]),
            Err(TableRefused::Count)
        ));
        let table =
            HandleTable::over(&ENTRIES, 2, PLAIN, door(&inbox, SESSION), Unobserved, &[]).unwrap();
        assert_eq!(table.count(), 2);
        assert!(free(&ENTRIES, 0) && free(&ENTRIES, 1));
    }

    /// The host's release is posted; the machine holds the entry until it
    /// takes the release, and the entry is then free at the next generation.
    #[test]
    fn a_release_is_posted_and_the_entry_is_free_once_the_machine_takes_it() {
        let inbox = Inbox::with_room(4);
        let entries = [HandleEntry::EMPTY, HandleEntry::EMPTY];
        let table =
            HandleTable::over(&entries, 2, PLAIN, door(&inbox, SESSION), Unobserved, &[]).unwrap();
        let session = table.take().unwrap();
        let index = session.index();
        assert!(table.holds(index));
        assert_eq!(session.release(), EndAnswer::Posted);
        assert_eq!(
            inbox.ends(),
            vec![(SESSION, released(index, How::Explicit, 0))]
        );
        assert!(
            table.holds(index),
            "the machine holds it until it takes the end"
        );
        assert!(!free(&entries, index.slot as usize));
        let (_, end) = inbox.take_first().unwrap();
        table.taken(&end);
        assert!(!table.holds(index));
        assert!(free(&entries, index.slot as usize));
        let again = table.take().unwrap();
        assert_eq!(again.index().slot, index.slot);
        assert_eq!(
            again.index().generation,
            SlotIndex::next_generation(index.generation)
        );
        assert!(
            !table.holds(index),
            "the index of the earlier handle is stale"
        );
        assert_eq!(again.release(), EndAnswer::Posted);
    }

    /// `<sce:handle-end>`: the host's value answers ended from then on, and its
    /// release posts nothing.
    #[test]
    fn the_machine_s_end_makes_the_host_s_release_answer_ended() {
        let inbox = Inbox::with_room(4);
        let entries = [HandleEntry::EMPTY];
        let table = HandleTable::over(
            &entries,
            1,
            DELIVERING,
            door(&inbox, SUBSCRIBER),
            Unobserved,
            &[],
        )
        .unwrap();
        let handle = table.take().unwrap();
        let index = handle.index();
        assert_eq!(table.machine_end(index), Ok(0));
        assert!(!table.holds(index));
        assert_eq!(table.machine_end(index), Err(Stale));
        assert!(matches!(handle.start_run(), Err(RunRefused::DeliveryEnded)));
        assert_eq!(handle.end_delivery(), EndAnswer::Ended);
        assert_eq!(handle.release(), EndAnswer::Ended);
        assert!(inbox.ends().is_empty());
        assert!(free(&entries, 0));
        let next = table.take().unwrap();
        assert_eq!(
            next.index().generation,
            SlotIndex::next_generation(index.generation)
        );
        assert_eq!(next.release(), EndAnswer::Posted);
    }

    /// `delivery-ended` is posted once; no run starts after it, and one that
    /// is asked for is reported; the release then posts `released` alone.
    #[test]
    fn a_delivery_ended_is_posted_once_and_no_run_starts_after_it() {
        let inbox = Inbox::with_room(4);
        let entries = [HandleEntry::EMPTY];
        let counting = Counting::default();
        let table = HandleTable::over(
            &entries,
            1,
            DELIVERING,
            door(&inbox, SUBSCRIBER),
            &counting,
            &[],
        )
        .unwrap();
        let handle = table.take().unwrap();
        let index = handle.index();
        let run = handle.start_run();
        assert!(run.is_ok());
        assert_eq!(handle.runs(), 1);
        drop(run);
        assert_eq!(handle.runs(), 0);
        assert_eq!(handle.end_delivery(), EndAnswer::Posted);
        assert_eq!(handle.end_delivery(), EndAnswer::Ended);
        assert!(matches!(handle.start_run(), Err(RunRefused::DeliveryEnded)));
        assert_eq!(counting.count(Report::HandleAfterDeliveryEnd), 1);
        assert_eq!(handle.release(), EndAnswer::Posted);
        assert_eq!(
            inbox.ends(),
            vec![
                (SUBSCRIBER, delivery_ended(index, How::Explicit)),
                (SUBSCRIBER, released(index, How::Explicit, 0)),
            ]
        );
        assert_eq!(counting.count(Report::HandleDropped), 0);
    }

    /// The adapter of an API that waits for its last callback closes the
    /// delivery, waits for the runs in progress, and then ends it.
    #[test]
    fn a_closed_delivery_starts_no_run_while_one_in_progress_finishes() {
        let inbox = Inbox::with_room(4);
        let entries = [HandleEntry::EMPTY];
        let table = HandleTable::over(
            &entries,
            1,
            DELIVERING,
            door(&inbox, SUBSCRIBER),
            Unobserved,
            &[],
        )
        .unwrap();
        let handle = table.take().unwrap();
        let index = handle.index();
        let run = handle.start_run();
        assert!(run.is_ok());
        assert!(handle.close_delivery());
        assert!(!handle.close_delivery());
        assert!(matches!(handle.start_run(), Err(RunRefused::DeliveryEnded)));
        assert_eq!(handle.runs(), 1);
        drop(run);
        assert_eq!(handle.runs(), 0);
        assert!(
            inbox.ends().is_empty(),
            "closing it tells the machine nothing"
        );
        assert_eq!(handle.end_delivery(), EndAnswer::Posted);
        assert_eq!(
            inbox.ends(),
            vec![(SUBSCRIBER, delivery_ended(index, How::Explicit))]
        );
        assert_eq!(handle.release(), EndAnswer::Posted);
    }

    /// Ends that find the inbox full are held in their entry and posted, in
    /// the order they were made, once there is room.
    #[test]
    fn ends_that_find_the_inbox_full_are_held_and_posted_in_order() {
        let inbox = Inbox::with_room(0);
        let entries = [HandleEntry::EMPTY];
        let table = HandleTable::over(
            &entries,
            1,
            DELIVERING,
            door(&inbox, SUBSCRIBER),
            Unobserved,
            &[],
        )
        .unwrap();
        let handle = table.take().unwrap();
        let index = handle.index();
        assert_eq!(handle.end_delivery(), EndAnswer::Held);
        assert_eq!(handle.release(), EndAnswer::Held);
        assert!(inbox.ends().is_empty());
        assert!(!table.flush());
        inbox.set_room(1);
        assert!(!table.flush());
        assert_eq!(
            inbox.ends(),
            vec![(SUBSCRIBER, delivery_ended(index, How::Explicit))]
        );
        inbox.set_room(2);
        assert!(table.flush());
        assert_eq!(
            inbox.ends(),
            vec![
                (SUBSCRIBER, delivery_ended(index, How::Explicit)),
                (SUBSCRIBER, released(index, How::Explicit, 0)),
            ]
        );
        assert!(table.holds(index));
        while let Some((_, end)) = inbox.take_first() {
            table.taken(&end);
        }
        assert!(free(&entries, 0));
    }

    /// A value dropped without its end makes the end, marked dropped, and is
    /// reported as `handle/dropped`.
    #[test]
    fn a_handle_dropped_without_its_end_ends_as_dropped_and_is_reported() {
        let inbox = Inbox::with_room(4);
        let entries = [HandleEntry::EMPTY];
        let counting = Counting::default();
        let table = HandleTable::over(
            &entries,
            1,
            DELIVERING,
            door(&inbox, SUBSCRIBER),
            &counting,
            &[],
        )
        .unwrap();
        let handle = table.take().unwrap();
        let index = handle.index();
        drop(handle);
        assert_eq!(
            inbox.ends(),
            vec![
                (SUBSCRIBER, delivery_ended(index, How::Dropped)),
                (SUBSCRIBER, released(index, How::Dropped, 0)),
            ]
        );
        assert_eq!(counting.count(Report::HandleDropped), 1);
    }

    /// A value whose end came another way is let go of when it is dropped,
    /// and nothing is reported.
    #[test]
    fn a_value_whose_end_came_another_way_is_dropped_unreported() {
        let inbox = Inbox::with_room(4);
        let entries = [HandleEntry::EMPTY];
        let counting = Counting::default();
        let table =
            HandleTable::over(&entries, 1, PLAIN, door(&inbox, SESSION), &counting, &[]).unwrap();
        let handle = table.take().unwrap();
        assert_eq!(table.machine_end(handle.index()), Ok(0));
        drop(handle);
        assert_eq!(counting.count(Report::HandleDropped), 0);
        assert!(inbox.ends().is_empty());
        assert!(free(&entries, 0));
    }

    /// Ending a session ends every subscriber taken in it in the same step,
    /// told by the session's one `released`, which counts them.
    #[test]
    fn a_scope_ends_every_handle_taken_in_it_in_one_step() {
        let inbox = Inbox::with_room(8);
        let subscriber_entries = [HandleEntry::EMPTY, HandleEntry::EMPTY, HandleEntry::EMPTY];
        let subscribers = HandleTable::over(
            &subscriber_entries,
            3,
            IN_SCOPE,
            door(&inbox, SUBSCRIBER),
            Unobserved,
            &[],
        )
        .unwrap();
        let scoped: [&(dyn ScopedKind + Sync); 1] = [&subscribers];
        let session_entries = [HandleEntry::EMPTY, HandleEntry::EMPTY];
        let sessions = HandleTable::over(
            &session_entries,
            2,
            PLAIN,
            door(&inbox, SESSION),
            Unobserved,
            &scoped,
        )
        .unwrap();
        let session = sessions.take().unwrap();
        let other = sessions.take().unwrap();
        let first = subscribers.take_in(&session).unwrap();
        let second = subscribers.take_in(&session).unwrap();
        let elsewhere = subscribers.take_in(&other).unwrap();
        let at = session.index();
        assert_eq!(session.release(), EndAnswer::Posted);
        assert_eq!(
            inbox.ends(),
            vec![(SESSION, released(at, How::Explicit, 2))]
        );
        assert!(matches!(first.start_run(), Err(RunRefused::DeliveryEnded)));
        assert_eq!(first.release(), EndAnswer::Ended);
        let second_index = second.index();
        assert!(subscribers.holds(second_index));
        let (_, end) = inbox.take_first().unwrap();
        sessions.taken(&end);
        assert!(!subscribers.holds(second_index));
        assert_eq!(second.release(), EndAnswer::Ended);
        assert!(inbox.ends().is_empty());
        assert!(
            elsewhere.start_run().is_ok(),
            "another session's handle runs on"
        );
        assert_eq!(elsewhere.release(), EndAnswer::Posted);
        assert_eq!(other.release(), EndAnswer::Posted);
    }

    /// A scope's `released` counts the handles taken in it at every depth.
    #[test]
    fn a_scope_counts_the_handles_that_end_with_it_at_every_depth() {
        let inbox = Inbox::with_room(8);
        let query_entries = [HandleEntry::EMPTY, HandleEntry::EMPTY];
        let queries = HandleTable::over(
            &query_entries,
            2,
            IN_SCOPE,
            door(&inbox, QUERY),
            Unobserved,
            &[],
        )
        .unwrap();
        let in_subscriber: [&(dyn ScopedKind + Sync); 1] = [&queries];
        let subscriber_entries = [HandleEntry::EMPTY];
        let subscribers = HandleTable::over(
            &subscriber_entries,
            1,
            IN_SCOPE,
            door(&inbox, SUBSCRIBER),
            Unobserved,
            &in_subscriber,
        )
        .unwrap();
        let in_session: [&(dyn ScopedKind + Sync); 1] = [&subscribers];
        let session_entries = [HandleEntry::EMPTY];
        let sessions = HandleTable::over(
            &session_entries,
            1,
            PLAIN,
            door(&inbox, SESSION),
            Unobserved,
            &in_session,
        )
        .unwrap();
        let session = sessions.take().unwrap();
        let subscriber = subscribers.take_in(&session).unwrap();
        let first = queries.take_in(&subscriber).unwrap();
        let second = queries.take_in(&subscriber).unwrap();
        let at = session.index();
        assert_eq!(session.release(), EndAnswer::Posted);
        assert_eq!(
            inbox.ends(),
            vec![(SESSION, released(at, How::Explicit, 3))]
        );
        assert_eq!(first.release(), EndAnswer::Ended);
        let (_, end) = inbox.take_first().unwrap();
        sessions.taken(&end);
        assert!(free(&query_entries, 0), "a query let go by both is free");
        assert_eq!(second.release(), EndAnswer::Ended);
        assert_eq!(subscriber.release(), EndAnswer::Ended);
        assert!(inbox.ends().is_empty());
        assert!(free(&query_entries, 1));
        assert!(free(&subscriber_entries, 0));
        assert!(free(&session_entries, 0));
    }

    /// A take in a scope the machine ended is refused, and gives its entry
    /// back.
    #[test]
    fn a_take_in_a_scope_the_machine_ended_is_refused() {
        let inbox = Inbox::with_room(8);
        let subscriber_entries = [HandleEntry::EMPTY, HandleEntry::EMPTY];
        let subscribers = HandleTable::over(
            &subscriber_entries,
            2,
            IN_SCOPE,
            door(&inbox, SUBSCRIBER),
            Unobserved,
            &[],
        )
        .unwrap();
        let scoped: [&(dyn ScopedKind + Sync); 1] = [&subscribers];
        let session_entries = [HandleEntry::EMPTY];
        let sessions = HandleTable::over(
            &session_entries,
            1,
            PLAIN,
            door(&inbox, SESSION),
            Unobserved,
            &scoped,
        )
        .unwrap();
        let session = sessions.take().unwrap();
        let first = subscribers.take_in(&session).unwrap();
        assert_eq!(sessions.machine_end(session.index()), Ok(1));
        assert!(matches!(
            subscribers.take_in(&session),
            Err(TakeRefused::ScopeEnded)
        ));
        assert!(free(&subscriber_entries, 1));
        assert_eq!(first.release(), EndAnswer::Ended);
        assert_eq!(session.release(), EndAnswer::Ended);
        assert!(inbox.ends().is_empty());
        assert!(free(&subscriber_entries, 0));
        assert!(free(&session_entries, 0));
    }

    #[test]
    fn a_kind_with_a_scope_is_taken_only_in_one() {
        let inbox = Inbox::with_room(4);
        let subscriber_entries = [HandleEntry::EMPTY];
        let subscribers = HandleTable::over(
            &subscriber_entries,
            1,
            IN_SCOPE,
            door(&inbox, SUBSCRIBER),
            Unobserved,
            &[],
        )
        .unwrap();
        let session_entries = [HandleEntry::EMPTY];
        let sessions = HandleTable::over(
            &session_entries,
            1,
            PLAIN,
            door(&inbox, SESSION),
            Unobserved,
            &[],
        )
        .unwrap();
        assert!(matches!(subscribers.take(), Err(TakeRefused::Scoped)));
        let session = sessions.take().unwrap();
        assert!(matches!(
            sessions.take_in(&session),
            Err(TakeRefused::NotScoped)
        ));
        assert!(matches!(sessions.take(), Err(TakeRefused::Full)));
        assert_eq!(session.release(), EndAnswer::Posted);
    }

    /// An entry whose generation reaches the retired one is never taken again
    /// (docs/adr/0154, D2).
    #[test]
    fn an_entry_whose_generation_reaches_the_retired_one_is_never_taken_again() {
        let inbox = Inbox::with_room(4);
        let entries = [HandleEntry::EMPTY];
        entries[0]
            .generation
            .store(SlotIndex::RETIRED - 1, Ordering::Relaxed);
        let table =
            HandleTable::over(&entries, 1, PLAIN, door(&inbox, SESSION), Unobserved, &[]).unwrap();
        let handle = table.take().unwrap();
        assert_eq!(handle.index().generation, SlotIndex::RETIRED - 1);
        assert_eq!(table.machine_end(handle.index()), Ok(0));
        assert_eq!(handle.release(), EndAnswer::Ended);
        assert_eq!(entries[0].word.load(Ordering::SeqCst), RETIRED);
        assert!(matches!(table.take(), Err(TakeRefused::Full)));
    }

    /// The run's end ends every handle still held and posts nothing.
    #[test]
    fn the_run_s_end_ends_every_handle_and_posts_nothing() {
        let inbox = Inbox::with_room(4);
        let entries = [HandleEntry::EMPTY];
        let counting = Counting::default();
        let table = HandleTable::over(
            &entries,
            1,
            DELIVERING,
            door(&inbox, SUBSCRIBER),
            &counting,
            &[],
        )
        .unwrap();
        let handle = table.take().unwrap();
        let index = handle.index();
        table.end_run();
        assert!(!table.holds(index));
        assert!(matches!(handle.start_run(), Err(RunRefused::DeliveryEnded)));
        drop(handle);
        assert_eq!(counting.count(Report::HandleDropped), 0);
        assert!(inbox.ends().is_empty());
        assert!(free(&entries, 0));
    }

    /// A table made whole holds the tables of the kinds taken in its handles,
    /// and a scope ends them through it as through a borrowed list.
    #[test]
    fn a_table_made_whole_ends_the_tables_it_holds_with_its_scope() {
        let inbox = Inbox::with_room(4);
        let subscriber_entries = [HandleEntry::EMPTY, HandleEntry::EMPTY];
        let session_entries = [HandleEntry::EMPTY];
        let subscribers = HandleTable::whole(
            &subscriber_entries,
            IN_SCOPE,
            door(&inbox, SUBSCRIBER),
            Unobserved,
            (),
        );
        let in_session = HandleTable::whole(
            &subscriber_entries,
            IN_SCOPE,
            door(&inbox, SUBSCRIBER),
            Unobserved,
            (),
        );
        let sessions = HandleTable::whole(
            &session_entries,
            PLAIN,
            door(&inbox, SESSION),
            Unobserved,
            (in_session, ()),
        );
        let session = sessions.take().unwrap();
        let first = subscribers.take_in(&session).unwrap();
        let second = subscribers.take_in(&session).unwrap();
        let at = session.index();
        assert_eq!(session.release(), EndAnswer::Posted);
        assert_eq!(
            inbox.ends(),
            vec![(SESSION, released(at, How::Explicit, 2))]
        );
        assert_eq!(first.release(), EndAnswer::Ended);
        let (_, end) = inbox.take_first().unwrap();
        sessions.taken(&end);
        assert_eq!(second.release(), EndAnswer::Ended);
        assert!(inbox.ends().is_empty());
        assert!(free(&subscriber_entries, 0) && free(&subscriber_entries, 1));
        assert!(free(&session_entries, 0));
    }

    /// An observer that keeps every step of the door it is told, in order.
    #[derive(Default)]
    struct Steps(Mutex<Vec<DoorStep>>);

    impl ContractObserver for Steps {
        fn report(&self, _report: Report, _index: usize) {}

        fn stepped(&self, step: DoorStep) {
            self.0.lock().unwrap().push(step);
        }
    }

    fn step(op: HandleOp, kind: &'static str, at: SlotIndex) -> DoorStep {
        DoorStep::Handle(HandleStep {
            op,
            kind,
            slot: at.slot,
            generation: at.generation,
        })
    }

    fn end_told(released: bool, dropped: bool, scoped: u32) -> EndTold {
        EndTold {
            released,
            dropped,
            scoped,
        }
    }

    /// docs/formal/HostHandle.tla: each step a table takes is told to its
    /// observer as the action of the model it is, with its kind and the
    /// handle's index at the generation the step took it at, once and in the
    /// order the table took them; a run refused for an ended delivery is told
    /// too. Turns red if a step is told twice, left untold, told under
    /// another kind, or told at the generation its end advanced to.
    #[test]
    fn each_step_of_a_table_is_told_to_its_observer_as_the_model_names_it() {
        let steps = Steps::default();
        let inbox = Inbox::with_room(8);
        let subscriber_entries = [HandleEntry::EMPTY, HandleEntry::EMPTY];
        let subscribers = HandleTable::over(
            &subscriber_entries,
            2,
            IN_SCOPE,
            door(&inbox, SUBSCRIBER),
            &steps,
            &[],
        )
        .unwrap();
        let scoped: [&(dyn ScopedKind + Sync); 1] = [&subscribers];
        let session_entries = [HandleEntry::EMPTY];
        let sessions = HandleTable::over(
            &session_entries,
            1,
            PLAIN,
            door(&inbox, SESSION),
            &steps,
            &scoped,
        )
        .unwrap();

        let session = sessions.take().unwrap();
        let s = session.index();
        let sub = subscribers.take_in(&session).unwrap();
        let b = sub.index();
        {
            let _run = sub.start_run().unwrap();
        }
        assert_eq!(sub.end_delivery(), EndAnswer::Posted);
        let (_, end) = inbox.take_first().unwrap();
        subscribers.taken(&end);
        assert!(matches!(sub.start_run(), Err(RunRefused::DeliveryEnded)));
        assert_eq!(sub.release(), EndAnswer::Posted);
        let (_, end) = inbox.take_first().unwrap();
        subscribers.taken(&end);
        inbox.set_room(0);
        drop(session);
        inbox.set_room(1);
        assert!(sessions.flush());
        let (_, end) = inbox.take_first().unwrap();
        sessions.taken(&end);
        let again = sessions.take().unwrap();
        let a = again.index();
        assert_eq!(a.generation, SlotIndex::next_generation(s.generation));
        assert_eq!(sessions.machine_end(a), Ok(0));
        assert_eq!(again.release(), EndAnswer::Ended);

        assert_eq!(
            *steps.0.lock().unwrap(),
            vec![
                step(HandleOp::Take { scope: None }, "session", s),
                step(
                    HandleOp::Take {
                        scope: Some((s.slot, s.generation)),
                    },
                    "subscriber",
                    b,
                ),
                step(HandleOp::StartRun, "subscriber", b),
                step(HandleOp::FinishRun, "subscriber", b),
                step(HandleOp::EndDelivery, "subscriber", b),
                step(
                    HandleOp::TakeEnd(end_told(false, false, 0)),
                    "subscriber",
                    b
                ),
                step(HandleOp::RunRefused, "subscriber", b),
                step(HandleOp::Release, "subscriber", b),
                step(HandleOp::TakeEnd(end_told(true, false, 0)), "subscriber", b),
                step(HandleOp::Drop, "session", s),
                step(HandleOp::Flush(end_told(true, true, 0)), "session", s),
                step(HandleOp::TakeEnd(end_told(true, true, 0)), "session", s),
                step(HandleOp::Take { scope: None }, "session", a),
                step(HandleOp::MachineEnd, "session", a),
                step(HandleOp::LetGo, "session", a),
            ]
        );
    }

    /// An inbox that takes every end, for a door declared in a `static`.
    struct Posted(Mutex<Vec<(usize, HandleEnd)>>);

    impl HandleEndInbox for Posted {
        fn post_end(&self, kind: usize, end: HandleEnd) -> Result<(), HandleEnd> {
            self.0.lock().unwrap().push((kind, end));
            Ok(())
        }
    }

    /// A table is made in a constant expression over a `static` span, and its
    /// sink posts each end as the end of its own kind.
    #[test]
    fn a_table_declared_in_a_static_posts_each_end_as_its_kind_s() {
        static POSTED: Posted = Posted(Mutex::new(Vec::new()));
        static ENTRIES: [HandleEntry; 1] = [HandleEntry::EMPTY; 1];
        static TABLE: HandleTable<'static, KindSink<&'static Posted>, Unobserved, ()> =
            HandleTable::whole(
                &ENTRIES,
                DELIVERING,
                KindSink::new(&POSTED, 3),
                Unobserved,
                (),
            );
        let handle = TABLE.take().unwrap();
        let index = handle.index();
        assert_eq!(handle.end_delivery(), EndAnswer::Posted);
        assert_eq!(handle.release(), EndAnswer::Posted);
        assert_eq!(
            *POSTED.0.lock().unwrap(),
            vec![
                (3, delivery_ended(index, How::Explicit)),
                (3, released(index, How::Explicit, 0)),
            ]
        );
    }
}
