// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The first bodies of the seam `sce:std/link/link_tx.scxml` (docs/adr/0170,
//! the amendment of order step 3, item 13), each an implementation of
//! [`LinkTx`] over any world, which a [`crate::Driver`] runs.
//!
//! Each is declared in docs/formal/seams.json and proved by the harness
//! `sce-codegen formal seams` writes from the seam's contracts: its init makes
//! the initial abstract state, and its `tx` answers `sent` exactly when the
//! world sent the frame, and `dropped` exactly when the world sent nothing
//! new. Each keeps the condition that makes the bounded proof a proof of the
//! body (docs/adr/0170, D5): fields of the seam's types, loops of constant
//! bound, decisions on the world's answers alone and calls of a closed list.
//! Each state stands for the abstract state `open`, which no operation of the
//! seam closes, so the abstraction is the initial state and is compiled for
//! the proof alone.

use crate::generated::init_outcome::InitOutcome;
use crate::generated::link_tx::{LinkTx, LinkTxBytesFrameMax, LinkTxWorld};
use crate::generated::tx_result::TxResult;

/// How many times [`BlockingLinkTx`] hands the world a frame before it
/// answers `dropped`.
pub const BLOCKING_TRIES: u32 = 3;

/// The transmit of `StubLink`, which `std` compiles: hands the world the frame as given and
/// answers what the world answered.
#[derive(Debug)]
pub struct PassThroughLinkTx;

impl<W: LinkTxWorld> LinkTx<W> for PassThroughLinkTx {
    fn init(_world: &mut W) -> Result<Self, InitOutcome> {
        Ok(Self)
    }

    fn tx(&mut self, world: &mut W, frame: &LinkTxBytesFrameMax) -> TxResult {
        world.transmit(frame)
    }
}

#[cfg(kani)]
impl crate::generated::link_tx::LinkTxAbstraction for PassThroughLinkTx {
    fn abstract_state(&self) -> crate::generated::link_tx::LinkTxState {
        crate::generated::link_tx::LinkTxState::initial()
    }
}

/// The transmit of a loopback copying driver: stages a copy of the frame in a
/// buffer of its own and hands the world the copy, so the caller's frame is
/// free again whatever the world does with what it was handed.
#[derive(Debug)]
pub struct CopyingLinkTx {
    staged: LinkTxBytesFrameMax,
}

impl<W: LinkTxWorld> LinkTx<W> for CopyingLinkTx {
    fn init(_world: &mut W) -> Result<Self, InitOutcome> {
        Ok(Self {
            staged: LinkTxBytesFrameMax::new(),
        })
    }

    fn tx(&mut self, world: &mut W, frame: &LinkTxBytesFrameMax) -> TxResult {
        self.staged.clone_from(frame);
        world.transmit(&self.staged)
    }
}

#[cfg(kani)]
impl crate::generated::link_tx::LinkTxAbstraction for CopyingLinkTx {
    fn abstract_state(&self) -> crate::generated::link_tx::LinkTxState {
        crate::generated::link_tx::LinkTxState::initial()
    }
}

/// The consumer's `send_blocking`: hands the world the frame up to
/// [`BLOCKING_TRIES`] times, answers `sent` at the first try the world sends
/// and `dropped` when it dropped every one, so with no peer it answers
/// `dropped` and the caller is never held longer than those tries.
#[derive(Debug)]
pub struct BlockingLinkTx;

impl<W: LinkTxWorld> LinkTx<W> for BlockingLinkTx {
    fn init(_world: &mut W) -> Result<Self, InitOutcome> {
        Ok(Self)
    }

    fn tx(&mut self, world: &mut W, frame: &LinkTxBytesFrameMax) -> TxResult {
        for _ in 0..BLOCKING_TRIES {
            if world.transmit(frame) == TxResult::Sent {
                return TxResult::Sent;
            }
        }
        TxResult::Dropped
    }
}

#[cfg(kani)]
impl crate::generated::link_tx::LinkTxAbstraction for BlockingLinkTx {
    fn abstract_state(&self) -> crate::generated::link_tx::LinkTxState {
        crate::generated::link_tx::LinkTxState::initial()
    }
}
