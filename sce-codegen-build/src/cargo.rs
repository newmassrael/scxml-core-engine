// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! What a build script reads from Cargo and tells it.

use std::path::{Path, PathBuf};

use crate::Error;

/// The value of a variable Cargo gives a build script (`OUT_DIR`,
/// `CARGO_MANIFEST_DIR`), as a path; refused when it is not set, which is a
/// process that is no build script.
pub fn build_variable(name: &'static str) -> Result<PathBuf, Error> {
    std::env::var_os(name)
        .map(PathBuf::from)
        .ok_or(Error::NotABuildScript(name))
}

/// Tell Cargo to run the build script again when any of `paths` changes: a
/// file when it is written, a directory when anything under it is.
pub fn rerun_if_changed<I, P>(paths: I)
where
    I: IntoIterator<Item = P>,
    P: AsRef<Path>,
{
    for instruction in rerun_if_changed_instructions(paths) {
        println!("{instruction}");
    }
}

/// The lines [`rerun_if_changed`] prints for `paths`, one `cargo:` instruction
/// each, for a caller that says what it told Cargo as well as telling it.
pub(crate) fn rerun_if_changed_instructions<I, P>(paths: I) -> Vec<String>
where
    I: IntoIterator<Item = P>,
    P: AsRef<Path>,
{
    paths
        .into_iter()
        .map(|path| format!("cargo:rerun-if-changed={}", path.as_ref().display()))
        .collect()
}
