// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The body of the seam `documents/badge.scxml` this crate gives
//! (docs/adr/0170, the amendment for a C11 body that holds a text), an
//! implementation of [`Badge`] over any world.
//!
//! It is declared in docs/formal/seams.json and proved by the harness
//! `sce-codegen formal seams` writes from the seam's contracts: its `issue`
//! holds the name it is given and hands the world's display that name, and its
//! `read` answers the name held. It keeps the condition that makes the bounded
//! proof a proof of the body (docs/adr/0170, D5): one field, the text it holds,
//! no loop, no decision, and calls of the world alone. Its state stands for the
//! abstract state as it is, so the abstraction is a copy of the field, compiled
//! for the proof alone. The same seam has a body in C11,
//! `c11/badge.c`, proved against the same contracts by CBMC.

use crate::generated::badge::{Badge, BadgeText8, BadgeWorld};

/// A badge: the name of its holder, which a display shows; by default no
/// name, the abstract state's initial one.
#[derive(Debug, Default)]
pub struct IssuedBadge {
    holder: BadgeText8,
}

impl<W: BadgeWorld> Badge<W> for IssuedBadge {
    fn issue(&mut self, world: &mut W, name: &BadgeText8) {
        self.holder.clone_from(name);
        world.show(&self.holder);
    }

    fn read(&mut self, _world: &mut W) -> BadgeText8 {
        self.holder.clone()
    }
}

#[cfg(kani)]
impl crate::generated::badge::BadgeAbstraction for IssuedBadge {
    fn abstract_state(&self) -> crate::generated::badge::BadgeState {
        crate::generated::badge::BadgeState {
            holder: self.holder.clone(),
        }
    }
}
