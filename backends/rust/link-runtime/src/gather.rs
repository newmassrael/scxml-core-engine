// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! Frames gathered in the slots of a link's receive pool (docs/adr/0111, D2
//! and D4, amendment of 2026-12-08).
//!
//! A link with an `<sce:rx-pool>` receives each frame into a slot of the pool
//! and lends the slot to the frame's delivery, so an event the frame raises
//! reads it where the world wrote it. Three parties meet here:
//!
//! * the world below the link, which writes the bytes it is asked for into the
//!   room it is handed ([`LinkFill`]), where [`crate::Link::rx`] hands out a
//!   piece of its own;
//! * the pool, by the operations a generated link supplies over its rx-pool's
//!   lending form ([`RxLend`]): a slot armed, its room, the slot lent once its
//!   frame is whole, and the delivery's hold released;
//! * the instance's reader ([`Gather`]), which holds what one instance keeps
//!   between two pumps: the slot a frame of its stream is partly read into, and
//!   whether its last pump found no free slot.
//!
//! A stream is asked for what its reader asks for ([`Deframe::ask`]): the rest
//! of a header, then the rest of the frame the header states. So no fill passes
//! a frame's end, a frame is whole in one slot, and the bytes not asked for stay
//! with the world, which is where they wait while the pool has no free slot.
//! Datagrams are asked for one at a time, each whole.
//!
//! The delivery holds its frame's slot once, from the frame's last byte to the
//! return of the call it is handed to. An event that outlives the call takes a
//! hold of its own, and the slot returns to the pool at the release that leaves
//! none.

use sce_portable_bytes::SlotIndex;

use crate::generated::link_tx::{LinkTx, LinkTxWorld};
use crate::stream::{Ask, Deframe, Framed, HeaderLength};
use crate::Driver;

/// The receive side of a world that writes where it is told (docs/adr/0111,
/// amendment of 2026-12-08), beside [`crate::Link`] until a seam `link_rx`
/// declares both: what a link pumped over its receive pool asks its world.
pub trait LinkFill {
    /// Write what is pending at the front of `room`, and answer how many
    /// bytes were taken off the wire; `None` when nothing is pending. Never
    /// waits.
    ///
    /// Of a stream they are its next bytes, at least one and no more than the
    /// room holds: what the room has no place for stays with the world. Of
    /// datagrams they are the next one, whole: one longer than the room is
    /// answered by its own length, the room holding its front, and the rest of
    /// it is gone.
    fn fill(&mut self, room: &mut [u8]) -> Option<usize>;
}

/// The receive side of the driver is its world's.
impl<T: LinkTx<W>, W: LinkTxWorld + LinkFill> LinkFill for Driver<T, W> {
    fn fill(&mut self, room: &mut [u8]) -> Option<usize> {
        self.world_mut().fill(room)
    }
}

/// A link's receive pool, as its instances gather frames into it
/// (docs/adr/0111, D4): a slot armed for a frame, its room, lent to the
/// frame's delivery once the frame is whole and named by its index from then
/// on, and returned at the release that leaves no hold.
///
/// A generated link implements it over the pool of its `<sce:rx-pool>`.
pub trait RxLend {
    /// A slot armed for a frame, which the instance alone holds.
    type Armed;

    /// Arm a free slot at the pool's slot length; `None` when every slot the
    /// pool counts is out.
    fn arm(&self) -> Option<Self::Armed>;

    /// The room of an armed slot, which the world writes the frame into.
    fn room<'s>(&'s self, slot: &'s mut Self::Armed) -> &'s mut [u8];

    /// The frame is whole: lend the slot to its delivery, which holds it once.
    /// Answers the index the frame's events carry and the slot's bytes, the
    /// frame at their front; `None` for a slot the pool does not hold armed.
    ///
    /// # Safety
    /// The caller reads the bytes only until it releases the delivery's hold
    /// ([`Self::release`]).
    unsafe fn lend(&self, slot: Self::Armed) -> Option<(SlotIndex, &[u8])>;

    /// Return an armed slot that holds no frame to the pool.
    fn give_back(&self, slot: Self::Armed);

    /// Release one hold of a lent slot: the last returns it to the pool.
    fn release(&self, index: SlotIndex) -> bool;
}

/// What the reading of a stream over a pool hands on; `J` is the framer's
/// refusal of a header.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Gathered<'f, J> {
    /// A whole frame, in the slot `index` names, which the call holds.
    Frame {
        /// The slot the frame is in.
        index: SlotIndex,
        /// The frame.
        frame: &'f [u8],
    },
    /// A frame whose header states `length` bytes, past a slot of the pool:
    /// its header. Its bytes are read past and not kept.
    Oversize {
        /// The frame's header.
        header: &'f [u8],
        /// The length the header states.
        length: usize,
    },
    /// A header the framer's judgment refused: the stream has no boundary to
    /// read on from.
    Refused {
        /// The refused header.
        header: &'f [u8],
        /// The judgment's refusal of it.
        refused: J,
    },
    /// A header that states a frame shorter than itself, of which the
    /// judgment was not asked: the stream has no boundary to read on from.
    Lost {
        /// The header; empty where a slot cannot hold a header.
        header: &'f [u8],
    },
}

/// What the reading of datagrams over a pool hands on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Datagram<'f> {
    /// A whole datagram, in the slot `index` names, which the call holds.
    Frame {
        /// The slot the datagram is in.
        index: SlotIndex,
        /// The datagram.
        frame: &'f [u8],
    },
    /// A datagram of `length` bytes, longer than a slot of the pool: nothing
    /// of it is handed on.
    Oversize {
        /// The datagram's length.
        length: usize,
    },
}

/// What one instance's receive path over a pool keeps between two pumps: the
/// slot a frame of its stream is partly read into, and whether its last pump
/// found no free slot. `A` is the pool's armed slot ([`RxLend::Armed`]).
#[derive(Debug)]
pub struct Gather<A> {
    slot: Option<A>,
    starved: bool,
}

impl<A> Default for Gather<A> {
    fn default() -> Self {
        Self::new()
    }
}

/// How the reading into one slot ended.
enum Ended {
    /// A frame is whole in the slot: its length.
    Frame(usize),
    /// The world has nothing more pending.
    Idle,
    /// The stream is lost.
    Lost,
}

impl<A> Gather<A> {
    /// An instance that holds no slot.
    pub const fn new() -> Self {
        Self {
            slot: None,
            starved: false,
        }
    }

    /// The last pump stopped because the pool had no free slot: what it did
    /// not read is still with the world, and the next pump arms again.
    pub const fn is_starved(&self) -> bool {
        self.starved
    }

    /// The instance holds a slot of the pool between two pumps: a frame of its
    /// stream is partly read.
    pub const fn holds_a_slot(&self) -> bool {
        self.slot.is_some()
    }

    /// Read what the stream `world` holds, each frame into a slot of `pool`
    /// (docs/adr/0111, amendment of 2026-12-08). The world is asked for what
    /// `deframe` asks for and writes it in the slot, and each whole frame is
    /// handed to `each` in the slot it was read into, with the slot's index.
    /// A frame whose header states a length past the slot is read past and
    /// handed on as oversize. `judge` judges each header once it is whole
    /// and states a frame, and once only: a header it refuses is handed on
    /// with its refusal ([`Gathered::Refused`]), and loses the stream, as a
    /// header that states a frame shorter than itself, or one a slot cannot
    /// hold, does ([`Gathered::Lost`]).
    ///
    /// The reading stops when the world has nothing more pending, the slot
    /// kept while it holds a part of a frame and returned otherwise; when the
    /// stream is lost; and when the pool has no free slot, which
    /// [`Self::is_starved`] answers.
    pub fn stream<P, W, H, J, E>(
        &mut self,
        deframe: &mut Deframe,
        length: &HeaderLength,
        pool: &P,
        world: &mut W,
        mut judge: H,
        mut each: E,
    ) where
        P: RxLend<Armed = A>,
        W: LinkFill + ?Sized,
        H: FnMut(&[u8]) -> Result<(), J>,
        E: FnMut(Gathered<'_, J>),
    {
        self.starved = false;
        while !deframe.is_lost() {
            let Some(mut slot) = self.slot.take().or_else(|| pool.arm()) else {
                self.starved = true;
                return;
            };
            let ended = read(
                deframe,
                length,
                pool.room(&mut slot),
                world,
                &mut judge,
                &mut each,
            );
            match ended {
                Ended::Frame(whole) => deliver(pool, slot, whole, |index, frame| {
                    each(Gathered::Frame { index, frame })
                }),
                Ended::Idle if deframe.held() > 0 => {
                    self.slot = Some(slot);
                    return;
                }
                Ended::Idle | Ended::Lost => {
                    pool.give_back(slot);
                    return;
                }
            }
        }
    }

    /// Read the datagrams `world` holds, each into a slot of `pool`, and hand
    /// each to `each` in the slot it was read into, with the slot's index. A
    /// datagram longer than a slot is handed on as oversize, by its length.
    ///
    /// The reading stops when the world has nothing more pending, the slot
    /// returned; and when the pool has no free slot, which
    /// [`Self::is_starved`] answers.
    pub fn datagrams<P, W, E>(&mut self, pool: &P, world: &mut W, mut each: E)
    where
        P: RxLend<Armed = A>,
        W: LinkFill + ?Sized,
        E: FnMut(Datagram<'_>),
    {
        self.starved = false;
        loop {
            let Some(mut slot) = self.slot.take().or_else(|| pool.arm()) else {
                self.starved = true;
                return;
            };
            let room = pool.room(&mut slot);
            let most = room.len();
            match world.fill(room) {
                None => {
                    pool.give_back(slot);
                    return;
                }
                Some(length) if length > most => {
                    each(Datagram::Oversize { length });
                    self.slot = Some(slot);
                }
                Some(length) => deliver(pool, slot, length, |index, frame| {
                    each(Datagram::Frame { index, frame })
                }),
            }
        }
    }

    /// The instance receives no more: a slot it holds for a frame partly read
    /// returns to the pool. It is pumped no more after this.
    pub fn close<P>(&mut self, pool: &P)
    where
        P: RxLend<Armed = A>,
    {
        if let Some(slot) = self.slot.take() {
            pool.give_back(slot);
        }
        self.starved = false;
    }
}

/// Read into `room`, an armed slot's, until a frame is whole in it, the world
/// has nothing more pending, or the stream is lost. An oversize frame is
/// handed to `each` and read past through the room, which holds nothing of a
/// frame meanwhile.
fn read<W, H, J, E>(
    deframe: &mut Deframe,
    length: &HeaderLength,
    room: &mut [u8],
    world: &mut W,
    judge: &mut H,
    each: &mut E,
) -> Ended
where
    W: LinkFill + ?Sized,
    H: FnMut(&[u8]) -> Result<(), J>,
    E: FnMut(Gathered<'_, J>),
{
    if length.header == 0 || room.len() < length.header {
        // No header fits the slot, so no boundary is ever read.
        deframe.lose();
        each(Gathered::Lost { header: &[] });
        return Ended::Lost;
    }
    loop {
        match deframe.ask(length) {
            Ask::Skip(len) => {
                let most = len.min(room.len());
                match world.fill(&mut room[..most]) {
                    Some(n) if n > 0 => deframe.skipped(n.min(most)),
                    _ => return Ended::Idle,
                }
            }
            Ask::Store { at, len } => {
                let n = match world.fill(&mut room[at..at + len]) {
                    Some(n) if n > 0 => n.min(len),
                    _ => return Ended::Idle,
                };
                match deframe.stored(length, room, n, &mut *judge) {
                    None => {}
                    Some(Framed::Frame(frame)) => return Ended::Frame(frame.len()),
                    Some(Framed::Oversize {
                        header,
                        length: stated,
                    }) => each(Gathered::Oversize {
                        header,
                        length: stated,
                    }),
                    Some(Framed::Refused { header, refused }) => {
                        each(Gathered::Refused { header, refused });
                        return Ended::Lost;
                    }
                    Some(Framed::Lost { header }) => {
                        each(Gathered::Lost { header });
                        return Ended::Lost;
                    }
                }
            }
        }
    }
}

/// Lend `slot`, whose first `whole` bytes are a frame, to its delivery: hand
/// `hand` the slot's index and the frame, and release the delivery's hold when
/// it returns. A slot the pool does not lend raises nothing.
fn deliver<P, F>(pool: &P, slot: P::Armed, whole: usize, hand: F)
where
    P: RxLend,
    F: FnOnce(SlotIndex, &[u8]),
{
    // SAFETY: the delivery holds the slot from this lend to the release
    // below, and the bytes are read between the two only.
    let Some((index, bytes)) = (unsafe { pool.lend(slot) }) else {
        return;
    };
    hand(index, bytes.get(..whole).unwrap_or(bytes));
    pool.release(index);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stream::Counts;
    use alloc::collections::VecDeque;
    use alloc::vec::Vec;
    use core::cell::{Cell, RefCell};

    /// The consumer's header: eight bytes, the payload's length a big-endian
    /// `u32` at byte 4, counting what follows.
    const HEADER: HeaderLength = HeaderLength {
        header: 8,
        offset: 4,
        width: 4,
        big_endian: true,
        counts: Counts::Following,
    };

    /// A frame of the consumer's protocol: version, its inverse, the type,
    /// the payload's length, the payload.
    fn frame(kind: u16, payload: &[u8]) -> Vec<u8> {
        let mut bytes = alloc::vec![0x5a, 0xa5];
        bytes.extend_from_slice(&kind.to_be_bytes());
        bytes.extend_from_slice(&(payload.len() as u32).to_be_bytes());
        bytes.extend_from_slice(payload);
        bytes
    }

    /// Where a slot of the [`Shelf`] is.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum Spot {
        Free,
        Armed,
        Lent(u32),
    }

    /// A slot the shelf armed: its place and its room.
    struct Loan {
        at: usize,
        room: Vec<u8>,
    }

    /// A receive pool of slots `len` long, its book open to the tests.
    struct Shelf {
        len: usize,
        spots: RefCell<Vec<Spot>>,
        generations: RefCell<Vec<u64>>,
        bytes: RefCell<Vec<Vec<u8>>>,
        /// The next lend is refused, and its slot returned.
        refuse: Cell<bool>,
    }

    impl Shelf {
        fn new(count: usize, len: usize) -> Self {
            Self {
                len,
                spots: RefCell::new(alloc::vec![Spot::Free; count]),
                generations: RefCell::new(alloc::vec![0; count]),
                bytes: RefCell::new(alloc::vec![alloc::vec![0; len]; count]),
                refuse: Cell::new(false),
            }
        }

        fn free(&self) -> usize {
            self.spots
                .borrow()
                .iter()
                .filter(|spot| **spot == Spot::Free)
                .count()
        }

        fn spot(&self, at: usize) -> Spot {
            self.spots.borrow()[at]
        }

        /// The slot `index` names, when it is lent at the index's generation.
        fn named(&self, index: SlotIndex) -> Option<usize> {
            let at = index.slot as usize;
            let lent = matches!(self.spots.borrow().get(at), Some(Spot::Lent(_)));
            (lent && self.generations.borrow()[at] == index.generation).then_some(at)
        }

        /// One more hold of a lent slot: an event the frame raised outlives
        /// the delivery.
        fn hold(&self, index: SlotIndex) -> bool {
            let Some(at) = self.named(index) else {
                return false;
            };
            let mut spots = self.spots.borrow_mut();
            if let Spot::Lent(holds) = spots[at] {
                spots[at] = Spot::Lent(holds + 1);
            }
            true
        }

        fn end(&self, at: usize) {
            self.spots.borrow_mut()[at] = Spot::Free;
            self.generations.borrow_mut()[at] += 1;
        }
    }

    impl RxLend for Shelf {
        type Armed = Loan;

        fn arm(&self) -> Option<Loan> {
            let mut spots = self.spots.borrow_mut();
            let at = spots.iter().position(|spot| *spot == Spot::Free)?;
            spots[at] = Spot::Armed;
            Some(Loan {
                at,
                room: alloc::vec![0; self.len],
            })
        }

        fn room<'s>(&'s self, slot: &'s mut Loan) -> &'s mut [u8] {
            &mut slot.room
        }

        unsafe fn lend(&self, slot: Loan) -> Option<(SlotIndex, &[u8])> {
            if self.refuse.replace(false) {
                self.end(slot.at);
                return None;
            }
            let mut bytes = self.bytes.borrow_mut();
            bytes[slot.at].copy_from_slice(&slot.room);
            self.spots.borrow_mut()[slot.at] = Spot::Lent(1);
            let index = SlotIndex::new(slot.at as u32, self.generations.borrow()[slot.at]);
            let lent = &bytes[slot.at];
            // SAFETY: the slot's bytes are neither written nor freed while it
            // is lent, and the caller reads them only until its release.
            Some((index, unsafe {
                core::slice::from_raw_parts(lent.as_ptr(), lent.len())
            }))
        }

        fn give_back(&self, slot: Loan) {
            self.end(slot.at);
        }

        fn release(&self, index: SlotIndex) -> bool {
            let Some(at) = self.named(index) else {
                return false;
            };
            let holds = match self.spot(at) {
                Spot::Lent(holds) => holds,
                _ => return false,
            };
            if holds == 1 {
                self.end(at);
            } else {
                self.spots.borrow_mut()[at] = Spot::Lent(holds - 1);
            }
            true
        }
    }

    /// A stream that writes its bytes where it is told, no more than `most`
    /// at a time, and keeps what each fill asked it for.
    struct Wire {
        bytes: Vec<u8>,
        at: usize,
        most: usize,
        asked: Vec<usize>,
    }

    impl Wire {
        fn of(frames: &[&[u8]]) -> Self {
            Self {
                bytes: frames.concat(),
                at: 0,
                most: usize::MAX,
                asked: Vec::new(),
            }
        }
    }

    impl LinkFill for Wire {
        fn fill(&mut self, room: &mut [u8]) -> Option<usize> {
            self.asked.push(room.len());
            let n = room.len().min(self.most).min(self.bytes.len() - self.at);
            if n == 0 {
                return None;
            }
            room[..n].copy_from_slice(&self.bytes[self.at..self.at + n]);
            self.at += n;
            Some(n)
        }
    }

    /// Datagrams, each written whole where it is told, or its front where it
    /// is longer than the room.
    #[derive(Default)]
    struct Post {
        pending: VecDeque<Vec<u8>>,
    }

    impl LinkFill for Post {
        fn fill(&mut self, room: &mut [u8]) -> Option<usize> {
            let datagram = self.pending.pop_front()?;
            let n = datagram.len().min(room.len());
            room[..n].copy_from_slice(&datagram[..n]);
            Some(datagram.len())
        }
    }

    #[derive(Debug, PartialEq, Eq)]
    enum Seen {
        Frame(u32, Vec<u8>),
        Oversize(usize),
        Refused(usize, u8),
        Lost(usize),
    }

    /// The framer's judgment of a header: every type but 9, which it refuses
    /// by its type.
    fn judge(head: &[u8]) -> Result<(), u8> {
        if head[3] == 9 {
            Err(head[3])
        } else {
            Ok(())
        }
    }

    /// One pump of `gather` over `shelf` and `wire`, every header accepted
    /// but those of type 9, each frame held once more where `keep` says so:
    /// what was handed on.
    fn pump(
        gather: &mut Gather<Loan>,
        deframe: &mut Deframe,
        shelf: &Shelf,
        wire: &mut Wire,
        keep: bool,
    ) -> Vec<Seen> {
        let mut seen = Vec::new();
        gather.stream(deframe, &HEADER, shelf, wire, judge, |gathered| {
            seen.push(match gathered {
                Gathered::Frame { index, frame } => {
                    assert_eq!(
                        shelf.spot(index.slot as usize),
                        Spot::Lent(1),
                        "the delivery holds the slot its frame is in"
                    );
                    if keep {
                        assert!(shelf.hold(index));
                    }
                    Seen::Frame(index.slot, frame.to_vec())
                }
                Gathered::Oversize { length, .. } => Seen::Oversize(length),
                Gathered::Refused { header, refused } => Seen::Refused(header.len(), refused),
                Gathered::Lost { header } => Seen::Lost(header.len()),
            })
        });
        seen
    }

    /// Each frame is read into a slot of its own and handed on whole, the
    /// world asked for a header and then for the payload it states and for
    /// nothing past it; a delivery nothing outlives returns its slot.
    #[test]
    fn a_stream_s_frames_are_each_gathered_whole_in_a_slot() {
        let a = frame(1, &[]);
        let b = frame(2, &[1, 2, 3]);
        let shelf = Shelf::new(2, 64);
        let mut wire = Wire::of(&[&a, &b]);
        let mut gather = Gather::new();
        let mut deframe = Deframe::new();
        let seen = pump(&mut gather, &mut deframe, &shelf, &mut wire, false);
        assert_eq!(
            seen,
            alloc::vec![Seen::Frame(0, a), Seen::Frame(0, b)],
            "the slot the first delivery returned is the second frame's"
        );
        assert_eq!(
            wire.asked,
            alloc::vec![8, 8, 3, 8],
            "a header, a header and its payload, and a header that is not there"
        );
        assert_eq!(shelf.free(), 2, "an idle instance holds no slot");
        assert!(!gather.holds_a_slot());
        assert!(!gather.is_starved());
    }

    /// A frame an event holds past its delivery keeps its slot, and a pump
    /// that finds no free slot stops with the rest of the stream unread,
    /// which the next pump reads once a slot has returned.
    #[test]
    fn a_pump_with_no_free_slot_leaves_the_stream_with_the_world() {
        let a = frame(2, &[1]);
        let b = frame(2, &[2, 3]);
        let shelf = Shelf::new(1, 64);
        let mut wire = Wire::of(&[&a, &b]);
        let mut gather = Gather::new();
        let mut deframe = Deframe::new();
        let seen = pump(&mut gather, &mut deframe, &shelf, &mut wire, true);
        assert_eq!(seen, alloc::vec![Seen::Frame(0, a.clone())]);
        assert!(gather.is_starved());
        assert_eq!(
            wire.at,
            a.len(),
            "nothing of the second frame was asked for"
        );
        assert_eq!(shelf.spot(0), Spot::Lent(1), "the event's hold");

        let again = pump(&mut gather, &mut deframe, &shelf, &mut wire, true);
        assert!(again.is_empty(), "the pool is still out");
        assert!(gather.is_starved());
        assert_eq!(wire.at, a.len());

        assert!(shelf.release(SlotIndex::new(0, 0)), "the event's step ends");
        let then = pump(&mut gather, &mut deframe, &shelf, &mut wire, false);
        assert_eq!(then, alloc::vec![Seen::Frame(0, b)]);
        assert!(!gather.is_starved());
        assert_eq!(shelf.free(), 1);
    }

    /// A frame the world holds a part of keeps its slot until the pump that
    /// reads the rest, in pieces of whatever length the world gives.
    #[test]
    fn a_frame_partly_read_keeps_its_slot_between_pumps() {
        let one = frame(2, &[1, 2, 3, 4, 5, 6]);
        let shelf = Shelf::new(2, 64);
        let mut wire = Wire::of(&[&one[..10]]);
        wire.most = 3;
        let mut gather = Gather::new();
        let mut deframe = Deframe::new();
        let seen = pump(&mut gather, &mut deframe, &shelf, &mut wire, false);
        assert!(
            seen.is_empty(),
            "nothing is handed on before the frame is whole"
        );
        assert!(gather.holds_a_slot());
        assert_eq!(shelf.spot(0), Spot::Armed);
        assert_eq!(deframe.held(), 10);
        assert!(!gather.is_starved());

        wire.bytes.extend_from_slice(&one[10..]);
        let seen = pump(&mut gather, &mut deframe, &shelf, &mut wire, false);
        assert_eq!(seen, alloc::vec![Seen::Frame(0, one)]);
        assert!(!gather.holds_a_slot());
        assert_eq!(shelf.free(), 2);
    }

    /// A frame whose header states a length past the slot is handed on as
    /// oversize and read past through the slot, and the frames after it are
    /// read as any other.
    #[test]
    fn an_oversize_frame_is_read_past_and_the_stream_goes_on() {
        let big = frame(2, &[0x77; 40]);
        let after = frame(2, &[9, 9]);
        let shelf = Shelf::new(1, 16);
        let mut wire = Wire::of(&[&big, &after]);
        wire.most = 7;
        let mut gather = Gather::new();
        let mut deframe = Deframe::new();
        let seen = pump(&mut gather, &mut deframe, &shelf, &mut wire, false);
        assert_eq!(seen, alloc::vec![Seen::Oversize(48), Seen::Frame(0, after)]);
        assert!(!deframe.is_lost(), "an oversize frame keeps the boundary");
        assert_eq!(wire.at, wire.bytes.len());
        assert_eq!(shelf.free(), 1);
    }

    /// A header the framer refuses loses the stream, handed on with the
    /// judgment's refusal: the slot returns, and nothing more is asked of the
    /// world.
    #[test]
    fn a_refused_header_loses_the_stream_and_returns_the_slot() {
        let bad = frame(9, &[1]);
        let good = frame(2, &[2]);
        let shelf = Shelf::new(1, 64);
        let mut wire = Wire::of(&[&bad, &good]);
        let mut gather = Gather::new();
        let mut deframe = Deframe::new();
        let seen = pump(&mut gather, &mut deframe, &shelf, &mut wire, false);
        assert_eq!(seen, alloc::vec![Seen::Refused(8, 9)]);
        assert!(deframe.is_lost());
        assert_eq!(shelf.free(), 1);
        assert_eq!(wire.at, 8, "only the header was read");

        let asked = wire.asked.len();
        let again = pump(&mut gather, &mut deframe, &shelf, &mut wire, false);
        assert!(again.is_empty());
        assert_eq!(
            wire.asked.len(),
            asked,
            "a lost stream is asked for nothing"
        );
        assert!(!gather.is_starved());
    }

    /// The judgment is asked once of each header, whether the world writes it
    /// in one fill or in several, and a header it refuses is handed on with
    /// the refusal: what lost the stream is known with no second judgment.
    /// Red if the reader judges a header again, or hands on a refusal that is
    /// not the judgment's.
    #[test]
    fn each_header_is_judged_once_and_its_refusal_handed_on() {
        let good = frame(2, &[1, 2]);
        let bad = frame(9, &[3]);
        let shelf = Shelf::new(1, 64);
        let mut wire = Wire::of(&[&good, &bad]);
        wire.most = 3;
        let mut gather = Gather::new();
        let mut deframe = Deframe::new();
        let judged = Cell::new(0);
        let mut seen = Vec::new();
        gather.stream(
            &mut deframe,
            &HEADER,
            &shelf,
            &mut wire,
            |head| {
                judged.set(judged.get() + 1);
                judge(head)
            },
            |gathered| {
                seen.push(match gathered {
                    Gathered::Frame { index, frame } => Seen::Frame(index.slot, frame.to_vec()),
                    Gathered::Oversize { length, .. } => Seen::Oversize(length),
                    Gathered::Refused { header, refused } => Seen::Refused(header.len(), refused),
                    Gathered::Lost { header } => Seen::Lost(header.len()),
                })
            },
        );
        assert_eq!(judged.get(), 2, "one judgment of each of the two headers");
        assert_eq!(seen, alloc::vec![Seen::Frame(0, good), Seen::Refused(8, 9)]);
        assert!(deframe.is_lost());
        assert_eq!(shelf.free(), 1);
    }

    /// A pool whose slots cannot hold a header reads no boundary: the stream
    /// is lost before the world is asked for a byte.
    #[test]
    fn a_pool_whose_slots_hold_no_header_loses_the_stream() {
        let one = frame(2, &[1]);
        let shelf = Shelf::new(1, 4);
        let mut wire = Wire::of(&[&one]);
        let mut gather = Gather::new();
        let mut deframe = Deframe::new();
        let seen = pump(&mut gather, &mut deframe, &shelf, &mut wire, false);
        assert_eq!(seen, alloc::vec![Seen::Lost(0)]);
        assert!(deframe.is_lost());
        assert!(wire.asked.is_empty());
        assert_eq!(shelf.free(), 1);
    }

    /// A slot the pool does not lend raises no frame, and the frames after it
    /// are read as any other.
    #[test]
    fn a_slot_the_pool_does_not_lend_raises_no_frame() {
        let a = frame(2, &[1]);
        let b = frame(2, &[2]);
        let shelf = Shelf::new(1, 64);
        shelf.refuse.set(true);
        let mut wire = Wire::of(&[&a, &b]);
        let mut gather = Gather::new();
        let mut deframe = Deframe::new();
        let seen = pump(&mut gather, &mut deframe, &shelf, &mut wire, false);
        assert_eq!(seen, alloc::vec![Seen::Frame(0, b)]);
        assert_eq!(shelf.free(), 1);
    }

    /// An instance that ends while a frame is partly read returns the slot it
    /// holds.
    #[test]
    fn an_instance_closed_with_a_frame_partly_read_returns_its_slot() {
        let one = frame(2, &[1, 2, 3]);
        let shelf = Shelf::new(1, 64);
        let mut wire = Wire::of(&[&one[..9]]);
        let mut gather = Gather::new();
        let mut deframe = Deframe::new();
        assert!(pump(&mut gather, &mut deframe, &shelf, &mut wire, false).is_empty());
        assert_eq!(shelf.free(), 0);
        gather.close(&shelf);
        assert_eq!(shelf.free(), 1);
        assert!(!gather.holds_a_slot());
        gather.close(&shelf);
        assert_eq!(
            shelf.free(),
            1,
            "an instance that holds no slot returns none"
        );
    }

    /// What one pump of `gather` over `shelf` and `post` hands on, each
    /// datagram held once more where `keep` says so.
    fn deliveries(
        gather: &mut Gather<Loan>,
        shelf: &Shelf,
        post: &mut Post,
        keep: bool,
    ) -> Vec<Seen> {
        let mut seen = Vec::new();
        gather.datagrams(shelf, post, |datagram| {
            seen.push(match datagram {
                Datagram::Frame { index, frame } => {
                    assert_eq!(shelf.spot(index.slot as usize), Spot::Lent(1));
                    if keep {
                        assert!(shelf.hold(index));
                    }
                    Seen::Frame(index.slot, frame.to_vec())
                }
                Datagram::Oversize { length } => Seen::Oversize(length),
            })
        });
        seen
    }

    /// Each datagram is read whole into a slot and handed on at its own
    /// length, an empty one among them; one longer than a slot is handed on
    /// as oversize, and the slot it was read into takes the next.
    #[test]
    fn datagrams_are_each_gathered_whole_and_one_past_the_slot_is_refused() {
        let shelf = Shelf::new(1, 8);
        let mut post = Post::default();
        post.pending.push_back(alloc::vec![1, 2, 3]);
        post.pending.push_back(alloc::vec![7; 20]);
        post.pending.push_back(Vec::new());
        post.pending.push_back(alloc::vec![4; 8]);
        let mut gather = Gather::new();
        let seen = deliveries(&mut gather, &shelf, &mut post, false);
        assert_eq!(
            seen,
            alloc::vec![
                Seen::Frame(0, alloc::vec![1, 2, 3]),
                Seen::Oversize(20),
                Seen::Frame(0, Vec::new()),
                Seen::Frame(0, alloc::vec![4; 8]),
            ]
        );
        assert_eq!(shelf.free(), 1, "an idle instance holds no slot");
        assert!(!gather.holds_a_slot());
        assert!(!gather.is_starved());
    }

    /// A datagram waits with the world while the pool has no free slot.
    #[test]
    fn a_datagram_waits_with_the_world_while_the_pool_has_no_free_slot() {
        let shelf = Shelf::new(1, 8);
        let mut post = Post::default();
        post.pending.push_back(alloc::vec![1]);
        post.pending.push_back(alloc::vec![2]);
        let mut gather = Gather::new();
        let seen = deliveries(&mut gather, &shelf, &mut post, true);
        assert_eq!(seen, alloc::vec![Seen::Frame(0, alloc::vec![1])]);
        assert!(gather.is_starved());
        assert_eq!(post.pending.len(), 1, "the second was not asked for");

        assert!(shelf.release(SlotIndex::new(0, 0)));
        let then = deliveries(&mut gather, &shelf, &mut post, false);
        assert_eq!(then, alloc::vec![Seen::Frame(0, alloc::vec![2])]);
        assert!(!gather.is_starved());
        assert_eq!(shelf.free(), 1);
    }
}
