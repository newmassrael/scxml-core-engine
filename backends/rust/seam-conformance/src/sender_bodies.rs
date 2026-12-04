// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The body of the seam `documents/sender.scxml` this crate gives
//! (docs/adr/0170, the amendment for the first seam written above another),
//! an implementation of [`Sender`] over any world.
//!
//! It is declared in docs/formal/seams.json and proved by the harness
//! `sce-codegen formal seams` writes from the seam's contracts, over a stub of
//! the seam below, `link_tx`, that answers `tx` within its contract: its
//! `send` hands the link the frame once, so the link's count of the frames it
//! has sent moves by one exactly when the answer is sent. It keeps the
//! condition that makes the bounded proof a proof of the body (docs/adr/0170,
//! D5): no field, no loop, a decision on the answer of a world call alone. The
//! seam has no abstract state, so the abstraction holds the invariant alone,
//! true, and is compiled for the proof alone.

use crate::generated::sender::{Sender, SenderBytesFrameMax, SenderWorld};
use crate::generated::tx_result::TxResult;

/// A sender that relays its frame to the link below: sent when the link
/// sent it, dropped otherwise.
#[derive(Debug)]
pub struct RelaySender;

impl<W: SenderWorld> Sender<W> for RelaySender {
    fn send(&mut self, world: &mut W, frame: &SenderBytesFrameMax) -> TxResult {
        match world.link().tx(frame) {
            Ok(TxResult::Sent) => TxResult::Sent,
            _ => TxResult::Dropped,
        }
    }
}

#[cfg(kani)]
impl crate::generated::sender::SenderAbstraction for RelaySender {}
