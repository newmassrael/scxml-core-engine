// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! The `cmake` a suite configures a project of its own with.
//!
//! Some properties of the tree's CMake modules are what a configure does and
//! not what its text says, so those suites run one. Each asked for `cmake` by
//! itself and printed a note where there was none, which a lane that lost it
//! would have read as a pass.

#![allow(dead_code)]

use std::path::PathBuf;
use std::process::Command;

use sce_build::toolchain;

/// The release the tree's own CMake modules ask for, which a probe project
/// that includes one states too.
const LEAST: (u32, u32) = (3, 20);

/// The `cmake` here, where it is of [`LEAST`] or a later release. Where it is
/// not, the check that would `purpose` is given up through
/// [`toolchain::skipped`], which fails it in a run that requires its tools.
pub fn cmake_or_skip(purpose: &str) -> Option<PathBuf> {
    let cmake = toolchain::require_or_skip("cmake", purpose)?;
    let out = Command::new(&cmake)
        .arg("--version")
        .output()
        .unwrap_or_else(|e| panic!("run {}: {e}", cmake.display()));
    let said = String::from_utf8_lossy(&out.stdout);
    let version = release(&said).unwrap_or_else(|| {
        panic!(
            "{} --version names no release:\n{said}{}",
            cmake.display(),
            String::from_utf8_lossy(&out.stderr)
        )
    });
    if version < LEAST {
        toolchain::skipped(&format!(
            "the check that would {purpose}: {} is {}.{}, and it takes {}.{} or later",
            cmake.display(),
            version.0,
            version.1,
            LEAST.0,
            LEAST.1
        ));
        return None;
    }
    Some(cmake)
}

/// The release `cmake --version` states on its first line.
fn release(said: &str) -> Option<(u32, u32)> {
    let mut parts = said
        .lines()
        .next()?
        .strip_prefix("cmake version ")?
        .split('.');
    Some((parts.next()?.parse().ok()?, parts.next()?.parse().ok()?))
}
