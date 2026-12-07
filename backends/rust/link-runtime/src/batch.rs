// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A link's batching transmit side (docs/adr/0111, D3 and D4): the instances
//! of one link that build their batches in slots of the transmit pool they
//! share, and the driver that takes what they armed.
//!
//! The machine owns its batches. An instance holds at most one open batch per
//! stage, in a slot the pool lent it with the link's headroom in front. The
//! machine opens a batch with its envelope, appends messages while the batch
//! stays within the instance's frame limit, and arms it; each operation
//! answers an outcome of `sce:std/link/tx_outcome.scxml` at once, and one
//! that does not answer `ok` changes nothing. The driver runs outside the
//! macrostep: it takes armed slots in strict priority of their stage, and in
//! arming order within a stage, writes the link's prefix into the headroom,
//! hands prefix and batch to its world as one range, and returns the slot to
//! the pool when the world is done with it: the driver is a body of the seam
//! `sce:std/link/link_lend.scxml`, proved against its contracts
//! (docs/adr/0170, the amendment in order step 5), run over a [`LendWorld`]
//! that hands each range to the deployment's [`LendStack`]. The machine lowers an instance's
//! frame limit and never raises it, and asks its close, after what it armed
//! has been taken or at once with what it armed discarded. The host ends an
//! instance by saying so, [`LinkInstance::close`]; an instance dropped
//! without its close is ended all the same, marked `dropped`, and reported
//! to the deployment's [`ContractObserver`] as `link/dropped`.
//!
//! This is the behaviour `docs/formal/LinkChannel.tla` states: its actions are
//! the methods here (`Open` [`LinkChannel::open_batch`], `AppendMessage`
//! [`LinkChannel::append`], `Arm` [`LinkChannel::arm`], `LowerLimit`
//! [`LinkChannel::lower_limit`], `MachineClose` [`LinkChannel::ask_close`],
//! `Take` and `Complete` [`LinkInstance::pump`], `HostClose`
//! [`LinkInstance::close`], `HostDrop` the drop of a [`LinkInstance`]).

use core::cell::RefCell;

use crate::contract::{ContractObserver, Report, Unobserved};
use crate::generated::close_cause::CloseCause;
use crate::generated::close_reason::CloseReason;
use crate::generated::closed::ClosedPayload;
use crate::generated::lend_outcome::LendOutcome;
use crate::generated::link_lend::{LinkLend, LinkLendWorld};
use crate::generated::link_tx::{LinkTx, LinkTxWorld};
use crate::generated::tx_outcome::TxOutcome;
use crate::Driver;
use sce_portable_bytes::SlotIndex;

/// Why a pool lent no slot.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LendRefusal {
    /// Every slot the pool counts is out.
    Exhausted,
    /// The length cannot hold the headroom and one byte, or passes the
    /// pool's slot length.
    Short,
}

/// A link's transmit pool, as the instances of a batching link lend from it
/// (docs/adr/0111, D4): a slot lent for a batch, its frame's room, armed for
/// the driver and named by its index from then on, taken with the link's
/// prefix in front, and returned when the world is done with it.
///
/// An armed slot is named by the index `sce:std/collection/slot_index.scxml`
/// declares, [`SlotIndex`], which is how the seam `link_lend` names the range
/// the driver is lent (its `slot` and `generation`). A generated link
/// implements it over the pool of its `<sce:tx-pool>`.
pub trait TxLend {
    /// A slot lent for a batch, which the instance writes.
    type Lent;

    /// The pool's slot length: the most an instance's slot may be.
    fn slot_len(&self) -> usize;

    /// Lend a free slot `len` bytes long, `headroom` of them kept in front
    /// of the frame.
    fn lend(&self, len: usize, headroom: usize) -> Result<Self::Lent, LendRefusal>;

    /// The frame's room of a lent slot: its bytes after the headroom.
    fn room<'s>(&'s self, slot: &'s mut Self::Lent) -> &'s mut [u8];

    /// Arm a lent slot whose first `frame` bytes of room hold the frame;
    /// the slot back when the frame is longer than the room.
    fn arm(&self, slot: Self::Lent, frame: usize) -> Result<SlotIndex, Self::Lent>;

    /// Return a lent slot to the pool unarmed.
    fn give_back(&self, slot: Self::Lent);

    /// Return an armed slot the driver never took to the pool, unsent.
    fn unarm(&self, index: SlotIndex) -> bool;

    /// Take an armed slot for the world, `prefix` written just in front of
    /// its frame: the bytes of prefix and frame, as one range.
    ///
    /// # Safety
    /// The caller is the driver handing the range to its world: nothing may
    /// write the slot, and the range is read only, until [`Self::complete`]
    /// returns it.
    unsafe fn take(&self, index: SlotIndex, prefix: &[u8]) -> Option<&[u8]>;

    /// Return a slot the driver took to the pool: the world is done with it.
    ///
    /// # Safety
    /// The world has read the range [`Self::take`] handed out for `index`,
    /// and holds no reference to it.
    unsafe fn complete(&self, index: SlotIndex) -> bool;
}

/// The stack below a lending driver (docs/adr/0111, D3): what reads a range
/// of a slot in place, named by the slot's index, and says when it reads it
/// no more. It is the world of the seam `sce:std/link/link_lend.scxml` as a
/// deployment gives it; [`LendWorld`] adapts it to the seam's world, which
/// the seam's body is proved over.
pub trait LendStack {
    /// The stack takes a range now; while it does not, the armed slots wait.
    fn accepts(&mut self) -> bool;

    /// Send `range`, the bytes of the slot `index` names: `held` while the
    /// stack still reads it, the range staying valid and unwritten until
    /// [`Self::finished`] answers otherwise for `index`; `done` when it sent
    /// it and reads it no more; `refused` when it sent nothing of it and reads
    /// it no more.
    fn send(&mut self, index: SlotIndex, range: &[u8]) -> LendOutcome;

    /// What the stack did with the range of `index` it answered `held`:
    /// `held` while it still reads it, `done` or `refused` once it reads it
    /// no more.
    fn finished(&mut self, index: SlotIndex) -> LendOutcome;
}

/// The world of the seam `link_lend` a batching link's pump runs a body of it
/// over (docs/adr/0170, the amendment in order step 5): a [`LendStack`], with
/// the range the pump took for the body's next `take`, the last range the
/// stack said it reads no more, and the slot the body returned, which the pump
/// gives back to the pool.
///
/// The world's calls keep their contracts as the stack keeps its own:
/// `transmit` hands the stack the range the pump took, when the body names
/// that range; `tx_complete` returns a slot only when the stack said last it
/// is done with that range, the call's precondition, so no slot the stack
/// still reads returns to the pool whatever a body does.
#[derive(Debug)]
pub struct LendWorld<'r, K> {
    stack: K,
    staged: Option<(SlotIndex, &'r [u8])>,
    finished: Option<SlotIndex>,
    returned: Option<SlotIndex>,
}

impl<K: LendStack> LendWorld<'_, K> {
    /// The world over `stack`, holding no range.
    pub fn new(stack: K) -> Self {
        Self {
            stack,
            staged: None,
            finished: None,
            returned: None,
        }
    }

    /// The stack below.
    pub fn stack(&self) -> &K {
        &self.stack
    }

    /// The stack below, to change what the body does not: what a test
    /// stages for its next answer, say.
    pub fn stack_mut(&mut self) -> &mut K {
        &mut self.stack
    }
}

impl<K: LendStack> LinkLendWorld for LendWorld<'_, K> {
    fn accepts(&mut self) -> bool {
        self.stack.accepts()
    }

    fn transmit(&mut self, slot: u32, generation: u64, length: u32) -> LendOutcome {
        let index = SlotIndex::new(slot, generation);
        // Only the range the pump took for this call is handed on, and only
        // under its own index and length: a body that names another range
        // is answered `refused`, and no slot is returned for it.
        let Some(range) = self
            .staged
            .take()
            .filter(|(staged, range)| *staged == index && range.len() == length as usize)
            .map(|(_, range)| range)
        else {
            return LendOutcome::Refused;
        };
        let outcome = self.stack.send(index, range);
        if outcome != LendOutcome::Held {
            self.finished = Some(index);
        }
        outcome
    }

    fn finished(&mut self, slot: u32, generation: u64) -> LendOutcome {
        let index = SlotIndex::new(slot, generation);
        let outcome = self.stack.finished(index);
        if outcome != LendOutcome::Held {
            self.finished = Some(index);
        }
        outcome
    }

    fn tx_complete(&mut self, slot: u32, generation: u64) {
        let index = SlotIndex::new(slot, generation);
        if self.finished == Some(index) {
            self.finished = None;
            self.returned = Some(index);
        }
    }
}

/// The copying driver is a stack that is done with each range when its
/// `tx` returns: its body copies what it keeps, so it holds no range, and a
/// frame its body drops is refused.
impl<B: LinkTx<W>, W: LinkTxWorld> LendStack for Driver<B, W> {
    fn accepts(&mut self) -> bool {
        true
    }

    fn send(&mut self, _index: SlotIndex, range: &[u8]) -> LendOutcome {
        match self.tx(range) {
            Ok(()) => LendOutcome::Done,
            Err(_) => LendOutcome::Refused,
        }
    }

    fn finished(&mut self, _index: SlotIndex) -> LendOutcome {
        LendOutcome::Done
    }
}

/// A stage of a link that declares `S` of them: a `uint8` below `S`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Stage<const S: usize>(u8);

impl<const S: usize> Stage<S> {
    /// The stage `number`, when it is below `S`.
    pub const fn new(number: u8) -> Option<Self> {
        if (number as usize) < S {
            Some(Self(number))
        } else {
            None
        }
    }

    /// The stage's number.
    pub const fn number(self) -> u8 {
        self.0
    }

    const fn at(self) -> usize {
        self.0 as usize
    }
}

/// Why an encoding wrote no message.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Encoding {
    /// The room it was given is too short for the message.
    Short,
    /// The codec cannot write the value.
    Refused,
}

/// What the host states of an instance it opens (docs/adr/0111, D3, "A
/// run-time frame limit"): the transport's own.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Opened {
    /// The length of each slot the instance lends, its headroom among it.
    pub slot_len: usize,
    /// The longest frame the instance sends, its prefix not counted.
    pub frame_limit: usize,
    /// The transport is a byte stream, so the frame's length is written
    /// into the headroom in front of it (docs/adr/0111, D4).
    pub streamed: bool,
}

/// Which of the events of an instance its link declares (`<sce:tx-room>`,
/// `<sce:tx-idle>`, `<sce:closed>`); one it does not declare is never posted.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Posts {
    /// `<sce:tx-room>`.
    pub room: bool,
    /// `<sce:tx-idle>`.
    pub idle: bool,
    /// `<sce:closed>`.
    pub closed: bool,
}

/// An event posted for an instance.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum LinkEvent {
    /// `<sce:tx-room>`: a slot returned to the pool after an operation of the
    /// instance answered `poolExhausted`.
    Room,
    /// `<sce:tx-idle>`: the driver took every slot the instance armed while
    /// it holds an open batch.
    Idle,
    /// `<sce:closed>`: the instance closed, with why and how many armed
    /// slots it returned unsent; its last event, after which its key is stale.
    Closed(ClosedPayload),
}

/// An instance's name, as the machine holds it: its place in the channel and
/// the generation of the opening there, so a key kept past its instance's
/// end names no instance.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct InstanceKey {
    at: usize,
    generation: u64,
}

impl InstanceKey {
    /// The instance's place in its channel.
    pub const fn place(self) -> usize {
        self.at
    }
}

/// What a pump of an instance's driver did.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Pumped {
    /// The armed slots taken and handed to the world.
    pub taken: usize,
    /// The slots returned to the pool because the world was done with them.
    pub completed: usize,
    /// The frames the world refused; their slots returned to the pool.
    pub refused: usize,
}

/// The close the machine asked of an instance.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Ask {
    /// `<sce:link-close>`: once what it armed has been taken.
    Drain,
    /// `<sce:link-close armed="discard">`: at once, what it armed returned.
    Discard,
}

/// Where an instance is in its life.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Life {
    /// No instance holds the place.
    Vacant,
    /// The machine may use the instance.
    Open,
    /// The machine asked its close; the host completes it.
    Asked(Ask),
    /// The instance ended; its closed record waits to be taken.
    Ended,
}

/// A batch open on a stage: its slot and how much of the frame's room it
/// holds, and whether it holds a message besides its envelope.
struct Batch<L> {
    slot: L,
    used: usize,
    messages: bool,
}

/// An armed slot: its stage, its place in the instance's arming order, and
/// the length of its frame, which a streamed instance's prefix states.
#[derive(Clone, Copy)]
struct Armed<I> {
    stage: u8,
    order: u64,
    index: I,
    length: usize,
}

/// One place of a channel.
struct Entry<L, I, const S: usize, const A: usize> {
    life: Life,
    generation: u64,
    opened: Opened,
    open: [Option<Batch<L>>; S],
    armed: [Option<Armed<I>>; A],
    order: u64,
    unsent: u32,
    wants_room: bool,
    room: bool,
    idle: bool,
    closed: Option<ClosedPayload>,
}

impl<L, I: Copy, const S: usize, const A: usize> Entry<L, I, S, A> {
    fn vacant() -> Self {
        Self {
            life: Life::Vacant,
            generation: 0,
            opened: Opened {
                slot_len: 0,
                frame_limit: 0,
                streamed: false,
            },
            open: core::array::from_fn(|_| None),
            armed: [None; A],
            order: 0,
            unsent: 0,
            wants_room: false,
            room: false,
            idle: false,
            closed: None,
        }
    }

    fn armed_count(&self) -> usize {
        self.armed.iter().filter(|armed| armed.is_some()).count()
    }

    /// The place of the armed slot the driver takes next: of the lowest
    /// stage, and the first armed within it.
    fn next_armed(&self) -> Option<usize> {
        self.armed
            .iter()
            .enumerate()
            .filter_map(|(at, armed)| armed.map(|armed| (armed.stage, armed.order, at)))
            .min()
            .map(|(_, _, at)| at)
    }

    fn holds_an_open_batch(&self) -> bool {
        self.open.iter().any(Option::is_some)
    }

    /// The longest a batch may grow: the instance's frame limit, and the
    /// room its slot leaves after the headroom.
    fn frame_cap(&self, headroom: usize) -> usize {
        self.opened
            .frame_limit
            .min(self.opened.slot_len.saturating_sub(headroom))
    }
}

/// What a channel holds, behind its one borrow.
struct State<P: TxLend, const N: usize, const S: usize, const A: usize> {
    entries: [Entry<P::Lent, SlotIndex, S, A>; N],
}

/// The instances of one batching link over the transmit pool they share
/// (docs/adr/0111, D3): `N` places, `S` stages each, at most `A` slots armed
/// by an instance at once (the pool's slot count bounds it).
///
/// The machine's operations take an instance by its [`InstanceKey`]; the
/// host holds each instance as a [`LinkInstance`], which it ends by
/// [`LinkInstance::close`].
pub struct LinkChannel<P: TxLend, const N: usize, const S: usize, const A: usize, O = Unobserved>
where
    O: ContractObserver,
{
    pool: P,
    headroom: usize,
    /// The link writes a length of its own in front of a streamed frame; a
    /// link its framer's header frames writes none (docs/adr/0111, amendment
    /// of 2026-12-07).
    prefixed: bool,
    posts: Posts,
    observer: O,
    state: RefCell<State<P, N, S, A>>,
}

impl<P: TxLend, const N: usize, const S: usize, const A: usize, O: ContractObserver>
    LinkChannel<P, N, S, A, O>
{
    /// A channel of no instance over `pool`, each slot lent with `headroom`
    /// in front of its frame, posting the events `posts` names and reporting
    /// what a host does against its contract to `observer`.
    pub fn new(pool: P, headroom: usize, posts: Posts, observer: O) -> Self {
        Self::of(pool, headroom, true, posts, observer)
    }

    /// A channel of no instance over `pool` for a link its framer's header
    /// frames (docs/adr/0111, amendment of 2026-12-07): a frame is the bytes
    /// its messages encode to, each one of the framer's, and the link writes
    /// nothing in front of it, so a slot keeps no headroom and a streamed
    /// instance's frame limit needs no length of the link's own to fit.
    pub fn framed_by_header(pool: P, posts: Posts, observer: O) -> Self {
        Self::of(pool, 0, false, posts, observer)
    }

    fn of(pool: P, headroom: usize, prefixed: bool, posts: Posts, observer: O) -> Self {
        Self {
            pool,
            headroom,
            prefixed,
            posts,
            observer,
            state: RefCell::new(State {
                entries: core::array::from_fn(|_| Entry::vacant()),
            }),
        }
    }

    /// The pool the instances lend from.
    pub fn pool(&self) -> &P {
        &self.pool
    }

    /// The deployment's observer of the host's contract.
    pub fn observer(&self) -> &O {
        &self.observer
    }

    /// The host opens an instance with what its transport states: the
    /// instance it holds, or `None` when every place is held, the slot length
    /// passes the pool's, the frame limit is zero, or the instance is streamed,
    /// the link writes a length of its own in front of a frame, and its longest
    /// frame's length does not fit the headroom, which holds it in at most
    /// eight bytes.
    pub fn open(&self, opened: Opened) -> Option<LinkInstance<'_, P, N, S, A, O>> {
        if opened.slot_len > self.pool.slot_len()
            || opened.frame_limit == 0
            || (opened.streamed && self.prefixed && !length_fits(opened.frame_limit, self.headroom))
        {
            return None;
        }
        let mut state = self.state.borrow_mut();
        let (at, entry) = state
            .entries
            .iter_mut()
            .enumerate()
            .find(|(_, entry)| entry.life == Life::Vacant)?;
        entry.life = Life::Open;
        entry.opened = opened;
        entry.order = 0;
        entry.unsent = 0;
        entry.wants_room = false;
        entry.room = false;
        entry.idle = false;
        entry.closed = None;
        Some(LinkInstance {
            channel: self,
            key: InstanceKey {
                at,
                generation: entry.generation,
            },
            ended: false,
        })
    }

    /// `<sce:link-open>`: a free slot lent to `stage`, the envelope encoded at
    /// the start of its frame by `encode`, which is handed the room and
    /// answers how many bytes it wrote.
    pub fn open_batch<F>(&self, key: InstanceKey, stage: Stage<S>, encode: F) -> TxOutcome
    where
        F: FnOnce(&mut [u8]) -> Result<usize, Encoding>,
    {
        let mut state = self.state.borrow_mut();
        let Some(entry) = usable(&mut state.entries, key) else {
            return TxOutcome::StaleLink;
        };
        if entry.open[stage.at()].is_some() {
            return TxOutcome::BatchOpen;
        }
        if entry.opened.slot_len <= self.headroom {
            return TxOutcome::SlotShort;
        }
        let mut slot = match self.pool.lend(entry.opened.slot_len, self.headroom) {
            Ok(slot) => slot,
            Err(LendRefusal::Exhausted) => {
                entry.wants_room = true;
                return TxOutcome::PoolExhausted;
            }
            Err(LendRefusal::Short) => return TxOutcome::SlotShort,
        };
        let cap = entry.frame_cap(self.headroom);
        let room = self.pool.room(&mut slot);
        let cap = cap.min(room.len());
        let written = room.get_mut(..cap).map_or(Err(Encoding::Short), encode);
        match written {
            Ok(used) if used <= cap => {
                entry.open[stage.at()] = Some(Batch {
                    slot,
                    used,
                    messages: false,
                });
                TxOutcome::Ok
            }
            Ok(_) | Err(Encoding::Short) => {
                self.pool.give_back(slot);
                TxOutcome::PastLimit
            }
            Err(Encoding::Refused) => {
                self.pool.give_back(slot);
                TxOutcome::EncodeRefused
            }
        }
    }

    /// `<sce:link-append>`: a message encoded by `encode` at the end of the
    /// batch open on `stage`. One that does not fit is rolled back:
    /// `slotFull` when the batch holds a message besides its envelope, so
    /// the machine arms it and opens another, and `pastLimit` when it holds
    /// its envelope alone, which no batch has more room than.
    pub fn append<F>(&self, key: InstanceKey, stage: Stage<S>, encode: F) -> TxOutcome
    where
        F: FnOnce(&mut [u8]) -> Result<usize, Encoding>,
    {
        let mut state = self.state.borrow_mut();
        let Some(entry) = usable(&mut state.entries, key) else {
            return TxOutcome::StaleLink;
        };
        let cap = entry.frame_cap(self.headroom);
        let Some(batch) = entry.open[stage.at()].as_mut() else {
            return TxOutcome::NoOpenBatch;
        };
        let room = self.pool.room(&mut batch.slot);
        let cap = cap.min(room.len());
        let written = room
            .get_mut(batch.used..cap)
            .map_or(Err(Encoding::Short), encode);
        let full = if batch.messages {
            TxOutcome::SlotFull
        } else {
            TxOutcome::PastLimit
        };
        match written {
            Ok(length) if length <= cap.saturating_sub(batch.used) => {
                batch.used += length;
                batch.messages = true;
                TxOutcome::Ok
            }
            Ok(_) | Err(Encoding::Short) => full,
            Err(Encoding::Refused) => TxOutcome::EncodeRefused,
        }
    }

    /// `<sce:link-arm>`: the batch open on `stage` queued for the driver,
    /// behind what the stage armed before it.
    pub fn arm(&self, key: InstanceKey, stage: Stage<S>) -> TxOutcome {
        let mut state = self.state.borrow_mut();
        let Some(entry) = usable(&mut state.entries, key) else {
            return TxOutcome::StaleLink;
        };
        let Some(free_at) = entry.armed.iter().position(Option::is_none) else {
            // Every slot the pool counts is armed by this instance, so the
            // batch's own slot cannot be among them: unreachable while `A`
            // is at least the pool's slot count, and refused unchanged.
            return TxOutcome::PoolExhausted;
        };
        let Some(batch) = entry.open[stage.at()].take() else {
            return TxOutcome::NoOpenBatch;
        };
        match self.pool.arm(batch.slot, batch.used) {
            Ok(index) => {
                entry.armed[free_at] = Some(Armed {
                    stage: stage.number(),
                    order: entry.order,
                    index,
                    length: batch.used,
                });
                entry.order = entry.order.wrapping_add(1);
                TxOutcome::Ok
            }
            Err(slot) => {
                // The batch never grows past its slot's room, so the pool
                // arms every batch; one it refused is put back as it was.
                entry.open[stage.at()] = Some(Batch {
                    slot,
                    used: batch.used,
                    messages: batch.messages,
                });
                TxOutcome::PastLimit
            }
        }
    }

    /// `<sce:link-limit>`: the instance's frame limit lowered to `limit`.
    /// It only falls: a value above the current limit answers `notLower`,
    /// zero `limitShort`, and a value below a batch open on a stage
    /// `batchOpen`; the current limit itself is `ok` and changes nothing.
    pub fn lower_limit(&self, key: InstanceKey, limit: usize) -> TxOutcome {
        let mut state = self.state.borrow_mut();
        let Some(entry) = usable(&mut state.entries, key) else {
            return TxOutcome::StaleLink;
        };
        if limit == 0 {
            return TxOutcome::LimitShort;
        }
        if limit > entry.opened.frame_limit {
            return TxOutcome::NotLower;
        }
        if entry.open.iter().flatten().any(|batch| batch.used > limit) {
            return TxOutcome::BatchOpen;
        }
        entry.opened.frame_limit = limit;
        TxOutcome::Ok
    }

    /// `<sce:link-close>`: the machine asks the host to close the instance,
    /// its open batches returned to the pool; once what it armed has been
    /// taken, or, with `discard`, at once, what it armed returned unsent.
    /// Every operation of the instance answers `staleLink` from then on.
    pub fn ask_close(&self, key: InstanceKey, discard: bool) -> TxOutcome {
        let mut state = self.state.borrow_mut();
        let entries = &mut state.entries;
        let Some(entry) = usable(entries, key) else {
            return TxOutcome::StaleLink;
        };
        let mut returned = return_open(&self.pool, entry);
        if discard {
            let unsent = return_armed(&self.pool, entry);
            entry.unsent = entry.unsent.saturating_add(unsent);
            returned += unsent as usize;
            entry.life = Life::Asked(Ask::Discard);
        } else {
            entry.life = Life::Asked(Ask::Drain);
        }
        if returned > 0 {
            tell_room(entries, Some(key.at), self.posts);
        }
        TxOutcome::Ok
    }

    /// The next event posted for an instance, with the instance's key. An
    /// instance's `closed` comes after every other event of it, and taking it
    /// frees the instance's place: its key is stale from then on.
    pub fn next_event(&self) -> Option<(InstanceKey, LinkEvent)> {
        let mut state = self.state.borrow_mut();
        for (at, entry) in state.entries.iter_mut().enumerate() {
            let key = InstanceKey {
                at,
                generation: entry.generation,
            };
            if entry.room {
                entry.room = false;
                return Some((key, LinkEvent::Room));
            }
            if entry.idle {
                entry.idle = false;
                return Some((key, LinkEvent::Idle));
            }
            if let Some(closed) = entry.closed.take() {
                vacate(entry);
                return Some((key, LinkEvent::Closed(closed)));
            }
        }
        None
    }

    /// The machine asked the instance's close and the host may complete it
    /// now: the machine discarded what it armed, or the driver took it all.
    fn close_due(&self, key: InstanceKey) -> bool {
        let state = self.state.borrow();
        state.entries.get(key.at).is_some_and(|entry| {
            entry.generation == key.generation
                && match entry.life {
                    Life::Asked(Ask::Discard) => true,
                    Life::Asked(Ask::Drain) => entry.armed_count() == 0,
                    Life::Vacant | Life::Open | Life::Ended => false,
                }
        })
    }

    /// The driver's turn for the instance at `key`, a body of the seam
    /// `link_lend` over `world`: while the body holds a range, the oldest one
    /// is asked about and its slot returned once the world reads it no more;
    /// then, while the body is ready, the instance's armed slots are taken,
    /// the lowest stage first and each stage in arming order, and each range
    /// handed to the body, which hands it to the world.
    fn pump<'c, K, B>(
        &'c self,
        key: InstanceKey,
        body: &mut B,
        world: &mut LendWorld<'c, K>,
    ) -> Pumped
    where
        K: LendStack,
        B: LinkLend<LendWorld<'c, K>>,
    {
        let mut pumped = Pumped::default();
        while body.holds(world) {
            let completion = body.complete(world);
            self.give_back_returned(world);
            match completion.outcome {
                LendOutcome::Held => break,
                LendOutcome::Done => pumped.completed += 1,
                LendOutcome::Refused => pumped.refused += 1,
            }
        }
        while body.ready(world) {
            let Some((index, prefix)) = self.take_next(key) else {
                break;
            };
            // A streamed frame's length, little-endian, in the headroom's
            // width, which `open` checked holds it; none for a datagram, nor
            // for a link its framer's header frames.
            let width = if prefix.streamed && self.prefixed {
                self.headroom
            } else {
                0
            };
            let bytes = (prefix.length as u64).to_le_bytes();
            let written = bytes.get(..width).unwrap_or(&[]);
            // SAFETY: the pump is the instance's driver: the range goes to its
            // world, and the slot is returned only once the world is done.
            let Some(range) = (unsafe { self.pool.take(index, written) }) else {
                pumped.refused += 1;
                continue;
            };
            let Ok(length) = u32::try_from(range.len()) else {
                // A range the seam cannot measure is handed to no world.
                self.complete(index);
                pumped.refused += 1;
                continue;
            };
            pumped.taken += 1;
            world.staged = Some((index, range));
            let outcome = body.take(world, index.slot, index.generation, length);
            world.staged = None;
            self.give_back_returned(world);
            match outcome {
                LendOutcome::Held => {}
                LendOutcome::Done => pumped.completed += 1,
                LendOutcome::Refused => pumped.refused += 1,
            }
        }
        pumped
    }

    /// The slot the body returned through `world`'s `tx_complete`, if any,
    /// back in the pool.
    fn give_back_returned<K>(&self, world: &mut LendWorld<'_, K>) {
        if let Some(index) = world.returned.take() {
            self.complete(index);
        }
    }

    /// The armed slot of the instance at `key` the driver takes next, out of
    /// the instance's armed set, and what its prefix states.
    fn take_next(&self, key: InstanceKey) -> Option<(SlotIndex, Prefix)> {
        let mut state = self.state.borrow_mut();
        let posts = self.posts;
        let entry = state
            .entries
            .get_mut(key.at)
            .filter(|entry| entry.generation == key.generation)?;
        if !matches!(entry.life, Life::Open | Life::Asked(_)) {
            return None;
        }
        let at = entry.next_armed()?;
        let armed = entry.armed.get_mut(at)?.take()?;
        if posts.idle && entry.armed_count() == 0 && entry.holds_an_open_batch() {
            entry.idle = true;
        }
        Some((
            armed.index,
            Prefix {
                streamed: entry.opened.streamed,
                length: armed.length,
            },
        ))
    }

    /// The world is done with the slot `index` names: it returns to the pool,
    /// and every instance that asked for room is told.
    fn complete(&self, index: SlotIndex) {
        // SAFETY: `index` is a slot the pump took and the world reported done,
        // or one it handed no world.
        let returned = unsafe { self.pool.complete(index) };
        if returned {
            let mut state = self.state.borrow_mut();
            tell_room(&mut state.entries, None, self.posts);
        }
    }

    /// The end of the instance at `key` for `reason` (`HostClose`, or the
    /// close the machine asked completed, or a drop): what it lent and armed
    /// returned, what it armed counted unsent, and its closed record posted.
    fn end(&self, key: InstanceKey, cause: End) {
        let mut state = self.state.borrow_mut();
        let entries = &mut state.entries;
        let Some(entry) = entries
            .get_mut(key.at)
            .filter(|entry| entry.generation == key.generation)
        else {
            return;
        };
        let reason = match (entry.life, cause) {
            (Life::Vacant | Life::Ended, _) => return,
            (_, End::Dropped) => CloseReason::Dropped,
            (Life::Asked(Ask::Drain), End::Host(_)) => CloseReason::Asked,
            (Life::Asked(Ask::Discard), End::Host(_)) => CloseReason::Discarded,
            (Life::Open, End::Host(CloseCause::Peer)) => CloseReason::Peer,
            (Life::Open, End::Host(CloseCause::Host)) => CloseReason::Host,
        };
        let lent = return_open(&self.pool, entry);
        let armed = return_armed(&self.pool, entry);
        let unsent = entry.unsent.saturating_add(armed);
        entry.wants_room = false;
        entry.room = false;
        entry.idle = false;
        if self.posts.closed {
            entry.life = Life::Ended;
            entry.closed = Some(ClosedPayload { reason, unsent });
        } else {
            vacate(entry);
        }
        if lent + armed as usize > 0 {
            tell_room(entries, Some(key.at), self.posts);
        }
    }
}

/// What the prefix of a taken frame states.
struct Prefix {
    streamed: bool,
    length: usize,
}

/// How an instance ended, besides the close the machine asked.
#[derive(Debug, Clone, Copy)]
enum End {
    /// The host's close, for `cause`.
    Host(CloseCause),
    /// The host's value dropped without its close.
    Dropped,
}

/// A length up to `limit` is written in `width` bytes, at most eight.
fn length_fits(limit: usize, width: usize) -> bool {
    match width {
        0 => false,
        1..=7 => (limit as u64) >> (8 * width) == 0,
        8 => true,
        _ => false,
    }
}

/// The entry `key` names, when the machine may use it: open, and not asked
/// to close.
fn usable<L, I, const S: usize, const A: usize>(
    entries: &mut [Entry<L, I, S, A>],
    key: InstanceKey,
) -> Option<&mut Entry<L, I, S, A>> {
    entries
        .get_mut(key.at)
        .filter(|entry| entry.generation == key.generation && entry.life == Life::Open)
}

/// Every batch open on the entry returned to the pool unarmed; how many.
fn return_open<P: TxLend, const S: usize, const A: usize>(
    pool: &P,
    entry: &mut Entry<P::Lent, SlotIndex, S, A>,
) -> usize {
    let mut returned = 0;
    for open in &mut entry.open {
        if let Some(batch) = open.take() {
            pool.give_back(batch.slot);
            returned += 1;
        }
    }
    returned
}

/// Every slot the entry armed and the driver never took returned to the
/// pool unsent; how many.
fn return_armed<P: TxLend, const S: usize, const A: usize>(
    pool: &P,
    entry: &mut Entry<P::Lent, SlotIndex, S, A>,
) -> u32 {
    let mut returned: u32 = 0;
    for armed in &mut entry.armed {
        if let Some(armed) = armed.take() {
            if pool.unarm(armed.index) {
                returned = returned.saturating_add(1);
            }
        }
    }
    returned
}

/// A slot returned to the pool: each instance that asked for room is told,
/// but the one that returned it by its end, and none that has ended.
fn tell_room<L, I, const S: usize, const A: usize>(
    entries: &mut [Entry<L, I, S, A>],
    but: Option<usize>,
    posts: Posts,
) {
    for (at, entry) in entries.iter_mut().enumerate() {
        if entry.wants_room && Some(at) != but && matches!(entry.life, Life::Open | Life::Asked(_))
        {
            entry.wants_room = false;
            entry.room = posts.room;
        }
    }
}

/// The entry's place freed, its generation advanced so every key of the
/// instance that held it is stale.
fn vacate<L, I, const S: usize, const A: usize>(entry: &mut Entry<L, I, S, A>) {
    entry.life = Life::Vacant;
    entry.generation = entry.generation.wrapping_add(1);
}

/// A link instance as the host holds it (docs/adr/0111, D3, "What the host
/// holds, it ends by saying so"): its driver's turn, and its end, by
/// [`Self::close`]. Dropped without its close, the instance is ended all the
/// same, its closed record's reason `dropped`, and the drop is reported to
/// the channel's observer as `link/dropped`.
pub struct LinkInstance<
    'c,
    P: TxLend,
    const N: usize,
    const S: usize,
    const A: usize,
    O = Unobserved,
> where
    O: ContractObserver,
{
    channel: &'c LinkChannel<P, N, S, A, O>,
    key: InstanceKey,
    ended: bool,
}

impl<'c, P: TxLend, const N: usize, const S: usize, const A: usize, O: ContractObserver>
    LinkInstance<'c, P, N, S, A, O>
{
    /// The instance's key, which the machine names it by.
    pub fn key(&self) -> InstanceKey {
        self.key
    }

    /// The driver's turn, `body` a driver of the seam
    /// `sce:std/link/link_lend.scxml` over `world`: the slots of the ranges
    /// the world is done with returned to the pool, oldest first, then the
    /// instance's armed slots taken, its prefix written in front of each
    /// frame, and each range lent to the body while it is ready.
    pub fn pump<K, B>(&self, body: &mut B, world: &mut LendWorld<'c, K>) -> Pumped
    where
        K: LendStack,
        B: LinkLend<LendWorld<'c, K>>,
    {
        self.channel.pump(self.key, body, world)
    }

    /// The machine asked to close the instance and the host may complete it
    /// now, by [`Self::close`]: the machine discarded what it armed, or the
    /// driver has taken it all.
    pub fn close_due(&self) -> bool {
        self.channel.close_due(self.key)
    }

    /// The host ends the instance, for `cause`: its peer closed or the
    /// transport was lost (`peer`), or its own decision (`host`). Where the
    /// machine asked the close, this completes it and the reason is the
    /// machine's.
    pub fn close(mut self, cause: CloseCause) {
        self.ended = true;
        self.channel.end(self.key, End::Host(cause));
    }
}

impl<P: TxLend, const N: usize, const S: usize, const A: usize, O: ContractObserver> Drop
    for LinkInstance<'_, P, N, S, A, O>
{
    fn drop(&mut self) {
        if !self.ended {
            self.channel.end(self.key, End::Dropped);
            self.channel
                .observer
                .report(Report::LinkDropped, self.key.at);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::contract::Counting;
    use crate::generated::init_outcome::InitOutcome;
    use crate::generated::lend_completion::LendCompletionPayload;
    use crate::link_lend_bodies::LoopbackLinkLend;

    /// Where a slot of the [`Book`] is.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum Spot {
        Free,
        Lent,
        Armed { headroom: usize, frame: usize },
        Busy,
    }

    /// A slot the book lent: its place, its headroom and its frame's room.
    struct Loan {
        at: usize,
        headroom: usize,
        room: Vec<u8>,
    }

    /// A transmit pool of slots `len` long, its book open to the tests.
    struct Book {
        len: usize,
        spots: RefCell<Vec<Spot>>,
        bytes: RefCell<Vec<Vec<u8>>>,
    }

    impl Book {
        fn new(count: usize, len: usize) -> Self {
            Self {
                len,
                spots: RefCell::new(vec![Spot::Free; count]),
                bytes: RefCell::new(vec![vec![0; len]; count]),
            }
        }

        fn free(&self) -> usize {
            self.spots
                .borrow()
                .iter()
                .filter(|spot| **spot == Spot::Free)
                .count()
        }
    }

    /// The slot an index of the book names.
    fn at(index: SlotIndex) -> usize {
        index.slot as usize
    }

    impl TxLend for Book {
        type Lent = Loan;

        fn slot_len(&self) -> usize {
            self.len
        }

        fn lend(&self, len: usize, headroom: usize) -> Result<Loan, LendRefusal> {
            if len > self.len || headroom >= len {
                return Err(LendRefusal::Short);
            }
            let mut spots = self.spots.borrow_mut();
            let at = spots
                .iter()
                .position(|spot| *spot == Spot::Free)
                .ok_or(LendRefusal::Exhausted)?;
            spots[at] = Spot::Lent;
            Ok(Loan {
                at,
                headroom,
                room: vec![0; len - headroom],
            })
        }

        fn room<'s>(&'s self, slot: &'s mut Loan) -> &'s mut [u8] {
            &mut slot.room
        }

        fn arm(&self, slot: Loan, frame: usize) -> Result<SlotIndex, Loan> {
            if frame > slot.room.len() {
                return Err(slot);
            }
            let mut bytes = self.bytes.borrow_mut();
            bytes[slot.at][slot.headroom..slot.headroom + frame]
                .copy_from_slice(&slot.room[..frame]);
            self.spots.borrow_mut()[slot.at] = Spot::Armed {
                headroom: slot.headroom,
                frame,
            };
            Ok(SlotIndex::new(slot.at as u32, 0))
        }

        fn give_back(&self, slot: Loan) {
            self.spots.borrow_mut()[slot.at] = Spot::Free;
        }

        fn unarm(&self, index: SlotIndex) -> bool {
            let index = at(index);
            let mut spots = self.spots.borrow_mut();
            let armed = matches!(spots[index], Spot::Armed { .. });
            if armed {
                spots[index] = Spot::Free;
            }
            armed
        }

        unsafe fn take(&self, index: SlotIndex, prefix: &[u8]) -> Option<&[u8]> {
            let index = at(index);
            let mut spots = self.spots.borrow_mut();
            let Spot::Armed { headroom, frame } = spots[index] else {
                return None;
            };
            if prefix.len() > headroom {
                spots[index] = Spot::Free;
                return None;
            }
            spots[index] = Spot::Busy;
            let mut bytes = self.bytes.borrow_mut();
            let start = headroom - prefix.len();
            bytes[index][start..headroom].copy_from_slice(prefix);
            let range = &bytes[index][start..headroom + frame];
            // SAFETY: the slot's bytes are not written or freed until
            // `complete`, which the caller calls after the world is done.
            Some(unsafe { core::slice::from_raw_parts(range.as_ptr(), range.len()) })
        }

        unsafe fn complete(&self, index: SlotIndex) -> bool {
            let index = at(index);
            let mut spots = self.spots.borrow_mut();
            let busy = spots[index] == Spot::Busy;
            if busy {
                spots[index] = Spot::Free;
            }
            busy
        }
    }

    /// A stack that keeps every range it is lent, done at once or held until
    /// the test says it is done; that refuses every range; or that takes no
    /// range at all.
    #[derive(Default)]
    struct Wire {
        sent: Vec<Vec<u8>>,
        hold: bool,
        held: Vec<SlotIndex>,
        done: Vec<SlotIndex>,
        refuse: bool,
        closed: bool,
    }

    impl LendStack for Wire {
        fn accepts(&mut self) -> bool {
            !self.closed
        }

        fn send(&mut self, index: SlotIndex, range: &[u8]) -> LendOutcome {
            if self.refuse {
                return LendOutcome::Refused;
            }
            self.sent.push(range.to_vec());
            if self.hold {
                self.held.push(index);
                LendOutcome::Held
            } else {
                LendOutcome::Done
            }
        }

        fn finished(&mut self, index: SlotIndex) -> LendOutcome {
            if self.done.contains(&index) {
                LendOutcome::Done
            } else {
                LendOutcome::Held
            }
        }
    }

    /// The lending driver this crate gives over a world of `stack`.
    fn lender<'c, K: LendStack>(stack: K) -> (LoopbackLinkLend, LendWorld<'c, K>) {
        let mut world = LendWorld::new(stack);
        let body = LoopbackLinkLend::init(&mut world).expect("the body's init is never refused");
        (body, world)
    }

    const STAGES: usize = 2;
    type Channel<'o> = LinkChannel<Book, 2, STAGES, 4, &'o Counting>;

    fn every_post() -> Posts {
        Posts {
            room: true,
            idle: true,
            closed: true,
        }
    }

    fn channel(counting: &Counting, slots: usize) -> Channel<'_> {
        LinkChannel::new(Book::new(slots, 16), 2, every_post(), counting)
    }

    fn streamed(frame_limit: usize) -> Opened {
        Opened {
            slot_len: 16,
            frame_limit,
            streamed: true,
        }
    }

    fn stage(number: u8) -> Stage<STAGES> {
        Stage::new(number).expect("a declared stage")
    }

    /// An encoding of `bytes`, short when the room is.
    fn bytes(message: &[u8]) -> impl FnOnce(&mut [u8]) -> Result<usize, Encoding> + '_ {
        move |room: &mut [u8]| match room.get_mut(..message.len()) {
            Some(at) => {
                at.copy_from_slice(message);
                Ok(message.len())
            }
            None => Err(Encoding::Short),
        }
    }

    #[test]
    fn a_stage_is_a_number_below_the_declared_count() {
        assert_eq!(Stage::<2>::new(1).map(Stage::number), Some(1));
        assert_eq!(Stage::<2>::new(2), None);
    }

    /// The fixture that ends explicitly: batches built, taken in strict
    /// priority of their stage with the stream's length in front, the
    /// machine's close asked and completed by the host's close, and the
    /// instance's closed record its last event; nothing is reported.
    #[test]
    fn an_instance_the_host_closes_ends_with_the_machine_s_reason() {
        let counting = Counting::default();
        let channel = channel(&counting, 4);
        let instance = channel.open(streamed(12)).expect("a place");
        let key = instance.key();
        assert_eq!(
            channel.open_batch(key, stage(1), bytes(&[0xE1])),
            TxOutcome::Ok
        );
        assert_eq!(channel.append(key, stage(1), bytes(&[1, 2])), TxOutcome::Ok);
        assert_eq!(channel.arm(key, stage(1)), TxOutcome::Ok);
        assert_eq!(
            channel.open_batch(key, stage(0), bytes(&[0xE0])),
            TxOutcome::Ok
        );
        assert_eq!(channel.arm(key, stage(0)), TxOutcome::Ok);

        let (mut body, mut world) = lender(Wire::default());
        let pumped = instance.pump(&mut body, &mut world);
        assert_eq!(pumped.taken, 2);
        assert_eq!(pumped.completed, 2);
        assert_eq!(
            world.stack().sent,
            [vec![1, 0, 0xE0], vec![3, 0, 0xE1, 1, 2]]
        );
        assert_eq!(channel.pool().free(), 4);

        assert!(!instance.close_due());
        assert_eq!(channel.ask_close(key, false), TxOutcome::Ok);
        assert_eq!(
            channel.open_batch(key, stage(0), bytes(&[0])),
            TxOutcome::StaleLink
        );
        assert!(instance.close_due());
        instance.close(CloseCause::Host);

        assert_eq!(
            channel.next_event(),
            Some((
                key,
                LinkEvent::Closed(ClosedPayload {
                    reason: CloseReason::Asked,
                    unsent: 0,
                })
            ))
        );
        assert_eq!(channel.next_event(), None);
        assert_eq!(channel.arm(key, stage(0)), TxOutcome::StaleLink);
        assert_eq!(counting.count(Report::LinkDropped), 0);
    }

    /// A link its framer's header frames writes nothing in front of a frame:
    /// a streamed instance opens whatever its frame limit, and each frame the
    /// world is handed is the batch's bytes alone.
    #[test]
    fn a_link_its_framer_s_header_frames_writes_no_prefix() {
        let counting = Counting::default();
        let channel: Channel<'_> =
            LinkChannel::framed_by_header(Book::new(4, 16), every_post(), &counting);
        let instance = channel.open(streamed(usize::MAX)).expect("a place");
        let key = instance.key();
        assert_eq!(
            channel.open_batch(key, stage(0), bytes(&[0x5a, 0xa5])),
            TxOutcome::Ok
        );
        assert_eq!(channel.append(key, stage(0), bytes(&[1, 2])), TxOutcome::Ok);
        assert_eq!(channel.arm(key, stage(0)), TxOutcome::Ok);
        let (mut body, mut world) = lender(Wire::default());
        let pumped = instance.pump(&mut body, &mut world);
        assert_eq!(pumped.taken, 1);
        assert_eq!(world.stack().sent, [vec![0x5a, 0xa5, 1, 2]]);
        instance.close(CloseCause::Host);
    }

    /// The fixture that drops: the host's value goes without its close; the
    /// instance ends all the same, what it held returned and what it armed
    /// counted unsent, marked dropped, and the drop is reported.
    #[test]
    fn an_instance_dropped_without_its_close_ends_dropped_and_is_reported() {
        let counting = Counting::default();
        let channel = channel(&counting, 4);
        let instance = channel.open(streamed(12)).expect("a place");
        let key = instance.key();
        assert_eq!(
            channel.open_batch(key, stage(0), bytes(&[7])),
            TxOutcome::Ok
        );
        assert_eq!(channel.arm(key, stage(0)), TxOutcome::Ok);
        assert_eq!(
            channel.open_batch(key, stage(1), bytes(&[8])),
            TxOutcome::Ok
        );
        drop(instance);

        assert_eq!(
            channel.next_event(),
            Some((
                key,
                LinkEvent::Closed(ClosedPayload {
                    reason: CloseReason::Dropped,
                    unsent: 1,
                })
            ))
        );
        assert_eq!(channel.pool().free(), 4);
        assert_eq!(counting.count(Report::LinkDropped), 1);
    }

    #[test]
    fn the_host_s_own_close_names_its_cause() {
        let counting = Counting::default();
        let channel = channel(&counting, 4);
        let instance = channel.open(streamed(12)).expect("a place");
        let key = instance.key();
        instance.close(CloseCause::Peer);
        assert_eq!(
            channel.next_event(),
            Some((
                key,
                LinkEvent::Closed(ClosedPayload {
                    reason: CloseReason::Peer,
                    unsent: 0,
                })
            ))
        );
    }

    #[test]
    fn a_discarding_close_returns_what_was_armed_unsent_at_once() {
        let counting = Counting::default();
        let channel = channel(&counting, 4);
        let instance = channel.open(streamed(12)).expect("a place");
        let key = instance.key();
        for number in 0..2 {
            assert_eq!(
                channel.open_batch(key, stage(number), bytes(&[number])),
                TxOutcome::Ok
            );
            assert_eq!(channel.arm(key, stage(number)), TxOutcome::Ok);
        }
        assert_eq!(channel.ask_close(key, true), TxOutcome::Ok);
        assert_eq!(channel.pool().free(), 4);
        assert!(instance.close_due());
        let (mut body, mut world) = lender(Wire::default());
        assert_eq!(
            instance.pump(&mut body, &mut world).taken,
            0,
            "nothing discarded is taken"
        );
        instance.close(CloseCause::Host);
        assert_eq!(
            channel.next_event(),
            Some((
                key,
                LinkEvent::Closed(ClosedPayload {
                    reason: CloseReason::Discarded,
                    unsent: 2,
                })
            ))
        );
    }

    #[test]
    fn the_driver_takes_each_stage_in_arming_order_the_lowest_first() {
        let counting = Counting::default();
        let channel = channel(&counting, 4);
        let instance = channel.open(streamed(12)).expect("a place");
        let key = instance.key();
        for (number, envelope) in [(1, 0xA), (1, 0xB), (0, 0xC)] {
            assert_eq!(
                channel.open_batch(key, stage(number), bytes(&[envelope])),
                TxOutcome::Ok
            );
            assert_eq!(channel.arm(key, stage(number)), TxOutcome::Ok);
        }
        let (mut body, mut world) = lender(Wire::default());
        instance.pump(&mut body, &mut world);
        let envelopes: Vec<u8> = world.stack().sent.iter().map(|frame| frame[2]).collect();
        assert_eq!(envelopes, [0xC, 0xA, 0xB]);
        instance.close(CloseCause::Host);
    }

    #[test]
    fn a_message_past_the_room_is_rolled_back_by_what_the_batch_holds() {
        let counting = Counting::default();
        let channel = channel(&counting, 4);
        let instance = channel.open(streamed(4)).expect("a place");
        let key = instance.key();
        assert_eq!(
            channel.append(key, stage(0), bytes(&[1])),
            TxOutcome::NoOpenBatch
        );
        assert_eq!(channel.arm(key, stage(0)), TxOutcome::NoOpenBatch);
        assert_eq!(
            channel.open_batch(key, stage(0), bytes(&[1, 2, 3, 4, 5])),
            TxOutcome::PastLimit
        );
        assert_eq!(channel.pool().free(), 4, "a refused open lends nothing");
        assert_eq!(
            channel.open_batch(key, stage(0), bytes(&[0xE])),
            TxOutcome::Ok
        );
        assert_eq!(
            channel.open_batch(key, stage(0), bytes(&[0xE])),
            TxOutcome::BatchOpen
        );
        assert_eq!(
            channel.append(key, stage(0), bytes(&[1, 2, 3, 4])),
            TxOutcome::PastLimit
        );
        assert_eq!(channel.append(key, stage(0), bytes(&[1, 2])), TxOutcome::Ok);
        assert_eq!(
            channel.append(key, stage(0), bytes(&[3, 4])),
            TxOutcome::SlotFull
        );
        assert_eq!(channel.append(key, stage(0), bytes(&[3])), TxOutcome::Ok);
        assert_eq!(
            channel.append(key, stage(0), |_: &mut [u8]| Err(Encoding::Refused)),
            TxOutcome::EncodeRefused
        );
        assert_eq!(channel.arm(key, stage(0)), TxOutcome::Ok);
        let (mut body, mut world) = lender(Wire::default());
        instance.pump(&mut body, &mut world);
        assert_eq!(world.stack().sent, [vec![4, 0, 0xE, 1, 2, 3]]);
        instance.close(CloseCause::Host);
    }

    #[test]
    fn the_frame_limit_only_falls() {
        let counting = Counting::default();
        let channel = channel(&counting, 4);
        let instance = channel.open(streamed(8)).expect("a place");
        let key = instance.key();
        assert_eq!(channel.lower_limit(key, 9), TxOutcome::NotLower);
        assert_eq!(channel.lower_limit(key, 0), TxOutcome::LimitShort);
        assert_eq!(channel.lower_limit(key, 8), TxOutcome::Ok);
        assert_eq!(
            channel.open_batch(key, stage(0), bytes(&[1, 2, 3])),
            TxOutcome::Ok
        );
        assert_eq!(channel.lower_limit(key, 2), TxOutcome::BatchOpen);
        assert_eq!(channel.lower_limit(key, 3), TxOutcome::Ok);
        assert_eq!(channel.lower_limit(key, 4), TxOutcome::NotLower);
        assert_eq!(
            channel.append(key, stage(0), bytes(&[4])),
            TxOutcome::PastLimit
        );
        instance.close(CloseCause::Host);
    }

    #[test]
    fn an_exhausted_pool_tells_the_instance_when_a_slot_returns() {
        let counting = Counting::default();
        let channel = channel(&counting, 1);
        let first = channel.open(streamed(8)).expect("a place");
        let second = channel.open(streamed(8)).expect("a place");
        assert_eq!(
            channel.open_batch(first.key(), stage(0), bytes(&[1])),
            TxOutcome::Ok
        );
        assert_eq!(
            channel.open_batch(second.key(), stage(0), bytes(&[2])),
            TxOutcome::PoolExhausted
        );
        assert_eq!(channel.next_event(), None);
        assert_eq!(channel.arm(first.key(), stage(0)), TxOutcome::Ok);
        let (mut body, mut world) = lender(Wire::default());
        first.pump(&mut body, &mut world);
        assert_eq!(channel.next_event(), Some((second.key(), LinkEvent::Room)));
        assert_eq!(channel.next_event(), None);
        first.close(CloseCause::Host);
        second.close(CloseCause::Host);
    }

    #[test]
    fn an_instance_is_told_it_is_idle_when_its_armed_slots_are_taken() {
        let counting = Counting::default();
        let channel = channel(&counting, 4);
        let instance = channel.open(streamed(8)).expect("a place");
        let key = instance.key();
        assert_eq!(
            channel.open_batch(key, stage(0), bytes(&[1])),
            TxOutcome::Ok
        );
        assert_eq!(channel.arm(key, stage(0)), TxOutcome::Ok);
        assert_eq!(
            channel.open_batch(key, stage(1), bytes(&[2])),
            TxOutcome::Ok
        );
        let (mut body, mut world) = lender(Wire::default());
        instance.pump(&mut body, &mut world);
        assert_eq!(channel.next_event(), Some((key, LinkEvent::Idle)));
        assert_eq!(channel.next_event(), None);
        instance.close(CloseCause::Host);
    }

    #[test]
    fn a_held_frame_keeps_its_slot_until_the_world_is_done() {
        let counting = Counting::default();
        let channel = channel(&counting, 4);
        let instance = channel.open(streamed(8)).expect("a place");
        let key = instance.key();
        assert_eq!(
            channel.open_batch(key, stage(0), bytes(&[1])),
            TxOutcome::Ok
        );
        assert_eq!(channel.arm(key, stage(0)), TxOutcome::Ok);
        let (mut body, mut world) = lender(Wire {
            hold: true,
            ..Wire::default()
        });
        let pumped = instance.pump(&mut body, &mut world);
        assert_eq!((pumped.taken, pumped.completed), (1, 0));
        assert_eq!(channel.pool().free(), 3);
        let wire = world.stack_mut();
        wire.done = core::mem::take(&mut wire.held);
        assert_eq!(instance.pump(&mut body, &mut world).completed, 1);
        assert_eq!(channel.pool().free(), 4);
        instance.close(CloseCause::Host);
    }

    #[test]
    fn a_frame_the_world_refuses_returns_its_slot() {
        let counting = Counting::default();
        let channel = channel(&counting, 4);
        let instance = channel.open(streamed(8)).expect("a place");
        let key = instance.key();
        assert_eq!(
            channel.open_batch(key, stage(0), bytes(&[1])),
            TxOutcome::Ok
        );
        assert_eq!(channel.arm(key, stage(0)), TxOutcome::Ok);
        let (mut body, mut world) = lender(Wire {
            refuse: true,
            ..Wire::default()
        });
        assert_eq!(instance.pump(&mut body, &mut world).refused, 1);
        assert_eq!(channel.pool().free(), 4);
        instance.close(CloseCause::Host);
    }

    /// The world answers `held` for both ranges and is done with the newer
    /// first: the body asks about the oldest range alone, so nothing returns
    /// until the world is done with it, and then both do, oldest first.
    #[test]
    fn held_ranges_return_to_the_pool_oldest_first() {
        let counting = Counting::default();
        let channel = channel(&counting, 4);
        let instance = channel.open(streamed(8)).expect("a place");
        let key = instance.key();
        for number in 0..2 {
            assert_eq!(
                channel.open_batch(key, stage(number), bytes(&[number])),
                TxOutcome::Ok
            );
            assert_eq!(channel.arm(key, stage(number)), TxOutcome::Ok);
        }
        let (mut body, mut world) = lender(Wire {
            hold: true,
            ..Wire::default()
        });
        assert_eq!(instance.pump(&mut body, &mut world).taken, 2);
        let (older, newer) = (world.stack().held[0], world.stack().held[1]);
        world.stack_mut().done.push(newer);
        assert_eq!(
            instance.pump(&mut body, &mut world).completed,
            0,
            "the newer range waits behind the older one"
        );
        assert_eq!(channel.pool().free(), 2);
        world.stack_mut().done.push(older);
        assert_eq!(instance.pump(&mut body, &mut world).completed, 2);
        assert_eq!(channel.pool().free(), 4);
        instance.close(CloseCause::Host);
    }

    /// A stack that takes no range now is handed none: the armed slot stays
    /// armed, and is taken once the stack takes one.
    #[test]
    fn a_stack_that_takes_no_range_leaves_what_is_armed_armed() {
        let counting = Counting::default();
        let channel = channel(&counting, 4);
        let instance = channel.open(streamed(8)).expect("a place");
        let key = instance.key();
        assert_eq!(
            channel.open_batch(key, stage(0), bytes(&[1])),
            TxOutcome::Ok
        );
        assert_eq!(channel.arm(key, stage(0)), TxOutcome::Ok);
        let (mut body, mut world) = lender(Wire {
            closed: true,
            ..Wire::default()
        });
        assert_eq!(instance.pump(&mut body, &mut world), Pumped::default());
        assert_eq!(channel.pool().free(), 3, "the armed slot waits");
        world.stack_mut().closed = false;
        assert_eq!(instance.pump(&mut body, &mut world).taken, 1);
        assert_eq!(channel.pool().free(), 4);
        instance.close(CloseCause::Host);
    }

    /// The body holds at most its ring: with four ranges held, another
    /// instance's armed slot waits until the oldest range returns.
    #[test]
    fn a_full_ring_takes_nothing_more_until_a_range_returns() {
        let counting = Counting::default();
        let channel = channel(&counting, 6);
        let first = channel.open(streamed(8)).expect("a place");
        let second = channel.open(streamed(8)).expect("a place");
        for number in 0..4 {
            let at = stage(number % 2);
            assert_eq!(
                channel.open_batch(first.key(), at, bytes(&[number])),
                TxOutcome::Ok
            );
            assert_eq!(channel.arm(first.key(), at), TxOutcome::Ok);
        }
        assert_eq!(
            channel.open_batch(second.key(), stage(0), bytes(&[9])),
            TxOutcome::Ok
        );
        assert_eq!(channel.arm(second.key(), stage(0)), TxOutcome::Ok);
        let (mut body, mut world) = lender(Wire {
            hold: true,
            ..Wire::default()
        });
        assert_eq!(first.pump(&mut body, &mut world).taken, 4);
        assert_eq!(
            second.pump(&mut body, &mut world).taken,
            0,
            "the ring is full"
        );
        assert_eq!(channel.pool().free(), 1);
        let oldest = world.stack().held[0];
        world.stack_mut().done.push(oldest);
        let pumped = second.pump(&mut body, &mut world);
        assert_eq!((pumped.completed, pumped.taken), (1, 1));
        assert_eq!(world.stack().sent.last(), Some(&vec![1, 0, 9]));
        first.close(CloseCause::Host);
        second.close(CloseCause::Host);
    }

    /// A body that names to the world another range than the one it was
    /// lent, and returns that one.
    struct Astray;

    impl<W: LinkLendWorld> LinkLend<W> for Astray {
        fn init(_world: &mut W) -> Result<Self, InitOutcome> {
            Ok(Self)
        }

        fn ready(&mut self, world: &mut W) -> bool {
            world.accepts()
        }

        fn holds(&mut self, _world: &mut W) -> bool {
            false
        }

        fn take(&mut self, world: &mut W, slot: u32, generation: u64, length: u32) -> LendOutcome {
            let other = slot ^ 1;
            let outcome = world.transmit(other, generation, length);
            world.tx_complete(other, generation);
            outcome
        }

        fn complete(&mut self, _world: &mut W) -> LendCompletionPayload {
            LendCompletionPayload {
                outcome: LendOutcome::Held,
                slot: 0,
                generation: 0,
            }
        }
    }

    /// The world hands the stack only the range the pump lent, and returns
    /// only a slot the stack said it is done with: a body that names another
    /// range sends nothing, and the range the stack holds stays out of the
    /// pool.
    #[test]
    fn a_range_the_body_was_not_lent_is_neither_sent_nor_returned() {
        let counting = Counting::default();
        let channel = channel(&counting, 4);
        let instance = channel.open(streamed(8)).expect("a place");
        let key = instance.key();
        assert_eq!(
            channel.open_batch(key, stage(0), bytes(&[1])),
            TxOutcome::Ok
        );
        assert_eq!(channel.arm(key, stage(0)), TxOutcome::Ok);
        let (mut body, mut world) = lender(Wire {
            hold: true,
            ..Wire::default()
        });
        assert_eq!(instance.pump(&mut body, &mut world).taken, 1);
        assert_eq!(
            channel.open_batch(key, stage(0), bytes(&[2])),
            TxOutcome::Ok
        );
        assert_eq!(channel.arm(key, stage(0)), TxOutcome::Ok);
        let mut astray = Astray::init(&mut world).expect("ready");
        let pumped = instance.pump(&mut astray, &mut world);
        assert_eq!((pumped.taken, pumped.refused), (1, 1));
        assert_eq!(world.stack().sent.len(), 1, "nothing more was sent");
        assert_eq!(
            channel.pool().free(),
            2,
            "the range the stack holds is still out of the pool"
        );
        instance.close(CloseCause::Host);
    }

    #[test]
    fn an_instance_is_opened_only_within_the_pool_and_its_prefix() {
        let counting = Counting::default();
        let channel = channel(&counting, 4);
        assert!(channel
            .open(Opened {
                slot_len: 17,
                ..streamed(8)
            })
            .is_none());
        assert!(channel.open(streamed(0)).is_none());
        assert!(
            channel.open(streamed(1 << 16)).is_none(),
            "a two-byte prefix"
        );
        let datagram = channel
            .open(Opened {
                streamed: false,
                ..streamed(1 << 16)
            })
            .expect("a datagram writes no prefix");
        let short = channel
            .open(Opened {
                slot_len: 2,
                ..streamed(8)
            })
            .expect("a place");
        assert_eq!(
            channel.open_batch(short.key(), stage(0), bytes(&[1])),
            TxOutcome::SlotShort
        );
        assert!(channel.open(streamed(8)).is_none(), "two places, both held");
        datagram.close(CloseCause::Host);
        short.close(CloseCause::Host);
    }
}
