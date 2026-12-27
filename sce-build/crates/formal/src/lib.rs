// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// sce-gen-formal — the formal judges of the generator (docs/adr/0245), and the
// model of a document they judge. It stands on the emitter, whose names and the
// core's its root brings in, so a path `crate::forge::x` of a judge names what it
// names there. The library `sce-build` gives the judges on as `sce_build::formal`,
// beside the one that reads the action store.

// This is an internal crate of the generator, and its documentation is built with
// `--document-private-items`: a link to a private item is navigation its
// readers follow, not a broken link. The package takes its lints from the
// workspace (`[lints] workspace = true`), so this attribute is the one place
// the crate can say so.
#![allow(rustdoc::private_intra_doc_links)]

// For `checkout_file!`, which a judge compiles a module of `docs/formal` in
// by: the copy is the one this crate's build script makes.
#[macro_use]
extern crate sce_gen_emit;

use sce_gen_emit::*;
use std::path::{Path, PathBuf};

// The formal judges of ADR 0115 and the model of a document they judge. Every
// build holds them, a wasm build too; only the judges of a seam's harnesses are
// native (`formal`'s own list), and the one of a downstream allowlist, which
// reads the action store, is the library `sce-build`'s.
pub mod formal;

/// How far from this crate's manifest a test finds the package's fixtures: the
/// one rule each crate of the generator counts by.
#[cfg(test)]
#[path = "../../../tests/common/directory_above.rs"]
mod test_directory;
/// The directory of the package `sce-build`, which holds the fixtures a unit
/// test reads and stands at the root of the checkout, as the root of the core
/// says (docs/adr/0245, D7). This crate's manifest stands in `crates/formal` of
/// it.
#[cfg(test)]
pub(crate) const PACKAGE_DIR: &str =
    test_directory::directory_above(test_directory::directory_above(env!("CARGO_MANIFEST_DIR")));
/// What the golden records of a family of errors are held to, whichever crate
/// raises them (docs/adr/0245, D4): the core's own file, included by its path.
#[cfg(test)]
#[path = "../../../src/forge/diagnostic_records.rs"]
mod diagnostic_records;
/// What this crate's build script may tell cargo, held to by the rule the
/// integration tests hold the one of `sce-build` to.
#[cfg(test)]
#[path = "../../../tests/common/build_instructions.rs"]
mod test_build_instructions;

/// The contract module of the seam at `path` and the configuration of the run
/// that explores it (docs/adr/0170, D4), read as `compile_forge_file` reads the
/// seam: expanded, parsed, and held to every rule `generate` holds it to. Those
/// rules are judged before a backend is chosen, so the judgment of the first
/// lane of a seam is the document's, and the interface it writes is not kept.
/// `None` for a document that is no seam, and for a seam of no abstract state
/// and no world state, whose world holds no seam below that holds one
/// (`formal::seam_model::write`).
pub fn seam_contract_module_file(
    path: &Path,
    include_dirs: &[PathBuf],
    options: &ForgeCompileOptions,
) -> Result<
    Option<formal::seam_model::ContractModule>,
    forge::error::Located<forge::error::ForgeError>,
> {
    use forge::error::Located;

    let loaded = load_forge_source(path, include_dirs)?;
    let path_text = path.to_string_lossy();
    let label = DocumentLabel::for_input_path(&path_text);
    let base_dir = path.parent().unwrap_or_else(|| Path::new("."));
    let Some(parsed) = forge::parser::parse_forge_with_imports(loaded.text(), label)
        .map_err(|err| loaded.positions.authored(err))?
    else {
        return Ok(None);
    };
    if !matches!(parsed.document, forge::model::ForgeDocument::Seam(_)) {
        return Ok(None);
    }
    compile_forge_from_parsed(
        &parsed,
        label,
        forge::codegen_matrix::SEAM_BACKENDS[0],
        base_dir,
        options,
    )
    .map_err(|err| loaded.positions.authored(err))?;
    // The seams below, whose states the world of its module holds
    // (docs/adr/0170, the amendment for the first seam written above another,
    // item 2).
    let below = forge::seam::belows(&parsed, base_dir, label.diagnostic_label)
        .map_err(|err| loaded.positions.authored(err))?;
    formal::seam_model::write(&parsed, base_dir, label.diagnostic_label, &below).map_err(|err| {
        loaded
            .positions
            .authored(Located::in_file(err, label.diagnostic_label))
    })
}

#[cfg(test)]
mod tests {
    use super::generator_witness::Library;
    use super::{test_build_instructions, PACKAGE_DIR};
    use std::path::Path;

    /// The script of this crate sets no variable and watches the files this
    /// crate compiles in, and no other of the checkout: one more would compile
    /// the judges again for a change that is none of theirs.
    #[test]
    fn the_judges_build_script_hands_the_compiler_only_what_the_tree_determines() {
        let judged: Vec<&str> = Library::Judges.files().collect();
        assert!(!judged.is_empty(), "the judges compile no module in");
        test_build_instructions::BuildScript {
            out_dir: Path::new(env!("OUT_DIR")),
            package: &Path::new(PACKAGE_DIR).join("crates/formal"),
            root: &Path::new(PACKAGE_DIR).join(".."),
            derived: &[],
            inputs: &judged,
        }
        .says_only_what_the_tree_determines();
    }
}
