// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! What the formal judges compile in beside their own sources: the modules and
//! the configurations of `docs/formal` a judge lays out for a checker, and the
//! module `Iteration`, each from the copy made here (`checkout_file!` in the
//! core's `lib.rs`).
//!
//! The script stands with the judges and not with the core, so an edited module
//! compiles this crate again and not the one below it (docs/adr/0245, D7).

use std::path::PathBuf;

// Included rather than imported: a build script is its own crate and cannot
// depend on a library of the generator. What this one leaves unused of either
// file is no dead code of it.
#[allow(dead_code)]
mod generator_witness {
    include!("../../src/generator_witness.rs");
}
#[allow(dead_code)]
mod build_support {
    include!("../../src/build_support.rs");
}

use build_support::{copy_checkout_files, keep_instructions, package_root};
use generator_witness::{compiled_in_by_the_judges, compiled_in_files};

fn main() {
    copy_checkout_files(
        &workspace_root(),
        compiled_in_files().filter(|file| compiled_in_by_the_judges(file)),
    );
    keep_instructions();
}

/// Workspace root, three levels above this crate.
fn workspace_root() -> PathBuf {
    package_root().join("..").join("..").join("..")
}
