// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The directory a test lays its files out in.
//!
//! The files of a group are one process (`tests/groups`), so a name made of a label and the
//! process is not a test's own: two files that both say `"machine"` would clear each other's
//! directory. The number counted here is the process's, whichever file asks.

#![allow(dead_code)]

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

static MADE: AtomicU64 = AtomicU64::new(0);

/// A new and empty directory, named by `label`, that no other call of any process is given.
pub fn directory(label: &str) -> PathBuf {
    let number = MADE.fetch_add(1, Ordering::Relaxed);
    let directory = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("{label}-{}-{number}", std::process::id()));
    // A process id is used again, and the run that had it may have left its directory.
    let _ = std::fs::remove_dir_all(&directory);
    std::fs::create_dir_all(&directory).expect("make a scratch directory");
    directory
}
