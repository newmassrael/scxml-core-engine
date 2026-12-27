// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! Which of the generator's run-time files a run reads: its template tree and the
//! schemas it validates a document against (ADR 0097, amendment of 2026-11-29).
//!
//! A run on a checkout that holds the generator's sources reads them from that
//! checkout, each an input of the generation that reads it. A run on any other
//! checkout (a package that builds its generated part in its build script,
//! with `sce-build` as a build-dependency) reads the copies `build.rs`
//! compiled into this binary, which its action names by their digest
//! (`sce_build::GENERATOR_RUN_TIME_DIGEST`). The action layer tells a run which by
//! [`VARIABLE`]; a run started by hand reads the source tree, as it always did.
//!
//! The schemas compiled in stand here, where a document is read. The templates
//! stand above every check of a document, with what prints it
//! (`run_time_templates`).

use std::ffi::OsStr;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

include!(concat!(env!("OUT_DIR"), "/embedded_schemas.rs"));

/// The variable that tells a run to read the files compiled into it.
pub const VARIABLE: &str = "SCE_RUN_TIME_FILES";

/// The one value [`VARIABLE`] takes.
pub const COMPILED_IN: &str = "compiled-in";

/// Where this run reads the generator's run-time files.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RunTimeFiles {
    /// The SCE source tree on disk: the one `SCE_TEMPLATE_DIR` and
    /// `SCE_SCHEMAS_DIR` name, or else the tree the run works in
    /// ([`crate::source_tree::find`]).
    SourceTree,
    /// The copies `build.rs` compiled into this binary.
    CompiledIn,
}

/// [`VARIABLE`] holds a value other than [`COMPILED_IN`].
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
#[error("{VARIABLE} is '{value}', and the one value it takes is '{COMPILED_IN}'")]
pub struct UnknownRunTimeFiles {
    value: String,
}

impl RunTimeFiles {
    /// The files a value of [`VARIABLE`] names: the source tree when it is
    /// unset, the compiled-in copies for [`COMPILED_IN`]. Any other value is
    /// refused rather than read as either, since a run that guessed would read
    /// files its action does not name.
    pub fn named(value: Option<&OsStr>) -> Result<RunTimeFiles, UnknownRunTimeFiles> {
        match value {
            None => Ok(RunTimeFiles::SourceTree),
            Some(value) if value == OsStr::new(COMPILED_IN) => Ok(RunTimeFiles::CompiledIn),
            Some(value) => Err(UnknownRunTimeFiles {
                value: value.to_string_lossy().into_owned(),
            }),
        }
    }

    /// The files this run reads, as its environment names them when it is
    /// first asked.
    pub fn of_this_run() -> Result<RunTimeFiles, UnknownRunTimeFiles> {
        static RUN: OnceLock<Result<RunTimeFiles, UnknownRunTimeFiles>> = OnceLock::new();
        RUN.get_or_init(|| RunTimeFiles::named(std::env::var_os(VARIABLE).as_deref()))
            .clone()
    }
}

/// A directory holding the schemas compiled into this binary, each at the path
/// it has under the workspace root, for a validator that reads a schema by its
/// path.
///
/// libxml2 resolves an `xs:import` against the location of the schema that
/// holds it, so the forge schema read from memory could not find the extension
/// schema it imports, and would look for it in the working directory, which is
/// the checkout a run serves. So the copies are placed in a directory of the
/// system's temporary directory named by the digest of the schemas,
/// written once, whole (beside it, then renamed), and read by every run of a
/// generator that carries the same files after. A directory that does not hold
/// exactly these bytes is never taken for it.
pub fn compiled_in_schema_root() -> io::Result<PathBuf> {
    let base = std::env::temp_dir();
    let root = base.join(format!("sce-schemas-{}", SCHEMAS_DIGEST));
    if holds_compiled_in_schemas(&root) {
        return Ok(root);
    }
    let staging = base.join(format!(
        "sce-schemas-{}.{}",
        SCHEMAS_DIGEST,
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&staging);
    for (name, text) in EMBEDDED_SCHEMAS {
        let path = staging.join(name);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::write(&path, text)?;
    }
    match fs::rename(&staging, &root) {
        Ok(()) => Ok(root),
        // Another run placed it first.
        Err(_) if holds_compiled_in_schemas(&root) => {
            let _ = fs::remove_dir_all(&staging);
            Ok(root)
        }
        Err(e) => {
            let _ = fs::remove_dir_all(&staging);
            Err(e)
        }
    }
}

/// The digest of the schemas as this binary carries them:
/// [`crate::generator_witness::run_time_schemas_digest_hex`], taken when
/// `build.rs` compiled them in.
const SCHEMAS_DIGEST: &str = env!("SCE_RUN_TIME_SCHEMAS_DIGEST");

/// Whether `root` holds every compiled-in schema, byte for byte.
fn holds_compiled_in_schemas(root: &Path) -> bool {
    EMBEDDED_SCHEMAS
        .iter()
        .all(|(name, text)| fs::read(root.join(name)).is_ok_and(|bytes| bytes == text.as_bytes()))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Unset is the source tree, `compiled-in` the copies, and any other
    /// value is refused by name rather than read as either.
    #[test]
    fn the_variable_names_the_source_tree_or_the_copies_and_nothing_else() {
        assert_eq!(RunTimeFiles::named(None), Ok(RunTimeFiles::SourceTree));
        assert_eq!(
            RunTimeFiles::named(Some(OsStr::new(COMPILED_IN))),
            Ok(RunTimeFiles::CompiledIn)
        );
        let refused = RunTimeFiles::named(Some(OsStr::new("disk"))).expect_err("an unknown value");
        assert!(refused.to_string().contains("'disk'"), "{refused}");
    }

    /// The placed schemas are the compiled-in bytes, at the names the forge
    /// schema imports them by, and a second placing takes the first.
    #[test]
    fn the_compiled_in_schemas_are_placed_whole_and_once() {
        let root = compiled_in_schema_root().expect("the schemas are placed");
        for (name, text) in EMBEDDED_SCHEMAS {
            assert_eq!(
                fs::read_to_string(root.join(name)).expect("a placed schema"),
                *text,
                "{name}"
            );
        }
        assert_eq!(compiled_in_schema_root().expect("placed again"), root);
        assert_eq!(
            EMBEDDED_SCHEMAS
                .iter()
                .map(|(name, _)| *name)
                .collect::<Vec<_>>(),
            crate::generator_witness::RUN_TIME_SCHEMAS
        );
    }
}
