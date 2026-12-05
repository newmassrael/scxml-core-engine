// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A link that carries the events it declares (docs/adr/0106, #142), compiled
//! and run.
//!
//! `sce-build`'s `link_event_paths` reads the text the generator writes for a
//! link's `pump` and `send`; nothing there shows that the framer's `decode`, a
//! codec's `encode` and the transmit pool's slot functions it calls are the ones
//! those documents generate. Here the link, its codecs and its pool are generated
//! by `build.rs` Step 9 from `tests/forge/conformance/link_events/`, included as
//! sibling modules, and driven over a world whose wire loops back: what `send`
//! hands the driver is what the next `pump` reads. The driver runs a body of
//! the seam `link_tx` over that world (docs/adr/0170, the amendment of order
//! step 3, items 12 and 13): the copying body, which stages a copy of each
//! frame and hands the world the copy, and the blocking body of a consumer's
//! `send_blocking`, which with no peer answers `dropped` after its tries.

mod link_modules {
    // The generated modules open with `#![allow(...)]`, which `build.rs` strips
    // because an inner attribute cannot sit at an `include!` point; each module
    // carries them as outer attributes. `dead_code` is added: a generated
    // module's items are its public contract, unused only because this test
    // includes it into a private module.
    #[allow(clippy::all, unused_imports, dead_code)]
    pub mod link_events_frame {
        include!(concat!(env!("OUT_DIR"), "/link_events_frame.rs"));
    }
    #[allow(clippy::all, unused_imports, dead_code)]
    pub mod link_events_query {
        include!(concat!(env!("OUT_DIR"), "/link_events_query.rs"));
    }
    #[allow(clippy::all, unused_imports, dead_code)]
    pub mod link_events_tx_pool {
        include!(concat!(env!("OUT_DIR"), "/link_events_tx_pool.rs"));
    }
    #[allow(clippy::all, unused_imports, unused_variables, dead_code)]
    pub mod link_events_pooled {
        include!(concat!(env!("OUT_DIR"), "/link_events_pooled.rs"));
    }
    #[allow(clippy::all, unused_imports, unused_variables, dead_code)]
    pub mod link_events_direct {
        include!(concat!(env!("OUT_DIR"), "/link_events_direct.rs"));
    }
    #[allow(clippy::all, unused_imports, unused_variables, dead_code)]
    pub mod link_events_batching {
        include!(concat!(env!("OUT_DIR"), "/link_events_batching.rs"));
    }
}

use std::cell::RefCell;
use std::collections::VecDeque;
use std::rc::Rc;

use link_modules::link_events_batching::{
    event_name, LinkEventsBatchingLend, LinkEventsBatchingOutbound,
};
use link_modules::link_events_direct::{
    LinkEventsDirect, LinkEventsDirectInbound, LinkEventsDirectOutbound, LinkEventsDirectSendError,
};
use link_modules::link_events_frame::LinkEventsFrame;
use link_modules::link_events_pooled::{
    LinkEventsPooled, LinkEventsPooledInbound, LinkEventsPooledOutbound,
};
use link_modules::link_events_query::LinkEventsQuery;
use link_modules::link_events_tx_pool::{LinkEventsTxPool, SlotIndex, SLOT_COUNT};
use sce_link_runtime::batch::{Lending, LinkEvent, LinkLend, Opened, Stage};
use sce_link_runtime::contract::{Counting, Violation};
use sce_link_runtime::link_tx_bodies::{BlockingLinkTx, CopyingLinkTx, BLOCKING_TRIES};
use sce_link_runtime::{
    CloseCause, CloseReason, ClosedPayload, Driver, Link, LinkError, LinkTxBytesFrameMax,
    LinkTxWorld, RxFrame, TxOutcome, TxResult,
};

/// The wire a [`Loopback`] world stands on: the frames waiting to be read,
/// every frame sent, and the deadline of the last tick; and, when no peer
/// listens (`unheard`), how many frames were dropped.
#[derive(Debug, Default)]
struct Wire {
    pending: VecDeque<Vec<u8>>,
    sent: Vec<Vec<u8>>,
    last_deadline: Option<u32>,
    unheard: bool,
    dropped: usize,
}

/// A world whose wire loops back: a frame `transmit` sends is read by a later
/// `rx`.
struct Loopback {
    wire: Rc<RefCell<Wire>>,
    current: Vec<u8>,
}

impl Loopback {
    fn on(wire: &Rc<RefCell<Wire>>) -> Self {
        Self {
            wire: Rc::clone(wire),
            current: Vec::new(),
        }
    }
}

impl Link for Loopback {
    fn rx(&mut self) -> Option<RxFrame<'_>> {
        self.current = self.wire.borrow_mut().pending.pop_front()?;
        Some(RxFrame::new(&self.current))
    }

    fn poll(&mut self, deadline_us: u32) {
        self.wire.borrow_mut().last_deadline = Some(deadline_us);
    }
}

impl LinkTxWorld for Loopback {
    /// The loopback lends no frame buffer, so no value of its handle exists.
    type FrameBuffer = std::convert::Infallible;

    /// Sends the frame onto the wire, or, with no peer, drops it.
    fn transmit(&mut self, bytes: &LinkTxBytesFrameMax) -> TxResult {
        let mut wire = self.wire.borrow_mut();
        if wire.unheard {
            wire.dropped += 1;
            return TxResult::Dropped;
        }
        wire.sent.push(bytes.as_slice().to_vec());
        wire.pending.push_back(bytes.as_slice().to_vec());
        TxResult::Sent
    }
}

/// The loopback copying driver: the copying body over a loopback on `wire`.
fn copying(wire: &Rc<RefCell<Wire>>) -> Driver<CopyingLinkTx, Loopback> {
    Driver::new(Loopback::on(wire)).expect("the copying body's init is never refused")
}

/// Each event a pump injected, with the frame's `msg_id` and `payload_len`.
type Injected = Vec<(LinkEventsPooledInbound, u8, u16)>;

/// What a pump of the pooled link answered, what it injected, and how many
/// frames the framer refused.
fn pump_pooled(link: &mut LinkEventsPooled<CopyingLinkTx, Loopback>) -> (usize, Injected, usize) {
    let mut injected = Vec::new();
    let mut refused = 0;
    let count = link.pump(
        250,
        |event, frame: &LinkEventsFrame| injected.push((event, frame.msg_id, frame.payload_len)),
        |_| refused += 1,
    );
    (count, injected, refused)
}

#[test]
fn a_pump_injects_every_row_that_holds_and_hands_on_what_the_framer_refuses() {
    let wire = Rc::new(RefCell::new(Wire::default()));
    {
        let mut wire = wire.borrow_mut();
        // A hello (msg_id 2, length 5), another message (msg_id 7), and two
        // bytes, which the three-byte framer refuses.
        wire.pending.push_back(vec![0x02, 0x05, 0x00]);
        wire.pending.push_back(vec![0x07, 0x00, 0x01]);
        wire.pending.push_back(vec![0x02, 0x05]);
    }
    let mut link = LinkEventsPooled::new(copying(&wire));

    let (count, injected, refused) = pump_pooled(&mut link);

    assert_eq!(
        wire.borrow().last_deadline,
        Some(250),
        "the pump gives the driver its tick"
    );
    assert_eq!(
        injected,
        [
            (LinkEventsPooledInbound::ScoutHelloReceived, 2, 5),
            (LinkEventsPooledInbound::ScoutAnyReceived, 2, 5),
            (LinkEventsPooledInbound::ScoutAnyReceived, 7, 0x0100),
        ],
        "each row is a rule of its own, in document order: the guarded row \
         raises its event for the hello only, the unguarded one for every frame"
    );
    assert_eq!(count, 3);
    assert_eq!(refused, 1, "a frame the framer refuses raises no event");
    assert_eq!(
        LinkEventsPooledInbound::ScoutHelloReceived.name(),
        "scout.hello.received"
    );
}

#[test]
fn a_send_through_the_pool_is_the_frame_the_next_pump_reads() {
    let wire = Rc::new(RefCell::new(Wire::default()));
    let mut link = LinkEventsPooled::new(copying(&wire));
    let mut pool = LinkEventsTxPool::new();

    let hello = LinkEventsPooledOutbound::ScoutFrameSend(LinkEventsFrame {
        msg_id: 2,
        payload_len: 0x0102,
    });
    assert_eq!(hello.name(), "scout.frame.send");
    link.send(&mut pool, &hello)
        .expect("the framer encodes the hello");
    let query = LinkEventsPooledOutbound::ScoutQuerySend(LinkEventsQuery {
        query_id: 9,
        window: 4,
    });
    link.send(&mut pool, &query)
        .expect("the query codec encodes the query");

    assert_eq!(
        wire.borrow().sent,
        [vec![0x02, 0x02, 0x01], vec![0x09, 0x04]],
        "each event is encoded by the codec its row names, little-endian"
    );
    assert_eq!(
        pool.free_count(),
        SLOT_COUNT,
        "a slot is returned once the driver has copied its bytes"
    );

    let (count, injected, refused) = pump_pooled(&mut link);
    assert_eq!(
        injected,
        [
            (LinkEventsPooledInbound::ScoutHelloReceived, 2, 0x0102),
            (LinkEventsPooledInbound::ScoutAnyReceived, 2, 0x0102),
        ],
        "the hello sent is the hello read back"
    );
    assert_eq!(count, 2);
    assert_eq!(refused, 1, "the two-byte query is no frame of the framer");
}

#[test]
fn a_send_without_a_pool_encodes_into_a_buffer_of_the_largest_encoding() {
    let wire = Rc::new(RefCell::new(Wire::default()));
    let mut link = LinkEventsDirect::new(copying(&wire));

    link.send(&LinkEventsDirectOutbound::ScoutFrameSend(LinkEventsFrame {
        msg_id: 2,
        payload_len: 7,
    }))
    .expect("the framer's three bytes fit the buffer of the largest encoding");
    link.send(&LinkEventsDirectOutbound::ScoutQuerySend(LinkEventsQuery {
        query_id: 1,
        window: 2,
    }))
    .expect("the query's two bytes fit too");
    assert_eq!(
        wire.borrow().sent,
        [vec![0x02, 0x07, 0x00], vec![0x01, 0x02]]
    );

    let mut injected = Vec::new();
    let count = link.pump(
        0,
        |event, frame: &LinkEventsFrame| injected.push((event, frame.payload_len)),
        |_| {},
    );
    assert_eq!(count, 1);
    assert_eq!(injected, [(LinkEventsDirectInbound::ScoutHelloReceived, 7)]);
}

#[test]
fn a_frame_longer_than_the_seam_s_bytes_is_refused_before_the_body() {
    let wire = Rc::new(RefCell::new(Wire::default()));
    let mut link = LinkEventsDirect::new(copying(&wire));

    assert_eq!(
        link.tx(&[0u8; LinkTxBytesFrameMax::CAPACITY + 1]),
        Err(LinkError::Oversize)
    );
    assert!(wire.borrow().sent.is_empty(), "no body saw the frame");
    link.tx(&[0x05u8; LinkTxBytesFrameMax::CAPACITY])
        .expect("a frame of the seam's whole length is sent");
    assert_eq!(wire.borrow().sent, [vec![0x05u8; 64]]);
}

/// The consumer's case 5, `send_blocking`, through a generated link: with no
/// peer every try is dropped, so the send answers backpressure after the
/// blocking body's constant number of tries, having sent nothing.
#[test]
fn a_blocking_send_with_no_peer_answers_backpressure_after_its_tries() {
    let wire = Rc::new(RefCell::new(Wire {
        unheard: true,
        ..Wire::default()
    }));
    let mut link = LinkEventsDirect::new(
        Driver::<BlockingLinkTx, Loopback>::new(Loopback::on(&wire))
            .expect("the blocking body's init is never refused"),
    );

    let sent = link.send(&LinkEventsDirectOutbound::ScoutFrameSend(LinkEventsFrame {
        msg_id: 2,
        payload_len: 7,
    }));

    assert_eq!(
        sent,
        Err(LinkEventsDirectSendError::Link(LinkError::Backpressure))
    );
    assert_eq!(wire.borrow().dropped, BLOCKING_TRIES as usize);
    assert!(wire.borrow().sent.is_empty());
}

// ─── A batching link (docs/adr/0111, D3 and D4) ─────────────────────────

/// Storage the caller holds for the transmit pool `link_events_tx_pool`: its
/// two slots of 64 bytes, on the pool's alignment of 32.
#[repr(C, align(32))]
struct Arena([u8; 128]);

impl Arena {
    fn new() -> Self {
        Self([0; 128])
    }
}

/// A lending world: each frame it is lent goes onto the wire as it lies in
/// its slot, and the world holds the slot until the test says the medium is
/// done with it.
#[derive(Default)]
struct Lender {
    sent: Vec<Vec<u8>>,
    held: Vec<SlotIndex>,
    done: Vec<SlotIndex>,
}

impl LinkLend<SlotIndex> for Lender {
    fn tx_ready(&mut self) -> bool {
        true
    }

    fn tx_lend(&mut self, ticket: SlotIndex, frame: &[u8]) -> Result<Lending, LinkError> {
        self.sent.push(frame.to_vec());
        self.held.push(ticket);
        Ok(Lending::Held)
    }

    fn tx_completed(&mut self) -> Option<SlotIndex> {
        self.done.pop()
    }
}

/// A streamed instance whose frames are at most 32 bytes, in slots of 64.
fn streamed() -> Opened {
    Opened {
        slot_len: 64,
        frame_limit: 32,
        streamed: true,
    }
}

fn header() -> LinkEventsBatchingOutbound {
    LinkEventsBatchingOutbound::ScoutFrameSend(LinkEventsFrame {
        msg_id: 1,
        payload_len: 2,
    })
}

fn query() -> LinkEventsBatchingOutbound {
    LinkEventsBatchingOutbound::ScoutQuerySend(LinkEventsQuery {
        query_id: 9,
        window: 4,
    })
}

/// The fixture that ends explicitly: an instance's batches, built in slots
/// the pool lends, are taken by a lending world in strict priority of their
/// stage with the stream's length in front, the slots return when the world
/// is done, and the close the machine asked is completed by the host's.
#[test]
fn a_batching_instance_sends_its_batches_and_ends_by_the_host_s_close() {
    let mut arena = Arena::new();
    let pool = LinkEventsTxPool::over(&mut arena.0, 2, 64).expect("two slots of 64 bytes");
    let counting = Counting::default();
    let channel = LinkEventsBatchingLend::channel::<1, _>(&pool, &counting);
    let instance = channel.open(streamed()).expect("a place");
    let key = instance.key();
    let (first, second) = (
        Stage::new(0).expect("stage 0"),
        Stage::new(1).expect("stage 1"),
    );
    let (header, query) = (header(), query());

    assert_eq!(
        channel.open_batch(key, second, |room| header.encode_into(room)),
        TxOutcome::Ok
    );
    assert_eq!(
        channel.append(key, second, |room| query.encode_into(room)),
        TxOutcome::Ok
    );
    assert_eq!(channel.arm(key, second), TxOutcome::Ok);
    assert_eq!(
        channel.open_batch(key, first, |room| header.encode_into(room)),
        TxOutcome::Ok
    );
    assert_eq!(channel.arm(key, first), TxOutcome::Ok);
    assert_eq!(pool.free_count(), 0);

    let mut world = Lender::default();
    let pumped = instance.pump(&mut world);
    assert_eq!((pumped.taken, pumped.completed), (2, 0));
    assert_eq!(
        world.sent,
        [vec![3, 0, 1, 2, 0], vec![5, 0, 1, 2, 0, 9, 4]],
        "the lower stage first, each frame behind its length"
    );
    assert_eq!(pool.free_count(), 0, "a held frame keeps its slot");
    world.done = std::mem::take(&mut world.held);
    assert_eq!(instance.pump(&mut world).completed, 2);
    assert_eq!(pool.free_count(), 2);

    assert_eq!(channel.ask_close(key, false), TxOutcome::Ok);
    assert!(instance.close_due());
    instance.close(CloseCause::Host);
    let (closed, event) = channel.next_event().expect("the instance's closed record");
    assert_eq!(closed, key);
    assert_eq!(
        event,
        LinkEvent::Closed(ClosedPayload {
            reason: CloseReason::Asked,
            unsent: 0,
        })
    );
    assert_eq!(event_name(&event), Some("link.closed"));
    assert_eq!(channel.next_event(), None);
    assert_eq!(counting.count(Violation::LinkDropped), 0);
    assert_eq!(pool.ownership_violations(), 0);
}

/// The fixture that drops: the host's value goes without its close. The
/// instance ends all the same, what it lent and armed returned to the pool,
/// marked dropped, and the drop is reported as `link/dropped`.
#[test]
fn a_batching_instance_dropped_without_its_close_ends_dropped_and_is_reported() {
    let mut arena = Arena::new();
    let pool = LinkEventsTxPool::over(&mut arena.0, 2, 64).expect("two slots of 64 bytes");
    let counting = Counting::default();
    let channel = LinkEventsBatchingLend::channel::<1, _>(&pool, &counting);
    let instance = channel.open(streamed()).expect("a place");
    let key = instance.key();
    let (first, second) = (
        Stage::new(0).expect("stage 0"),
        Stage::new(1).expect("stage 1"),
    );
    let header = header();
    assert_eq!(
        channel.open_batch(key, first, |room| header.encode_into(room)),
        TxOutcome::Ok
    );
    assert_eq!(channel.arm(key, first), TxOutcome::Ok);
    assert_eq!(
        channel.open_batch(key, second, |room| header.encode_into(room)),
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
    assert_eq!(pool.free_count(), 2);
    assert_eq!(counting.count(Violation::LinkDropped), 1);
}

/// The copying driver lends as it sends: a frame is done when `tx` returns.
/// Its slot's return tells the instance whose open found the pool exhausted,
/// and the instance whose armed slots were all taken while it holds an open
/// batch is told it is idle.
#[test]
fn a_returned_slot_tells_the_exhausted_instance_and_a_drained_one_is_idle() {
    let mut arena = Arena::new();
    let pool = LinkEventsTxPool::over(&mut arena.0, 2, 64).expect("two slots of 64 bytes");
    let channel = LinkEventsBatchingLend::channel::<2, _>(&pool, Counting::default());
    let busy = channel.open(streamed()).expect("a place");
    let waiting = channel.open(streamed()).expect("a place");
    let (first, second) = (
        Stage::new(0).expect("stage 0"),
        Stage::new(1).expect("stage 1"),
    );
    let header = header();
    assert_eq!(
        channel.open_batch(busy.key(), first, |room| header.encode_into(room)),
        TxOutcome::Ok
    );
    assert_eq!(
        channel.open_batch(busy.key(), second, |room| header.encode_into(room)),
        TxOutcome::Ok
    );
    assert_eq!(
        channel.open_batch(waiting.key(), first, |room| header.encode_into(room)),
        TxOutcome::PoolExhausted
    );
    assert_eq!(channel.arm(busy.key(), first), TxOutcome::Ok);

    let wire = Rc::new(RefCell::new(Wire::default()));
    let mut driver = copying(&wire);
    let pumped = busy.pump(&mut driver);
    assert_eq!((pumped.taken, pumped.completed), (1, 1));
    assert_eq!(wire.borrow().sent, [vec![3, 0, 1, 2, 0]]);

    assert_eq!(channel.next_event(), Some((busy.key(), LinkEvent::Idle)));
    assert_eq!(channel.next_event(), Some((waiting.key(), LinkEvent::Room)));
    assert_eq!(channel.next_event(), None);
    assert_eq!(event_name(&LinkEvent::Idle), Some("link.idle"));
    assert_eq!(event_name(&LinkEvent::Room), Some("link.room"));
    busy.close(CloseCause::Host);
    waiting.close(CloseCause::Peer);
}
