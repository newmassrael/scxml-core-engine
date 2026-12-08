// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A crate whose statechart calls a seam of its own (docs/SCE_SEAMS.md,
//! sections 3 to 5). The build script generated the machine of
//! `documents/kiosk.scxml` and the unit of the seam `documents/dispenser.scxml`
//! it imports; the crate gives the seam's body, [`cup_dispenser::CupDispenser`],
//! and a deployment hands the machine a checked caller of that body over its
//! world (`tests/the_kiosk_serves_through_its_dispenser.rs`). It generated as
//! well the machine of `documents/signer.scxml`, which calls the standard seam
//! `sce:std/crypto/mac.scxml`, and the units of that seam, its record and its
//! enumeration; the crate gives that seam's body too,
//! [`keystore_mac::KeystoreMac`]
//! (`tests/the_signer_tags_through_the_standard_mac_seam.rs`). Its third
//! machine, of `documents/login.scxml`, signs a person in through an identity
//! provider by the standard seam `sce:std/auth/identity.scxml`
//! (docs/adr/0212), whose body the crate gives as
//! [`host_identity::HostIdentity`]; the world below it is the host's, and the
//! provider double of
//! `tests/a_person_signs_in_through_the_standard_identity_seam.rs` stands in
//! for it.

/// The units the build script generated: the machines `kiosk_sm`,
/// `signer_sm` and `login_sm`, the seams `dispenser`, `mac` and `identity`,
/// and the records and the enumerations of the standard seams (`mac_tagged`
/// and `mac_outcome`; `identity_begun`, `identity_finished`,
/// `identity_begin_outcome` and `identity_finish_outcome`), each of which a
/// unit names as its sibling (`super::dispenser`), so all are declared in one
/// module.
pub mod generated {
    include!(concat!(env!("OUT_DIR"), "/generated.rs"));
}

pub mod cup_dispenser;
pub mod host_identity;
pub mod keystore_mac;
