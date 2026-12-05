// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The body of the seam `documents/label.scxml` this crate gives
//! (docs/adr/0170, the amendment for a call that carries a byte string and a
//! text), an implementation of [`Label`] over any world.
//!
//! It is declared in docs/formal/seams.json and proved by the harness
//! `sce-codegen formal seams` writes from the seam's contracts: its `title`
//! answers a title at least as long as the name, as the world's `print` does.
//! It keeps the condition that makes the bounded proof a proof of the body
//! (docs/adr/0170, D5): no field, no loop, no decision, and calls of the world
//! alone, each text and byte string handed on by reference as it was lent. The
//! seam has no abstract state, so the abstraction holds the invariant alone,
//! true, and is compiled for the proof alone.

use crate::generated::label::{Label, LabelBytes4, LabelText16, LabelText8, LabelWorld};

/// A label made at a desk: titled by the world's printer, scanned by its
/// reader, and filed in its cabinet.
#[derive(Debug)]
pub struct PrintedLabel;

impl<W: LabelWorld> Label<W> for PrintedLabel {
    fn title(&mut self, world: &mut W, name: &LabelText8, code: &LabelBytes4) -> LabelText16 {
        world.print(name, code)
    }

    fn scan(&mut self, world: &mut W, name: &LabelText8) -> LabelBytes4 {
        world.read(name)
    }

    fn file(&mut self, world: &mut W, title: &LabelText16, code: &LabelBytes4) {
        world.put(title, code);
    }
}

#[cfg(kani)]
impl crate::generated::label::LabelAbstraction for PrintedLabel {}
