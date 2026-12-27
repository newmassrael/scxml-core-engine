// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! What a test reads of a decision record (`docs/adr`).
//!
//! One source for the unit tests of each crate of the generator that holds the
//! documents a record amends to it, which include this file by path.

/// The bullets of the header of `record`, the text before its first section, each with its
/// continuation lines joined to it by one space.
pub fn header_bullets(record: &str) -> Vec<String> {
    let mut bullets: Vec<String> = Vec::new();
    for line in record.lines().take_while(|line| !line.starts_with("## ")) {
        if line.starts_with("- ") {
            bullets.push(line.to_string());
        } else if let (Some(bullet), true) = (bullets.last_mut(), line.starts_with("  ")) {
            bullet.push(' ');
            bullet.push_str(line.trim());
        }
    }
    bullets
}
