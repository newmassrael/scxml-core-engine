// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! What the specs tests share: the stand-ins of `sce_specs::testing`, a folder of their own, the
//! generator of this checkout, and what a test does with a check it could not run.

#![allow(dead_code)]

use std::path::{Path, PathBuf};
use std::process::Command;

pub use sce_specs::testing::*;

/// How every test of this repository gives a check up: a skip, or a failure in a run that claims its
/// tools (`SCE_REQUIRE_TOOLS`).
#[path = "../../../sce-build/crates/toolchain/src/skip.rs"]
mod skip;

pub use skip::skipped;

/// A fresh, empty folder under the build's temporary directory, named for the test that asked
/// and unique to this run.
pub fn scratch(label: &str) -> PathBuf {
    scratch_in(Path::new(env!("CARGO_TARGET_TMPDIR")), label)
}

/// `sce_specs::testing::while_the_pointer_cannot_move`, and the check given up where this user is
/// not one it can be shown to. That is the lane's to repair (run it as another user), and not the
/// case's.
#[cfg(unix)]
pub fn while_the_pointer_cannot_move<T>(spec_dir: &Path, save: impl FnOnce() -> T) -> Option<T> {
    let outcome = sce_specs::testing::while_the_pointer_cannot_move(spec_dir, save);
    if outcome.is_none() {
        skipped(
            "this case needs a user that a read-only folder stops; the run is root, or has its \
             rights over files",
        );
    }
    outcome
}

/// The generator of this checkout: the one `SCE_CODEGEN` names, else the `sce-codegen` cargo built
/// where it built this test. The check is given up where there is none.
///
/// Which sources it was built from is asked of the program (`verify-generator`), and a yes is the
/// only answer taken: a file that lies where a generator would may be of another checkout or of
/// these sources before an edit, and what it draws says nothing of this tree.
///
/// # Panics
///
/// When `SCE_CODEGEN` names a generator that does not run or is of other sources: the run asked for
/// that one.
pub fn generator_of_this_checkout() -> Option<PathBuf> {
    let named = std::env::var_os("SCE_CODEGEN")
        .filter(|value| !value.is_empty())
        .map(PathBuf::from);
    let Some(program) = named.clone().or_else(built_with_this_test) else {
        skipped(
            "no generator: SCE_CODEGEN names none, and none is built beside this test \
             (cargo build --bin sce-codegen --features cli -p sce-build)",
        );
        return None;
    };
    let checkout = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("this package lies in the checkout");
    let asked = Command::new(&program)
        .arg("verify-generator")
        .arg("--root")
        .arg(checkout)
        .output()
        .unwrap_or_else(|e| panic!("run {}: {e}", program.display()));
    if asked.status.success() {
        return Some(program);
    }
    let why = format!(
        "{} does not answer for this checkout's sources: {}",
        program.display(),
        String::from_utf8_lossy(&asked.stderr).trim()
    );
    assert!(named.is_none(), "the generator SCE_CODEGEN names: {why}");
    skipped(&why);
    None
}

/// The `sce-codegen` in the directory cargo built this test into, or in one above it: a test binary
/// lies below the profile's directory, and how far below is cargo's to change.
fn built_with_this_test() -> Option<PathBuf> {
    let name = format!("sce-codegen{}", std::env::consts::EXE_SUFFIX);
    std::env::current_exe()
        .ok()?
        .ancestors()
        .skip(1)
        .map(|dir| dir.join(&name))
        .find(|program| program.is_file())
}
