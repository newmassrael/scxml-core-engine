// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The body of the seam `documents/stock.scxml` this crate gives
//! (docs/adr/0170, the amendment of order step 6), an implementation of
//! [`Stock`] over any world.
//!
//! It is declared in docs/formal/seams.json and proved by the harness
//! `sce-codegen formal seams` writes from the seam's contracts: its `reserve`
//! answers at most what was wanted, as the world's `take` does. It keeps the
//! condition that makes the bounded proof a proof of the body (docs/adr/0170,
//! D5): no field, no loop, no decision, and calls of the world alone. The seam
//! has no abstract state, so the abstraction holds the invariant alone, true,
//! and is compiled for the proof alone.

use crate::generated::stock::{Stock, StockWorld};

/// The stock of a shelf: reserves what the world takes off the shelf, and
/// restocks by putting the items back on it.
#[derive(Debug)]
pub struct ShelfStock;

impl<W: StockWorld> Stock<W> for ShelfStock {
    fn reserve(&mut self, world: &mut W, wanted: u16) -> u16 {
        world.take(wanted)
    }

    fn restock(&mut self, world: &mut W, count: u16) {
        world.put(count);
    }
}

#[cfg(kani)]
impl crate::generated::stock::StockAbstraction for ShelfStock {}
