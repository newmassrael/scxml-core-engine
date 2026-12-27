// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// sce-gen-diagram — the print diagram of a document (docs/adr/0245). It stands
// on the emitter, whose names and the core's its root brings in, so a path
// `crate::forge::x` of the diagram names what it names there. The library `sce-build`
// gives it on as `sce_build::diagram`.

// This is an internal crate of the generator, and its documentation is built with
// `--document-private-items`: a link to a private item is navigation its
// readers follow, not a broken link. The package takes its lints from the
// workspace (`[lints] workspace = true`), so this attribute is the one place
// the crate can say so.
#![allow(rustdoc::private_intra_doc_links)]

use sce_gen_emit::*;

// The print diagram's figure model: how a statechart splits into figures
// by hierarchy and where each transition is described. Renderers draw
// from it; the completeness and described-once properties are tested on it.
pub mod diagram;

/// How far from this crate's manifest a test finds the package's fixtures: the
/// one rule each crate of the generator counts by.
#[cfg(test)]
#[path = "../../../tests/common/directory_above.rs"]
mod test_directory;
/// The directory of the package `sce-build`, which holds the fixtures a unit
/// test reads, as the root of the core says (docs/adr/0245, D7). This crate's
/// manifest stands in `crates/diagram` of it.
#[cfg(test)]
pub(crate) const PACKAGE_DIR: &str =
    test_directory::directory_above(test_directory::directory_above(env!("CARGO_MANIFEST_DIR")));
