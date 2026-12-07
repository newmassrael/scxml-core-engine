// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A crate whose statechart calls a seam of its own (docs/SCE_SEAMS.md,
//! sections 3 to 5). The build script generated the machine of
//! `documents/kiosk.scxml` and the unit of the seam `documents/dispenser.scxml`
//! it imports; the crate gives the seam's body, [`cup_dispenser::CupDispenser`],
//! and a deployment hands the machine a checked caller of that body over its
//! world (`tests/the_kiosk_serves_through_its_dispenser.rs`).

/// The units the build script generated: the machine `kiosk_sm` and the seam
/// `dispenser`, which the machine names as its sibling (`super::dispenser`),
/// so both are declared in one module.
pub mod generated {
    include!(concat!(env!("OUT_DIR"), "/generated.rs"));
}

pub mod cup_dispenser;
