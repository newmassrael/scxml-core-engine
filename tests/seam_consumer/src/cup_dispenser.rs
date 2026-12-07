// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The body of the seam `documents/dispenser.scxml` this crate gives, an
//! implementation of [`Dispenser`] over any world. It keeps nothing between
//! two calls and hands each operation to the world below the seam: `dispense`
//! answers what the hopper released, which the world's contract keeps at most
//! what was wanted, as the operation's postcondition asks, and `announce`
//! shows the label it was given.

use crate::generated::dispenser::{Dispenser, DispenserTextLabelMax, DispenserWorld};

/// A cup dispenser: its hopper releases the cups and its display shows the
/// label.
#[derive(Debug, Default)]
pub struct CupDispenser;

impl<W: DispenserWorld> Dispenser<W> for CupDispenser {
    fn dispense(&mut self, world: &mut W, wanted: u16) -> u16 {
        world.release(wanted)
    }

    fn announce(&mut self, world: &mut W, name: &DispenserTextLabelMax) {
        world.show(name);
    }
}
