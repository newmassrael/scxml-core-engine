// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The body of the seam `documents/tx_slot.scxml` this crate gives
//! (docs/adr/0170, the amendment in order step 5), an implementation of
//! [`TxSlot`] over any world: the four functions of a network stack's
//! driver, `acquire`, `storage`, `send` and `abort`, as a library seam
//! judges them.
//!
//! It is declared in docs/formal/seams.json and proved by the harness
//! `sce-codegen formal seams` writes from the seam's contracts: its `acquire`
//! holds the slot the pool lent, and its `storage`, `send` and `abort` hand
//! the world that slot and answer `refused` exactly where the pool says the
//! slot is not the driver's. The book of which slot is lent is the pool's, in
//! the world, so the body decides nothing by its own state: it keeps the
//! condition that makes the bounded proof a proof of the body (docs/adr/0170,
//! D5), one field of the seam's type, no loop, decisions on the world's
//! answers alone, and no call but the world's. Its field is the abstract
//! state, so the abstraction copies it, compiled for the proof alone.

use crate::generated::slot_outcome::SlotOutcome;
use crate::generated::tx_slot::{TxSlot, TxSlotWorld};

/// The transmit side of a network stack's driver: the slot it was last lent,
/// which it writes, sends or gives back through the pool that lent it; by
/// default slot 0, the abstract state's initial one.
#[derive(Debug, Default)]
pub struct LentTxSlot {
    /// The slot the pool last lent the driver.
    held: u32,
}

impl<W: TxSlotWorld> TxSlot<W> for LentTxSlot {
    fn acquire(&mut self, world: &mut W) -> SlotOutcome {
        let granted = world.lend();
        self.held = world.which();
        if granted {
            SlotOutcome::Done
        } else {
            SlotOutcome::Refused
        }
    }

    fn storage(&mut self, world: &mut W) -> u16 {
        world.capacity(self.held)
    }

    fn send(&mut self, world: &mut W, length: u16) -> SlotOutcome {
        if world.transmit(self.held, length) {
            SlotOutcome::Done
        } else {
            SlotOutcome::Refused
        }
    }

    fn abort(&mut self, world: &mut W) -> SlotOutcome {
        let returned = world.release(self.held);
        if returned {
            SlotOutcome::Done
        } else {
            SlotOutcome::Refused
        }
    }
}

#[cfg(kani)]
impl crate::generated::tx_slot::TxSlotAbstraction for LentTxSlot {
    fn abstract_state(&self) -> crate::generated::tx_slot::TxSlotState {
        crate::generated::tx_slot::TxSlotState { held: self.held }
    }
}
