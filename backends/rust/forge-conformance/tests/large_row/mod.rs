// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! What the tests of a row far larger than its stack share
//! (`a_machine_receives_a_row_far_larger_than_its_stack.rs` and
//! `a_machine_that_reads_the_wire_receives_a_row_far_larger_than_its_stack.rs`,
//! docs/adr/0111, D2, amendment of 2026-12-09): the link both machines import,
//! `link_events_copied`, with its framer and its codecs; the stream a peer
//! sends over it; what the host is handed by the machines' duties; and the
//! thread of half the bound each machine runs on. Each test is a binary of its
//! own, since an overflow aborts the process it happens in, not the thread.

pub mod link_modules {
    // The generated modules open with `#![allow(...)]`, which `build.rs` strips
    // because an inner attribute cannot sit at an `include!` point; each module
    // carries them as outer attributes. `dead_code` is added: a generated
    // module's items are its public contract, unused only because a test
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
    #[allow(clippy::all, unused_imports, unused_variables, dead_code)]
    pub mod link_events_copied {
        include!(concat!(env!("OUT_DIR"), "/link_events_copied.rs"));
    }
}

use std::collections::VecDeque;

use sce_link_runtime::link_tx_bodies::CopyingLinkTx;
use sce_link_runtime::{Driver, Link, LinkTxBytesFrameMax, LinkTxWorld, RxFrame, TxResult};
use sce_rust_runtime::link_table::Opened as InstanceOpened;

/// The bound of the user data a row of `link_events_copied` carries
/// (`link_events_carried_data.scxml`).
pub const BOUND: usize = 262_140;

/// The header every frame starts with (`link_events_carried_head.scxml`).
pub const HEADER: usize = 8;

/// The source and the target address before the user data.
pub const ADDRESSES: usize = 4;

/// The stack a machine runs on: half the bound of the user data.
const STACK: usize = 128 * 1024;

/// What a machine's payload may take: the largest record of its events
/// with each text and byte string on the heap, a handle, the header's
/// numbers, two addresses and the pointer, length and capacity of one byte
/// string, with room to spare. A record that held the user data in place
/// would take a thousand times more.
pub const FEW_WORDS: usize = 256;

/// The pieces the peer's stream reaches the link in, which split frames and
/// headers where they fall.
const PIECE: usize = 16 * 1024;

/// An instance of `link_events_copied` as its host opens it: a stream whose
/// frames are read into a room that holds the largest.
pub const COPIED: InstanceOpened = InstanceOpened {
    slot_length: (HEADER + ADDRESSES + BOUND) as u32,
    frame_limit: (HEADER + ADDRESSES + BOUND) as u32,
    streamed: true,
    reliable: true,
};

/// The world of an instance: the pieces of the stream its peer sent, read
/// one at a time, and a peer that hears nothing it is sent.
pub struct Peer {
    pieces: VecDeque<Vec<u8>>,
    current: Vec<u8>,
}

impl Link for Peer {
    fn rx(&mut self) -> Option<RxFrame<'_>> {
        self.current = self.pieces.pop_front()?;
        Some(RxFrame::new(&self.current))
    }

    fn poll(&mut self, _deadline_us: u32) {}
}

impl LinkTxWorld for Peer {
    /// The world lends no frame buffer, so no value of its handle exists.
    type FrameBuffer = std::convert::Infallible;

    /// Nothing listens: the link only receives.
    fn transmit(&mut self, _bytes: &LinkTxBytesFrameMax) -> TxResult {
        TxResult::Dropped
    }
}

/// The copying driver over a peer that sends `stream`.
pub fn peer(stream: &[u8]) -> Driver<CopyingLinkTx, Peer> {
    Driver::new(Peer {
        pieces: stream.chunks(PIECE).map(<[u8]>::to_vec).collect(),
        current: Vec::new(),
    })
    .expect("the copying body's init is never refused")
}

/// A frame of the link: version, its inverse, the type, the length of the
/// payload after the header, big-endian, and the payload.
fn frame(payload_type: u16, payload: &[u8]) -> Vec<u8> {
    let mut frame = vec![0x5A, 0xA5];
    frame.extend_from_slice(&payload_type.to_be_bytes());
    frame.extend_from_slice(&(payload.len() as u32).to_be_bytes());
    frame.extend_from_slice(payload);
    frame
}

/// The user data of the whole bound every test sends, each byte told apart
/// from its neighbours.
pub fn user_data() -> Vec<u8> {
    (0..BOUND).map(|at| (at % 251) as u8).collect()
}

/// The stream a peer sends: a frame that is alive, user data of the whole
/// bound from the source 0x0E80 to the target 0x07E0, a frame that asks with
/// three bytes no row reads, and a short frame of another bus.
pub fn stream(user_data: &[u8]) -> Vec<u8> {
    let mut data = vec![0x0E, 0x80, 0x07, 0xE0];
    data.extend_from_slice(user_data);
    [
        frame(1, &[]),
        frame(4, &data),
        frame(2, &[9, 9, 9]),
        frame(3, &[0x07, 0xE0, 0x02, 0x10, 0x01]),
    ]
    .concat()
}

/// What the host was handed with one payload: the numbers before it, the
/// bytes, and where they lay.
#[derive(Debug)]
pub struct Handed {
    pub first: u16,
    pub second: u16,
    pub bytes: Vec<u8>,
    pub at: usize,
}

impl Handed {
    pub fn of(first: u16, second: u16, bytes: &[u8]) -> Self {
        Self {
            first,
            second,
            bytes: bytes.to_vec(),
            at: bytes.as_ptr() as usize,
        }
    }
}

/// The host of a machine that performs the duties `put_can`, `forward` and
/// `keep`, which keeps what each call handed it: each test implements its
/// machine's `Actions` for it.
#[derive(Default)]
pub struct Hands {
    pub can: Vec<Handed>,
    pub data: Vec<Handed>,
    pub kept: Vec<Vec<u8>>,
}

/// Run `body` over `engine` on a thread whose stack is half the bound, and
/// hand on its panic. The engine is built in its box before the thread starts:
/// a machine's variable that keeps the user data holds its bound in place, and
/// a construction holds its largest field on the stack once (docs/adr/0175,
/// D2), which the small stack has no room for. Every step runs on it.
pub fn on_a_small_stack<E: Send + 'static>(engine: E, body: fn(E)) {
    let ran = std::thread::Builder::new()
        .name("a stack of half the bound".to_string())
        .stack_size(STACK)
        .spawn(move || body(engine))
        .expect("the thread starts")
        .join();
    if let Err(panic) = ran {
        std::panic::resume_unwind(panic);
    }
}
