// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! Embeds the digest of the generator's sources into the binary.
//!
//! # Generator identity
//!
//! The crate version is frozen at `0.1.0` under the pre-1.0 no-versioning
//! rule, so it identifies nothing. The binary names itself by the digest
//! `src/generator_witness.rs` takes of the sources it is compiled from
//! (`SCE_GENERATOR_SOURCE_DIGEST`), and by nothing else this script reads:
//! no commit, no clock, no host name, no environment variable. A build
//! output may carry only what is derived from the inputs that made it, so
//! two builds of the same sources write the same binary whatever commit,
//! worktree or machine they ran at, and a build system that compares
//! artifacts by content keeps the work downstream of a generator that did
//! not change.
//!
//! The commit stood here until 2026-11. It made every commit a new binary
//! (and re-ran this script, and recompiled the crate) when no source of the
//! generator had moved, and it was the wrong identity besides: a build
//! compiles the tree in front of it, uncommitted edits included, so two
//! binaries could agree on the commit and differ in every line the
//! generator runs. `sce-build/tests/generator_source_witness.rs` holds this
//! script to what it may hand the compiler.
//!
//! The digest covers every source of every crate of the generator, so it is
//! taken here, for the topmost of them, and for no crate below (docs/adr/0245,
//! D5): the crate that holds it is compiled again for any change of any of
//! them. What the core compiles in beside its sources is its own script's,
//! `src/build.rs`.

use std::path::PathBuf;

// The witness algorithm is included rather than imported: a build script
// is its own crate and cannot depend on the library it builds. Including
// the one implementation is what makes the two halves of the check —
// embedded here, recomputed by `sce-codegen verify-generator` — provably
// the same function rather than two spellings that must be kept in step.
//
// Wrapped in a module rather than included flat so the file keeps its own
// imports and its header, and so neither side has to avoid names the
// other already uses. The file also answers what only the library asks of a
// checkout (whether it holds the generator's sources), and the one beside it
// makes the copies this script needs none of, so what this script leaves
// unused of either is no dead code of it.
#[allow(dead_code)]
mod generator_witness {
    include!("src/generator_witness.rs");
}
#[allow(dead_code)]
mod build_support {
    include!("src/build_support.rs");
}

use build_support::{instruct, keep_instructions, package_root, watch};
use generator_witness::{digest_hex, witness_paths, DIGEST_UNAVAILABLE};

fn main() {
    emit_source_digest();
    // The level this package is built at, which a test that measures the stack
    // of the generator reads its figure by.
    let level = std::env::var("OPT_LEVEL").expect("cargo says the level it builds at");
    instruct(format!("cargo:rustc-env=SCE_BUILD_OPT_LEVEL={level}"));
    keep_instructions();
}

/// Workspace root, one level above this crate.
fn workspace_root() -> PathBuf {
    package_root().join("..")
}

/// Embed the content witness described in `src/generator_witness.rs`.
///
/// Absence is a supported build shape, not a failure: a vendored crate has
/// no workspace `Cargo.lock` beside it, and refusing to compile there would
/// break consumers to serve a check that only this repository's build
/// system runs. The sentinel is a distinct value rather than a plausible
/// digest, so `verify-generator` reports "cannot be checked" instead of
/// reporting drift it never measured.
fn emit_source_digest() {
    let root = workspace_root();
    match digest_hex(&root) {
        Ok(digest) => {
            instruct(format!(
                "cargo:rustc-env=SCE_GENERATOR_SOURCE_DIGEST={digest}"
            ));
            // One watch per file. A watch on the directory would move only
            // when a file is added or removed, leaving the embedded digest
            // describing a tree that had since been edited — and a stale
            // digest makes the check refuse a generator that is current,
            // which is the failure the reverted mtime attempt shipped.
            match witness_paths(&root) {
                Ok(paths) => {
                    for path in paths {
                        watch(&path);
                    }
                }
                Err(e) => panic!("witness digest succeeded but its path list did not: {e}"),
            }
        }
        Err(e) => {
            instruct(format!(
                "cargo:rustc-env=SCE_GENERATOR_SOURCE_DIGEST={DIGEST_UNAVAILABLE}"
            ));
            instruct(format!("cargo:warning=sce-build: generator source witness unavailable ({e}); `sce-codegen verify-generator` cannot check this binary"));
        }
    }
}
