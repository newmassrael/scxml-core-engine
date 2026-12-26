// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// What a test that drives another language through a C ABI does where that language is not here: it
// gives the lane up through the one helper every test of this repository gives a check up by
// (sce-build/crates/toolchain/src/skip.rs), which fails it in a run that claims its tools (`SCE_REQUIRE_TOOLS`).
//
// A test file includes this one by path (`#[path = ...] mod lane_tool;`), so the packages whose tests
// have such lanes share one answer without a crate of their own.

use std::process::Command;

#[path = "../../../sce-build/crates/toolchain/src/skip.rs"]
mod skip;

pub use skip::skipped;

/// Whether `tool` answers `version_flag`. Where it does not, the lane that would run it is given up.
///
/// # Panics
///
/// When it does not and the run claims its tools.
pub fn have(tool: &str, version_flag: &str) -> bool {
    let present = Command::new(tool)
        .arg(version_flag)
        .output()
        .is_ok_and(|output| output.status.success());
    if !present {
        skipped(&format!("`{tool}` is missing"));
    }
    present
}
