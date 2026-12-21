// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A seam a statechart calls, and a body of it that is proved (docs/adr/0170,
//! the amendment of order step 6); and a pure seam, and a body of it that is
//! proved and specified (the amendment in order step 7).
//!
//! The seam is `documents/stock.scxml`: a shelf below it, an operation that
//! reserves what is wanted of the shelf and answers what it gave, and one that
//! puts items back. Its Rust unit is generated into [`generated`], committed as
//! the tree `seam-conformance` (tools/codegen/trees/seam-conformance.toml),
//! which the regeneration step of that name writes. The body this crate gives
//! is [`stock_bodies::ShelfStock`], declared in docs/formal/seams.json and
//! proved against the seam's contracts by its Kani harness
//! (`sce-codegen formal seams`).
//!
//! The pure seam is `documents/measure.scxml`: no abstract state and no
//! world, an operation that answers the distance between two marks and one
//! that adds two bytes. Its unit is generated beside the first. Its body,
//! [`measure_bodies::Ruler`], is declared in docs/formal/seams.json too, and
//! is judged by its Kani harness and by Verus against the specification the
//! generator writes from the same contracts.
//!
//! The statechart `documents/shop.scxml` calls both operations. sce-rust-tests
//! generates its machine beside this crate's unit of the seam
//! (tools/codegen/trees/rust-integration.toml) and runs it over the proved
//! body, through the checked caller the unit generates.
//!
//! The seam `documents/sender.scxml` is written above the standard library's
//! `link_tx` (docs/adr/0170, the amendment for the first seam written above
//! another): its operation `send` hands the link one frame and promises that
//! the link's count of the frames it has sent moves by exactly that one. Its
//! unit is generated into [`generated`] beside the units of `link_tx` and of
//! the enumerations both import, and the body this crate gives,
//! [`sender_bodies::RelaySender`], is declared and proved as `ShelfStock` is,
//! over a stub of the seam below that answers within its contract.
//!
//! The seam `documents/label.scxml` takes and answers a text and a byte string
//! (docs/adr/0170, the amendment for a call that carries a byte string and a
//! text): a statechart passes each to it and takes each back. The body this
//! crate gives, [`label_bodies::PrintedLabel`], is declared and proved as
//! `ShelfStock` is, and the statechart `documents/desk.scxml` calls each of
//! its operations, which sce-rust-tests runs over it as it runs
//! `documents/shop.scxml`.
//!
//! The seam `documents/meter.scxml` takes and answers a byte string that may
//! be absent (docs/adr/0212, the order of work, step 6), and the statechart
//! `documents/gauge.scxml` calls each of its operations, which sce-rust-tests
//! runs over the bodies its test gives: no proof holds a body of it yet.
//!
//! The seam `documents/badge.scxml` holds a text in its abstract state and its
//! world state (docs/adr/0170, the amendment for a C11 body that holds a
//! text). It has two bodies proved against its contracts: this crate's,
//! [`badge_bodies::IssuedBadge`], by Kani, and `c11/badge.c` beside the
//! crate's sources, by CBMC, against its C11 header, which the tree generates
//! into `c11/generated`.
//!
//! The seam `documents/tx_slot.scxml` is a library seam of a consumer's
//! (docs/adr/0170, D8 and the amendment in order step 5): the four functions
//! of a network stack's driver that acquire its transmit slot, measure it,
//! send it and give it back, with the contracts their one-line statements
//! give, each answering `refused` where its precondition does not hold. Its
//! body, [`tx_slot_bodies::LentTxSlot`], holds the slot the pool lent and
//! no book of its own, and is declared and proved as `ShelfStock` is.

#![no_std]

pub mod generated;

pub mod badge_bodies;
pub mod label_bodies;
pub mod measure_bodies;
pub mod sender_bodies;
pub mod stock_bodies;
pub mod tx_slot_bodies;
