// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! docs/adr/0111, amendment of 2026-12-09, "the stack one event takes,
//! measured": the stack a generated machine takes to process one event, each
//! row of the link it imports at a time, measured by painting
//! (`sce_rust_runtime::stack_meter`) and held to a bound of the machine's.
//! One event is processed by one of two calls of the host's: the pump's call
//! that hands a frame's row on under the drive, the event processed within
//! it, and the step that takes an event posted before it. Each is measured
//! for each row, the deepest is held to the bound, and every measure is
//! printed (`-- --nocapture`).
//!
//! The machines are `link_events_carrier`, whose posted events view their
//! frame in the slot of a receive pool, and `stream_peer_server`, the shape
//! of a deployment's server over a TCP stream, whose link receives into no
//! pool and whose bulk row carries a body of at most 262140 bytes. Each bound
//! is a constant here, which the variable `SCE_STACK_BOUND_RUST_<MACHINE>`
//! of the environment replaces, in bytes, for a run that measures a build
//! other than the one the constant was read from. The documents are generated
//! by `build.rs`, Steps 9, 23 and 25, from
//! `tests/forge/conformance/link_events/`.

#![cfg(any(target_os = "linux", target_os = "macos"))]

mod link_modules {
    // The generated modules open with `#![allow(...)]`, which `build.rs` strips
    // because an inner attribute cannot sit at an `include!` point; each module
    // carries them as outer attributes. `dead_code` is added: a generated
    // module's items are its public contract, unused only because this test
    // includes it into a private module.
    #[allow(clippy::all, unused_imports, dead_code)]
    pub mod link_events_carried_head {
        include!(concat!(env!("OUT_DIR"), "/link_events_carried_head.rs"));
    }
    #[allow(clippy::all, unused_imports, dead_code)]
    pub mod link_events_carried_can {
        include!(concat!(env!("OUT_DIR"), "/link_events_carried_can.rs"));
    }
    #[allow(clippy::all, unused_imports, dead_code)]
    pub mod link_events_carried_data {
        include!(concat!(env!("OUT_DIR"), "/link_events_carried_data.rs"));
    }
    #[allow(clippy::all, unused_imports, dead_code)]
    pub mod link_events_rx_pool {
        include!(concat!(env!("OUT_DIR"), "/link_events_rx_pool.rs"));
    }
    #[allow(clippy::all, unused_imports, unused_variables, dead_code)]
    pub mod link_events_carried {
        include!(concat!(env!("OUT_DIR"), "/link_events_carried.rs"));
    }
    #[allow(clippy::all, unused_imports, dead_code)]
    pub mod stream_peer_header {
        include!(concat!(env!("OUT_DIR"), "/stream_peer_header.rs"));
    }
    #[allow(clippy::all, unused_imports, dead_code)]
    pub mod stream_peer_short {
        include!(concat!(env!("OUT_DIR"), "/stream_peer_short.rs"));
    }
    #[allow(clippy::all, unused_imports, dead_code)]
    pub mod stream_peer_bulk {
        include!(concat!(env!("OUT_DIR"), "/stream_peer_bulk.rs"));
    }
    #[allow(clippy::all, unused_imports, unused_variables, dead_code)]
    pub mod stream_peer_link {
        include!(concat!(env!("OUT_DIR"), "/stream_peer_link.rs"));
    }
}

// The statecharts of Steps 23 and 25, each written as the module
// `<name>_sm` so its inner attributes open a module body.
#[allow(clippy::all, unused_imports, unused_variables, dead_code)]
mod machine_modules {
    // The links the two machines import, their framers and codecs, and the
    // receive pool the first is posted the slots of, which the coupling each
    // writes names as its siblings (`super::<document>`).
    use super::link_modules::{
        link_events_carried, link_events_carried_can, link_events_carried_data,
        link_events_carried_head, link_events_rx_pool, stream_peer_bulk, stream_peer_header,
        stream_peer_link, stream_peer_short,
    };

    include!(concat!(env!("OUT_DIR"), "/link_events_carrier_machine.rs"));
    include!(concat!(env!("OUT_DIR"), "/stream_peer_server_machine.rs"));
}

use std::collections::VecDeque;
use std::convert::Infallible;

use link_modules::link_events_carried::LinkEventsCarried;
use link_modules::link_events_carried_head::LinkEventsCarriedHead;
use link_modules::link_events_rx_pool::LinkEventsRxPool;
use link_modules::stream_peer_header::StreamPeerHeader;
use link_modules::stream_peer_link::StreamPeerLink;
use machine_modules::link_events_carrier_sm::{
    LinkEventsCarrierActions, LinkEventsCarrierLinkCarried, LinkEventsCarrierPolicy,
    LinkEventsCarrierPost, LinkEventsCarrierReceive,
};
use machine_modules::stream_peer_server_sm::{
    StreamPeerServerActions, StreamPeerServerLinkPeer, StreamPeerServerPolicy,
    StreamPeerServerPost, StreamPeerServerReceive,
};
use sce_link_runtime::gather::LinkFill;
use sce_link_runtime::link_tx_bodies::CopyingLinkTx;
use sce_link_runtime::{Driver, Link, LinkTxBytesFrameMax, LinkTxWorld, RxFrame, TxResult};
use sce_rust_runtime::link_table::{LinkInstance, Opened as InstanceOpened};
use sce_rust_runtime::stack_meter::{on_a_measured_stack, HighWater, StackMeter};
use sce_rust_runtime::{ActionRealization, Engine, SceClock};

/// The bytes painted below each measured call: far past any bound here, so a
/// machine past its bound is measured at what it takes and not cut at the
/// paint.
const DEPTH: usize = 8 * 1024 * 1024;

/// The bound of the stack one event of `link_events_carrier` takes.
const CARRIER_BOUND: usize = 128 * 1024;

/// The bound of the stack one event of `stream_peer_server` takes: the stack
/// a machine over a row of the same bound runs on
/// (`a_machine_receives_a_row_far_larger_than_its_stack.rs`), half the
/// bound of the row.
const SERVER_BOUND: usize = 128 * 1024;

/// The pieces a peer's stream reaches the link in, which split frames and
/// headers where they fall.
const PIECE: usize = 16 * 1024;

/// What one call that processed one event took: which row, by which call,
/// and how deep it wrote.
type Measured = (String, HighWater);

/// The bound of `machine`: the variable `SCE_STACK_BOUND_RUST_<MACHINE>` of
/// the environment where it is set, in bytes, and `constant` where it is not.
fn bound_of(machine: &str, constant: usize) -> usize {
    let variable = format!("SCE_STACK_BOUND_RUST_{}", machine.to_uppercase());
    match std::env::var(&variable) {
        Ok(bytes) => bytes
            .trim()
            .parse()
            .unwrap_or_else(|_| panic!("{variable} is {bytes:?}, which is no count of bytes")),
        Err(_) => constant,
    }
}

/// Print each measure of `machine`, and hold the deepest to its bound: none
/// may be past the paint, and none deeper than the bound.
fn held_to_its_bound(machine: &str, constant: usize, measured: &[Measured]) {
    let bound = bound_of(machine, constant);
    for (what, high) in measured {
        println!(
            "{machine}: {what}: {} bytes of stack{}",
            high.bytes,
            if high.past_the_paint { " or more" } else { "" }
        );
    }
    let (what, deepest) = measured
        .iter()
        .max_by_key(|(_, high)| high.bytes)
        .expect("each machine is measured");
    println!(
        "{machine}: the deepest event takes {} bytes, of a bound of {bound}",
        deepest.bytes
    );
    assert!(
        !deepest.past_the_paint,
        "{machine}: {what} wrote past the {DEPTH} bytes painted below it"
    );
    assert!(
        deepest.bytes <= bound,
        "{machine}: {what} takes {} bytes of stack, past its bound of {bound} bytes",
        deepest.bytes
    );
}

/// The world of an instance: the pieces of the stream its peer sent, handed
/// on one at a time or written where a receive pool's slot is, and a peer
/// that hears nothing it is sent.
struct Feed {
    pieces: VecDeque<Vec<u8>>,
    current: Vec<u8>,
}

impl Link for Feed {
    fn rx(&mut self) -> Option<RxFrame<'_>> {
        self.current = self.pieces.pop_front()?;
        Some(RxFrame::new(&self.current))
    }

    fn poll(&mut self, _deadline_us: u32) {}
}

impl LinkTxWorld for Feed {
    /// The world lends no frame buffer, so no value of its handle exists.
    type FrameBuffer = Infallible;

    /// Nothing listens: the links only receive.
    fn transmit(&mut self, _bytes: &LinkTxBytesFrameMax) -> TxResult {
        TxResult::Dropped
    }
}

impl LinkFill for Feed {
    fn fill(&mut self, room: &mut [u8]) -> Option<usize> {
        let piece = self.pieces.front_mut()?;
        let taken = piece.len().min(room.len());
        room[..taken].copy_from_slice(&piece[..taken]);
        piece.drain(..taken);
        if piece.is_empty() {
            self.pieces.pop_front();
        }
        Some(taken)
    }
}

/// The copying driver over a peer that sends `stream`.
fn feeding(stream: &[u8]) -> Driver<CopyingLinkTx, Feed> {
    Driver::new(Feed {
        pieces: stream.chunks(PIECE).map(<[u8]>::to_vec).collect(),
        current: Vec::new(),
    })
    .expect("the copying body's init is never refused")
}

/// A frame of both links: version, its inverse, the type, the length of the
/// payload after the header, big-endian, and the payload.
fn frame(payload_type: u16, payload: &[u8]) -> Vec<u8> {
    let mut frame = vec![0x5A, 0xA5];
    frame.extend_from_slice(&payload_type.to_be_bytes());
    frame.extend_from_slice(&(payload.len() as u32).to_be_bytes());
    frame.extend_from_slice(payload);
    frame
}

/// Two addresses and `len` bytes after them.
fn addressed(len: usize) -> Vec<u8> {
    let mut payload = vec![0x0E, 0x80, 0x07, 0xE0];
    payload.extend((0..len).map(|at| (at % 251) as u8));
    payload
}

/// An instance of `link_events_carried` as its host opens it: a stream whose
/// slots are the receive pool's.
const CARRIED: InstanceOpened = InstanceOpened {
    slot_length: 4128,
    frame_limit: 4128,
    streamed: true,
    reliable: true,
};

/// The user data of the frame of user data `link_events_carrier` is sent,
/// within a slot of the receive pool.
const CARRIED_DATA: usize = 1000;

/// The host of `link_events_carrier`: it performs the machine's two duties,
/// and keeps the length of each byte string it was handed.
#[derive(Default)]
struct CarrierHost {
    cans: Vec<usize>,
    data: Vec<usize>,
}

impl LinkEventsCarrierActions for CarrierHost {
    const REALIZATION: ActionRealization = ActionRealization::Performs;

    fn forward(&mut self, _source: u16, _target: u16, user_data: &[u8]) {
        self.data.push(user_data.len());
    }

    fn put_can(&mut self, _can_id: u16, frame: &[u8]) {
        self.cans.push(frame.len());
    }
}

/// A frame of each row of `link_events_carried`, by the row's event.
fn carried_frames() -> [(&'static str, Vec<u8>); 4] {
    [
        ("carried.alive", frame(1, &[])),
        ("carried.asked", frame(2, &[9, 9, 9])),
        ("carried.can", frame(3, &[0x07, 0xE0, 0x02, 0x10, 0x01])),
        ("carried.data", frame(4, &addressed(CARRIED_DATA))),
    ]
}

/// Each event of `link_events_carrier`, each row's under the drive and
/// posted, measured on `meter`'s stack; the machine was built and started
/// before, and holds its engine in a box, so what each measure holds is the
/// frames of the call.
fn carrier_events(meter: &mut StackMeter) -> Vec<Measured> {
    let pool: &'static LinkEventsRxPool = Box::leak(Box::new(LinkEventsRxPool::new()));
    let Ok(mut engine) = Engine::new_boxed_with(|slot| {
        Ok::<_, Infallible>(LinkEventsCarrierPolicy::new_in_place(
            slot,
            CarrierHost::default(),
        ))
    });
    engine.set_clock(SceClock::Manual(0));
    let Ok(()) = engine.initialize();
    let Ok(handle) =
        engine.open_link::<LinkEventsCarrierLinkCarried<CarrierHost>>(LinkInstance::new(CARRIED))
    else {
        panic!("the table holds a first instance");
    };
    let inbox = engine.inbox();
    let mut measured = Vec::new();
    for (row, bytes) in carried_frames() {
        // Under the drive: the pump's call that hands the row on, its event
        // processed within it.
        let mut link = LinkEventsCarried::new(feeding(&bytes));
        let (count, high) = meter.measure(|| {
            link.pump_over(
                pool,
                0,
                |_, received, header: &LinkEventsCarriedHead| {
                    engine.receive_carried(handle, received, header);
                },
                |refusal| panic!("every frame holds a row: {refusal:?}"),
            )
        });
        assert_eq!(count, 1, "{row}: one frame, one row");
        measured.push((format!("{row} under the drive"), high));

        // Off it: the step that takes the event posted before it.
        let mut link = LinkEventsCarried::new(feeding(&bytes));
        let count = link.pump_over(
            pool,
            0,
            |index, received, header: &LinkEventsCarriedHead| {
                inbox
                    .post_carried(handle, pool, index, received, header)
                    .expect("the engine is there, and the row lies in the slot the index names");
            },
            |refusal| panic!("every frame holds a row: {refusal:?}"),
        );
        assert_eq!(count, 1, "{row}: one frame, one row");
        let (_, high) = meter.measure(|| engine.step());
        measured.push((format!("{row} posted, taken by a step"), high));
    }
    // Each event was processed, each way: the measures are of calls that did
    // what a host calls them for.
    let policy = engine.policy();
    assert_eq!((policy.alive(), policy.asked(), policy.stated()), (2, 2, 3));
    let host = policy.actions();
    assert_eq!(
        host.cans,
        [3, 3],
        "the short frame behind its identifier, each way"
    );
    assert_eq!(
        host.data,
        [CARRIED_DATA, CARRIED_DATA],
        "the user data, each way"
    );
    assert_eq!(engine.discarded_external_events(), 0);
    assert_eq!(pool.free_count(), 4, "every slot is back with the pool");
    measured
}

/// The bound of the body of `stream_peer_bulk`.
const BODY: usize = 262_140;

/// The header every frame of `stream_peer_link` starts with.
const HEADER: usize = 8;

/// The two addresses before the body.
const ADDRESSES: usize = 4;

/// An instance of `stream_peer_link` as its host opens it: a stream whose
/// frames are read into a room that holds the largest.
const PEER: InstanceOpened = InstanceOpened {
    slot_length: (HEADER + ADDRESSES + BODY) as u32,
    frame_limit: (HEADER + ADDRESSES + BODY) as u32,
    streamed: true,
    reliable: true,
};

/// The host of `stream_peer_server`: it performs the machine's two duties,
/// and keeps the length of each byte string it was handed.
#[derive(Default)]
struct ServerHost {
    segments: Vec<usize>,
    requests: Vec<usize>,
}

impl StreamPeerServerActions for ServerHost {
    const REALIZATION: ActionRealization = ActionRealization::Performs;

    fn segment(&mut self, _id: u16, segment: &[u8]) {
        self.segments.push(segment.len());
    }

    fn request(&mut self, body: &[u8], _functional: bool) {
        self.requests.push(body.len());
    }
}

/// A frame of each row of `stream_peer_link`, by the row's event: the bulk
/// row's body at its whole bound.
fn peer_frames() -> [(&'static str, Vec<u8>); 4] {
    [
        ("peer.keepalive", frame(1, &[])),
        ("peer.short", frame(2, &[0x01, 0x23, 0xAA, 0xBB, 0xCC])),
        ("peer.bulk", frame(3, &addressed(BODY))),
        ("peer.other", frame(9, &[0x42])),
    ]
}

/// Each event of `stream_peer_server`, each row's under the drive and posted,
/// measured on `meter`'s stack, as [`carrier_events`] measures its machine's.
fn server_events(meter: &mut StackMeter) -> Vec<Measured> {
    let mut room = vec![0u8; HEADER + ADDRESSES + BODY];
    let Ok(mut engine) = Engine::new_boxed_with(|slot| {
        Ok::<_, Infallible>(StreamPeerServerPolicy::new_in_place(
            slot,
            ServerHost::default(),
        ))
    });
    engine.set_clock(SceClock::Manual(0));
    let Ok(()) = engine.initialize();
    let Ok(handle) =
        engine.open_link::<StreamPeerServerLinkPeer<ServerHost>>(LinkInstance::new(PEER))
    else {
        panic!("the table holds a first instance");
    };
    // The machine claims the instance its host opened.
    engine.step();
    let inbox = engine.inbox();
    let mut measured = Vec::new();
    for (row, bytes) in peer_frames() {
        let mut link = StreamPeerLink::new(feeding(&bytes));
        let (count, high) = meter.measure(|| {
            link.pump(
                &mut room,
                0,
                |received, header: &StreamPeerHeader| {
                    engine.receive_peer(handle, received, header);
                },
                |refusal| panic!("every frame holds a row: {refusal:?}"),
            )
        });
        assert_eq!(count, 1, "{row}: one frame, one row");
        measured.push((format!("{row} under the drive"), high));

        let mut link = StreamPeerLink::new(feeding(&bytes));
        let count = link.pump(
            &mut room,
            0,
            |received, header: &StreamPeerHeader| {
                inbox
                    .post_peer(handle, received, header)
                    .expect("the engine is there to take the post");
            },
            |refusal| panic!("every frame holds a row: {refusal:?}"),
        );
        assert_eq!(count, 1, "{row}: one frame, one row");
        let (_, high) = meter.measure(|| engine.step());
        measured.push((format!("{row} posted, taken by a step"), high));
    }
    let host = engine.policy().actions();
    assert_eq!(host.segments, [3, 3], "the segment behind its id, each way");
    assert_eq!(
        host.requests,
        [BODY, BODY],
        "the body at its whole bound, each way"
    );
    measured
}

/// docs/adr/0111, amendment of 2026-12-09, "the stack one event takes,
/// measured": every event `link_events_carrier` processes, each row under the
/// drive and posted, takes no more stack than the machine's bound. Red if a
/// record of the machine holds a row's bytes in place, or if a step or a
/// pump's call comes to hold a frame of the bound, which takes the call past
/// it.
#[test]
#[cfg_attr(
    miri,
    ignore = "painting reads and writes the stack below the running frame"
)]
fn every_event_of_the_carrier_stays_within_its_stack_bound() {
    let measured = on_a_measured_stack(DEPTH, carrier_events);
    held_to_its_bound("link_events_carrier", CARRIER_BOUND, &measured);
}

/// docs/adr/0111, amendment of 2026-12-09, "the stack one event takes,
/// measured": every event `stream_peer_server` processes, its bulk row's body
/// at the whole bound of 262140 bytes among them, takes no more stack than
/// the machine's bound, half that body. Red if the record a post queues, or
/// the record the drive makes of a row, holds the body in place at its bound
/// rather than on the heap: every step and every pump's call then holds a
/// copy of it.
#[test]
#[cfg_attr(
    miri,
    ignore = "painting reads and writes the stack below the running frame"
)]
fn every_event_of_the_stream_peer_server_stays_within_its_stack_bound() {
    let measured = on_a_measured_stack(DEPTH, server_events);
    held_to_its_bound("stream_peer_server", SERVER_BOUND, &measured);
}
