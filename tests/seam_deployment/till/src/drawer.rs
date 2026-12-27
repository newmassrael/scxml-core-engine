// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The body of the seam `documents/till.scxml`, which `seams.json` declares. The seam
//! is pure, so each operation reads its arguments alone.

use crate::generated::till::{Till, TillWorld};

/// The drawer a server counts with.
#[derive(Debug)]
pub struct Drawer;

impl<W: TillWorld> Till<W> for Drawer {
    fn due(&mut self, _world: &mut W, fare: u8, fee: u8) -> u16 {
        fare as u16 + fee as u16
    }

    fn change(&mut self, _world: &mut W, paid: u16, owed: u16) -> u16 {
        paid - owed
    }
}

#[cfg(kani)]
impl crate::generated::till::TillAbstraction for Drawer {}
