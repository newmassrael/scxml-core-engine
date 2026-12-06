// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The body of the seam `sce:std/link/link_lend.scxml` this crate gives
//! (docs/adr/0170, the amendment in order step 5), an implementation of
//! [`LinkLend`] over any world, which the pump of a batching link runs
//! ([`crate::batch::LinkInstance::pump`]).
//!
//! It is declared in docs/formal/seams.json and proved by the harness
//! `sce-codegen formal seams` writes from the seam's contracts: its init makes
//! the initial abstract state; its `take` hands the world exactly the range it
//! was lent and holds it while the world reads it, or returns its slot at once;
//! its `complete` asks the world about the oldest range it holds and returns
//! that slot, and no other, once the world reads it no more. It keeps the
//! condition that makes the bounded proof a proof of the body (docs/adr/0170,
//! D5): fields of the seam's types, no loop, decisions on the world's answers
//! alone, and no call but the world's. Its fields are the abstract state, so
//! the abstraction copies them, and the invariant bounds the ring.

use crate::generated::init_outcome::InitOutcome;
use crate::generated::lend_completion::LendCompletionPayload;
use crate::generated::lend_outcome::LendOutcome;
use crate::generated::link_lend::{LinkLend, LinkLendWorld};

/// How many ranges [`LoopbackLinkLend`] holds at once: the ring of the seam's
/// abstract state.
pub const LEND_RING: u32 = 4;

/// The lending driver of a loopback link, which completes later: a range the
/// world answers `held` is kept in a ring, oldest first, and its slot returns
/// to the pool when a later `complete` finds the world done with it; a range
/// the world is done with at once returns at once.
#[derive(Debug)]
pub struct LoopbackLinkLend {
    /// How many ranges the ring holds.
    busy: u32,
    /// Where in the ring the oldest range is.
    first: u32,
    /// The slot of each range held, by its place in the ring.
    slots: [u32; 4],
    /// The generation of each range held, by its place in the ring.
    generations: [u64; 4],
}

impl<W: LinkLendWorld> LinkLend<W> for LoopbackLinkLend {
    fn init(_world: &mut W) -> Result<Self, InitOutcome> {
        Ok(Self {
            busy: 0,
            first: 0,
            slots: [0; 4],
            generations: [0; 4],
        })
    }

    fn ready(&mut self, world: &mut W) -> bool {
        world.accepts() && self.busy < LEND_RING
    }

    fn holds(&mut self, _world: &mut W) -> bool {
        self.busy > 0
    }

    fn take(&mut self, world: &mut W, slot: u32, generation: u64, length: u32) -> LendOutcome {
        let outcome = world.transmit(slot, generation, length);
        if outcome == LendOutcome::Held {
            let at = ((self.first + self.busy) % LEND_RING) as usize;
            self.slots[at] = slot;
            self.generations[at] = generation;
            self.busy += 1;
        } else {
            world.tx_complete(slot, generation);
        }
        outcome
    }

    fn complete(&mut self, world: &mut W) -> LendCompletionPayload {
        let at = self.first as usize;
        let slot = self.slots[at];
        let generation = self.generations[at];
        let outcome = world.finished(slot, generation);
        if outcome != LendOutcome::Held {
            world.tx_complete(slot, generation);
            self.first = (self.first + 1) % LEND_RING;
            self.busy -= 1;
        }
        LendCompletionPayload {
            outcome,
            slot,
            generation,
        }
    }
}

#[cfg(kani)]
impl crate::generated::link_lend::LinkLendAbstraction for LoopbackLinkLend {
    fn abstract_state(&self) -> crate::generated::link_lend::LinkLendState {
        crate::generated::link_lend::LinkLendState {
            busy: self.busy,
            first: self.first,
            slots: self.slots,
            generations: self.generations,
        }
    }

    fn invariant(&self) -> bool {
        self.first < LEND_RING && self.busy <= LEND_RING
    }
}
