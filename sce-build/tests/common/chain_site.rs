// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! The number a chain's site is (docs/adr/0225, D7, sixteenth amendment), worked
//! out from what the ADR says and not by the generator a test judges.
#![allow(dead_code)]

use sha2::{Digest, Sha256};

/// The first 32 bits of the SHA-256 of `<codec>.<field>`, the high byte first.
pub fn number(codec: &str, field: &str) -> u32 {
    let digest = Sha256::digest(format!("{codec}.{field}"));
    u32::from_be_bytes([digest[0], digest[1], digest[2], digest[3]])
}
