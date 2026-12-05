// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The work of maintaining a view (docs/adr/0151, D4): the rows each operator
//! reads from its state and the rows it writes to its output. D4 states it per
//! class of operator, never of the size of the tables outside recursion, and a
//! test holds a circuit to it; a deployment's metrics report it
//! (docs/adr/0109, D16).

/// Rows read from an operator's state and rows written to its output, summed
/// over the operators of a circuit since it was made.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ViewWork {
    pub read: u64,
    pub written: u64,
}

impl ViewWork {
    /// `rows` more rows read from an operator's state.
    pub fn count_read(&mut self, rows: u64) {
        self.read += rows;
    }

    /// `rows` more rows written to an operator's output.
    pub fn count_written(&mut self, rows: u64) {
        self.written += rows;
    }

    /// The work of this circuit and of `other`, a circuit it holds (a view it
    /// reads, docs/adr/0151, D3), together.
    pub fn plus(self, other: ViewWork) -> ViewWork {
        ViewWork {
            read: self.read + other.read,
            written: self.written + other.written,
        }
    }

    /// The work done since `earlier`, a reading of the same circuit before
    /// this one.
    pub fn since(self, earlier: ViewWork) -> ViewWork {
        ViewWork {
            read: self.read - earlier.read,
            written: self.written - earlier.written,
        }
    }
}
