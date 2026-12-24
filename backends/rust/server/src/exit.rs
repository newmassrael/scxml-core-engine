// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! What the exit status of a generated server says, in the numbers of `sysexits.h`, so that a
//! service manager can tell a server that will not start whatever it does (do not start it again)
//! from one that could not take its port this time (start it again).

use std::fmt;

/// The server stopped as it was told.
pub const OK: u8 = 0;
/// The command line was not the one argument the program takes.
pub const USAGE: u8 = 2;
/// A listening address could not be taken (in use, or not this machine's), or a listener failed:
/// it may be free later.
pub const UNAVAILABLE: u8 = 69;
/// The program could not run its own machinery (its runtime, a pool built from its own tables).
pub const SOFTWARE: u8 = 70;
/// The store could not be opened or read.
pub const IO_ERROR: u8 = 74;
/// The configuration, a key or a certificate is wrong or cannot be read: an operator must change
/// something before it starts.
pub const CONFIG: u8 = 78;

/// Why a server did not start, or ended by itself: the status it exits with and what it says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Refusal {
    status: u8,
    text: String,
}

impl Refusal {
    /// A refusal that exits with `status`, for the reason `text`.
    pub fn new(status: u8, text: impl Into<String>) -> Self {
        Self {
            status,
            text: text.into(),
        }
    }

    /// The status the program exits with.
    pub fn status(&self) -> u8 {
        self.status
    }

    /// What the program says.
    pub fn text(&self) -> &str {
        &self.text
    }
}

impl fmt::Display for Refusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.text)
    }
}

impl std::error::Error for Refusal {}
