// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! What a program that runs a generated C11 machine links beside it: the one
//! engine every C11 machine of a program runs on (docs/adr/0224).
//!
//! A CMake consumer never names these: it links `sce_c_runtime`, whose
//! interface links the engine's library `sce_c_engine`
//! (backends/c/runtime/CMakeLists.txt). The suites that compile a generated
//! machine into a program with `cc` directly have no target to link, so they
//! ask here, as the C++ suites ask `cpp_engine` for their include
//! directories. The engine's sources are read off its directory, so a unit
//! added to the library is linked by every suite without a list here to keep.

#![allow(dead_code)]

use std::path::{Path, PathBuf};

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("sce-build has a parent directory")
        .to_path_buf()
}

/// The engine's translation units, in name order: what a program that links
/// a generated `<machine>_sm.c` compiles beside it.
pub fn engine_sources() -> Vec<PathBuf> {
    let directory = repo_root().join("backends/c/runtime/engine");
    let mut sources: Vec<PathBuf> = std::fs::read_dir(&directory)
        .unwrap_or_else(|error| panic!("read {}: {error}", directory.display()))
        .map(|entry| entry.expect("an entry of the engine's directory").path())
        .filter(|path| path.extension().is_some_and(|extension| extension == "c"))
        .collect();
    sources.sort();
    assert!(
        !sources.is_empty(),
        "{} holds the C11 engine's sources, and none was found",
        directory.display()
    );
    sources
}
