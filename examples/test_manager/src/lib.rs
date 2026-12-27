// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! An example of a test manager: it runs the test cases of a generated test suite,
//! each in a process of its own, by the protocol `sce-test-run.v1`
//! (docs/adr/0247), and says how each ended.
//!
//! It takes no crate of SCE. All it knows of a suite the suite's program says, and
//! all it knows of the protocol are the wire schemas and docs/adr/0247, so it runs
//! the program of any backend, and a manager in another language does what these
//! modules do:
//!
//! - [`reader`] reads one stream of frames and concludes what it says, and nothing
//!   where it does not say it (D7);
//! - [`process`] starts the program, writes the request, stops the run, and ends
//!   whatever the program leaves behind (D5, D13);
//! - [`documents`] puts the test log and the trace together from the frames (D8);
//! - [`campaign`] asks what the suite holds, has the values it needs judged at
//!   once, and runs the test cases (D3, D4);
//! - [`report`] says how each ended.

pub mod campaign;
mod canonical;
pub mod documents;
pub mod process;
pub mod reader;
pub mod report;
