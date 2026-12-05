// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The body of the pure seam `documents/measure.scxml` this crate gives
//! (docs/adr/0170, the amendment in order step 7), an implementation of
//! [`Measure`] over any world.
//!
//! The seam has no abstract state and no world, so each operation is a
//! function of its arguments. It is declared in docs/formal/seams.json and
//! judged twice from the seam's contracts by `sce-codegen formal seams`: by
//! the Kani harness, and by Verus against the specification written of it,
//! each operation a function of its parameters whose body is the block
//! below as written. A block reads its arguments alone, never `self` nor the
//! world. The abstraction holds the invariant alone, true, and is compiled
//! for the proof alone.

use crate::generated::measure::{Measure, MeasureWorld};

/// A ruler: the distance between two marks, and the sum of two bytes.
#[derive(Debug)]
pub struct Ruler;

impl<W: MeasureWorld> Measure<W> for Ruler {
    fn span(&mut self, _world: &mut W, low: u16, high: u16) -> u16 {
        high - low
    }

    fn total(&mut self, _world: &mut W, a: u8, b: u8) -> u16 {
        a as u16 + b as u16
    }
}

#[cfg(kani)]
impl crate::generated::measure::MeasureAbstraction for Ruler {}
