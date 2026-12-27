// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! Embeds the digest of the sources that generate
//! (`SCE_GENERATOR_SOURCE_DIGEST`): what a manifest, a diagnostic record and the
//! key of an action name the generator by. The digest of the whole program, its
//! judges among it, is the script of `sce-build`'s, for the crate that is
//! compiled again when one of those changes (docs/adr/0245, D5).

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

use build_support::{embed_source_digest, keep_instructions, package_root};
use generator_witness::Scope;

fn main() {
    embed_source_digest(
        &workspace_root(),
        Scope::Generation,
        "SCE_GENERATOR_SOURCE_DIGEST",
    );
    keep_instructions();
}

/// Workspace root, three levels above this crate.
fn workspace_root() -> PathBuf {
    package_root().join("..").join("..").join("..")
}
