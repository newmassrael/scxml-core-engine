// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! Where a run reads the generator's run-time files: its template tree and the
//! schemas it validates a document against (ADR 0097, amendment of 2026-11-29).
//!
//! A run on a checkout that holds the generator's sources reads them from that
//! checkout, each an input of the generation that reads it. A run on any other
//! checkout (a package that builds its generated part in its build script,
//! with `sce-build` as a build-dependency) reads the copies `build.rs`
//! compiled into this binary, which its action names by
//! [`crate::GENERATOR_RUN_TIME_DIGEST`]. The action layer tells a run which by
//! [`VARIABLE`]; a run started by hand reads the source tree, as it always did.
//!
//! The compiled-in template tree is addressed by the path it has in the
//! generator's sources, [`RUN_TIME_TREE`], the way the tree on disk is
//! addressed under the root of the tree that holds it. A template directory is
//! therefore spelled one way whichever copy a run reads, and every caller that
//! joins a backend's directory onto the template base keeps doing so; which
//! copy a path is read from is decided by the run ([`RunTimeFiles`]), never by
//! the path. Every read of the template tree goes through this module or
//! through [`crate::generator::template_scope`], which asks it.

use std::borrow::Cow;
use std::ffi::OsStr;
use std::fmt;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use crate::generator_witness::RUN_TIME_TREE;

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

/// A template a loader reads: a file of the tree on disk, or the text compiled
/// into this binary.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TemplateFile {
    Disk(PathBuf),
    CompiledIn(&'static str),
}

impl TemplateFile {
    /// The template's text.
    pub fn read(&self) -> io::Result<Cow<'static, str>> {
        match self {
            TemplateFile::Disk(path) => fs::read_to_string(path).map(Cow::Owned),
            TemplateFile::CompiledIn(text) => Ok(Cow::Borrowed(*text)),
        }
    }

    /// The file on disk, for a template that is one: what a depfile can name.
    /// A compiled-in template is part of the program, which a build names by
    /// the program and an action by the generator's run-time digest.
    pub fn on_disk(&self) -> Option<&Path> {
        match self {
            TemplateFile::Disk(path) => Some(path.as_path()),
            TemplateFile::CompiledIn(_) => None,
        }
    }
}

impl fmt::Display for TemplateFile {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            TemplateFile::Disk(path) => write!(f, "{}", path.display()),
            TemplateFile::CompiledIn(_) => f.write_str("the copy compiled into this generator"),
        }
    }
}

/// The path under the template tree's root that `path`, a path of the
/// compiled-in tree, names, `/`-separated and empty for the root; `None`
/// when `run_time` reads the tree on disk. A path a compiled-in run is given
/// that is not under [`RUN_TIME_TREE`] is refused: no file of it is compiled
/// in, and reading it from disk would read a file the action does not name.
pub fn compiled_in_name(run_time: RunTimeFiles, path: &Path) -> Result<Option<String>, String> {
    if run_time == RunTimeFiles::SourceTree {
        return Ok(None);
    }
    let relative = path.strip_prefix(RUN_TIME_TREE).map_err(|_| {
        format!(
            "{} is no path of the template tree compiled into this generator, which a run \
             that reads it ({VARIABLE}={COMPILED_IN}) names under {RUN_TIME_TREE}",
            path.display()
        )
    })?;
    let parts: Vec<String> = relative
        .components()
        .map(|part| part.as_os_str().to_string_lossy().into_owned())
        .collect();
    Ok(Some(parts.join("/")))
}

/// [`compiled_in_name`] for this run.
fn compiled_in_name_for_this_run(path: &Path) -> Result<Option<String>, String> {
    let run_time = RunTimeFiles::of_this_run().map_err(|e| e.to_string())?;
    compiled_in_name(run_time, path)
}

/// The template at `path`, a path the template base of this run
/// ([`crate::locate_template_base`]) leads to: the file on disk, or the
/// compiled-in text of a run that reads those.
pub fn template_file(path: &Path) -> io::Result<TemplateFile> {
    let name = compiled_in_name_for_this_run(path)
        .map_err(|detail| io::Error::new(io::ErrorKind::NotFound, detail))?;
    let Some(name) = name else {
        return Ok(TemplateFile::Disk(path.to_path_buf()));
    };
    crate::template_registry::EMBEDDED_TEMPLATES
        .iter()
        .find(|(embedded, _)| *embedded == name)
        .map(|&(_, text)| TemplateFile::CompiledIn(text))
        .ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::NotFound,
                format!("no template {name} is compiled into this generator"),
            )
        })
}

/// The text of the template at `path` ([`template_file`]).
pub fn read_template(path: &Path) -> io::Result<Cow<'static, str>> {
    template_file(path)?.read()
}

/// Whether `dir` is a directory of this run's template tree: for a run that
/// reads the compiled-in tree, the root or a directory a template is under.
pub fn is_template_directory(dir: &Path) -> bool {
    match compiled_in_name_for_this_run(dir) {
        Ok(Some(name)) => is_compiled_in_directory(&name),
        Ok(None) => dir.exists(),
        Err(_) => false,
    }
}

/// Whether `name`, a path under the template tree's root, is the root or a
/// directory of the compiled-in tree.
fn is_compiled_in_directory(name: &str) -> bool {
    let prefix = format!("{name}/");
    name.is_empty()
        || crate::template_registry::EMBEDDED_TEMPLATES
            .iter()
            .any(|(embedded, _)| embedded.starts_with(prefix.as_str()))
}

/// The names of the files directly in `dir`, a directory of this run's
/// template tree, in no particular order; none for a directory that is not one.
pub fn file_names_in(dir: &Path) -> Vec<String> {
    match compiled_in_name_for_this_run(dir) {
        Ok(Some(name)) => {
            let prefix = if name.is_empty() {
                String::new()
            } else {
                format!("{name}/")
            };
            crate::template_registry::EMBEDDED_TEMPLATES
                .iter()
                .filter_map(|(embedded, _)| embedded.strip_prefix(prefix.as_str()))
                .filter(|rest| !rest.contains('/'))
                .map(str::to_string)
                .collect()
        }
        Ok(None) => fs::read_dir(dir)
            .map(|entries| {
                entries
                    .flatten()
                    .map(|entry| entry.file_name().to_string_lossy().into_owned())
                    .collect()
            })
            .unwrap_or_default(),
        Err(_) => Vec::new(),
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
/// system's temporary directory named by the digest of the run-time files,
/// written once, whole (beside it, then renamed), and read by every run of a
/// generator that carries the same files after. A directory that does not hold
/// exactly these bytes is never taken for it.
pub fn compiled_in_schema_root() -> io::Result<PathBuf> {
    let base = std::env::temp_dir();
    let root = base.join(format!("sce-schemas-{}", crate::GENERATOR_RUN_TIME_DIGEST));
    if holds_compiled_in_schemas(&root) {
        return Ok(root);
    }
    let staging = base.join(format!(
        "sce-schemas-{}.{}",
        crate::GENERATOR_RUN_TIME_DIGEST,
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

    /// A compiled-in run names a template directory by its path under the
    /// tree's root, the root itself by the empty path, and refuses a path
    /// outside the tree; a run of the source tree names none.
    #[test]
    fn a_compiled_in_path_is_named_under_the_trees_root() {
        let under = Path::new(RUN_TIME_TREE).join("forge").join("rust");
        assert_eq!(
            compiled_in_name(RunTimeFiles::CompiledIn, &under),
            Ok(Some("forge/rust".to_string()))
        );
        assert_eq!(
            compiled_in_name(RunTimeFiles::CompiledIn, Path::new(RUN_TIME_TREE)),
            Ok(Some(String::new()))
        );
        assert!(compiled_in_name(RunTimeFiles::CompiledIn, Path::new("elsewhere/rust")).is_err());
        assert_eq!(compiled_in_name(RunTimeFiles::SourceTree, &under), Ok(None));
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
