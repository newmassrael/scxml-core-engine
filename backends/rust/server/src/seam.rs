// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! What a deployment brings a seam (docs/adr/0170; docs/adr/0238, D1): the body, a library type of
//! its own, and the world below it, which the server opens once at its start from the values its
//! configuration states for the seam.

use std::sync::OnceLock;
use std::time::Instant;

use sce_rust_runtime::json::Value;

/// The world below a seam, as a server opens it: once, at its start, from the seam's member of the
/// configuration's `seams`. Each session's machine calls its body over a clone of what was opened,
/// so a world that holds a connection holds it behind a handle its clones share.
///
/// The values are configuration and never a decision (docs/adr/0238, D1): where the other system
/// is, and where the secret it is reached with is kept.
pub trait SeamWorld: Clone + Send + Sync + 'static {
    /// The world the configuration's `values` describe, `null` when it states none for the seam;
    /// or why they describe none, which refuses the server's start.
    fn open(values: &Value) -> Result<Self, String>;
}

/// The clock a seam's checked caller times its calls by, in microseconds from this process's first
/// reading of it.
pub fn call_clock_us() -> u64 {
    static ORIGIN: OnceLock<Instant> = OnceLock::new();
    let elapsed = ORIGIN.get_or_init(Instant::now).elapsed();
    u64::try_from(elapsed.as_micros()).unwrap_or(u64::MAX)
}
