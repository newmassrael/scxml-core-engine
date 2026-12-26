// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// sce-gen-toolchain — the programs of others the generator runs
// (docs/adr/0245): where one is found on this machine, and what a test does
// with a check it cannot run without one. It stands below the core and names
// nothing of the generator. The core gives both modules on, so a path
// `sce_build::toolchain::x` names what it always named, and a test that needs a
// compiler and no document links this crate alone.

// This is an internal crate of the generator, and its documentation is built with
// `--document-private-items`: a link to a private item is navigation its
// readers follow, not a broken link. The package takes its lints from the
// workspace (`[lints] workspace = true`), so this attribute is the one place
// the crate can say so.
#![allow(rustdoc::private_intra_doc_links)]

// What a test does with a check it could not run: a skip, or a failure where
// the lane claims its tools. See [`skip::skipped`].
pub mod skip;
// Discovery of the external toolchain binaries the generated-code
// verification harness compiles with. Searches beyond `PATH` because a
// tool it cannot find is a check that silently does not run.
pub mod toolchain;

/// How far from this crate's manifest a test finds the package's fixtures: the
/// one rule each crate of the generator counts by.
#[cfg(test)]
#[path = "../../../tests/common/directory_above.rs"]
mod test_directory;
/// How a unit test installs an executable stand-in it is about to run: the
/// integration tests' `common::executable`, as the root of the core has it.
#[cfg(test)]
#[path = "../../../../sce-repository-tests/src/executable.rs"]
mod test_executable;
/// Where a unit test that walks the generator's sources finds them: the
/// integration tests' `common::generator_sources`, so that both read the
/// sources of every package of the generator.
#[cfg(test)]
#[path = "../../../../sce-repository-tests/src/generator_sources.rs"]
mod test_generator_sources;
/// The directory of the package `sce-build`, whose tests a unit test here reads
/// beside the generator's sources, as the root of the core says
/// (docs/adr/0245, D7). This crate's manifest stands in `crates/toolchain` of
/// it.
#[cfg(test)]
pub(crate) const PACKAGE_DIR: &str =
    test_directory::directory_above(test_directory::directory_above(env!("CARGO_MANIFEST_DIR")));
